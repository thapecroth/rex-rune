//! Windows Rex exposes its HTTP API on a byte-mode pipe named for the account SID.
//! Only the built-in Local endpoint reaches here. Never accept a pipe name from a host.
use anyhow::{Context, Result, ensure};
use std::{
    ffi::CStr,
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr::null_mut,
    time::Duration,
};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};
use windows_sys::Win32::{
    Foundation::{ERROR_PIPE_BUSY, ERROR_SUCCESS, LocalFree},
    Security::{
        Authorization::{ConvertSidToStringSidA, GetSecurityInfo, SE_KERNEL_OBJECT},
        GetTokenInformation, OWNER_SECURITY_INFORMATION, PSID, SECURITY_MAX_SID_SIZE, TOKEN_QUERY,
        TOKEN_USER, TokenUser,
    },
    System::Threading::{GetCurrentProcess, OpenProcessToken},
};

pub(super) async fn connect() -> Result<NamedPipeClient> {
    ensure!(
        std::env::var_os("REX_RUNTIME_DIR").is_none_or(|dir| dir.is_empty()),
        "Local Rex on Windows requires the default pipe. Unset REX_RUNTIME_DIR to use it."
    );
    let sid = account_sid().context("Cannot identify the current Windows account")?;
    let name = format!(r"\\.\pipe\rex-{sid}");
    open(&name, &sid).await
}

async fn open(name: &str, sid: &str) -> Result<NamedPipeClient> {
    // Control and terminal dials can race for the next pipe instance. The enclosing
    // WebSocket timeout bounds retries. ClientOptions defaults to SECURITY_IDENTIFICATION.
    let pipe = loop {
        match ClientOptions::new().open(name) {
            Ok(pipe) => break pipe,
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) => {
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                anyhow::bail!("Local Rex is not running. Run ‘rex server start’ in PowerShell.");
            }
            Err(e) => return Err(e).context("Cannot open the local Rex named pipe"),
        }
    };
    // Names are predictable. Check the opened handle before writing even the HTTP upgrade.
    ensure!(
        pipe_owner(&pipe).context("Cannot verify the local Rex pipe owner")? == sid,
        "The local Rex pipe belongs to a different Windows account"
    );
    Ok(pipe)
}

pub(super) fn account_sid() -> io::Result<String> {
    // TokenUser writes a TOKEN_USER followed by the SID to which User.Sid points.
    #[repr(C)]
    struct Buffer {
        user: TOKEN_USER,
        sid: [u8; SECURITY_MAX_SID_SIZE as usize],
    }
    let mut buffer = std::mem::MaybeUninit::<Buffer>::uninit();
    let mut handle = null_mut();
    let mut size = 0;
    // SAFETY: OpenProcessToken creates an owned handle on success. The aligned buffer
    // stays in place until the SID returned by GetTokenInformation has been copied.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut handle) == 0 {
            return Err(io::Error::last_os_error());
        }
        let token = OwnedHandle::from_raw_handle(handle);
        if GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            buffer.as_mut_ptr().cast(),
            size_of::<Buffer>() as u32,
            &mut size,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        sid_string((*buffer.as_ptr()).user.User.Sid)
    }
}

fn pipe_owner(pipe: &impl AsRawHandle) -> io::Result<String> {
    let mut descriptor = null_mut();
    let mut owner = null_mut();
    // SAFETY: The pipe stays open throughout. The owner is borrowed from the returned
    // descriptor, which we free after conversion even if the conversion fails.
    unsafe {
        let error = GetSecurityInfo(
            pipe.as_raw_handle(),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut descriptor,
        );
        if error != ERROR_SUCCESS {
            return Err(io::Error::from_raw_os_error(error as i32));
        }
        let result = sid_string(owner);
        LocalFree(descriptor);
        result
    }
}

/// The caller must keep the Windows SID allocated for the entire conversion.
unsafe fn sid_string(sid: PSID) -> io::Result<String> {
    if sid.is_null() {
        return Err(io::Error::other("Missing Windows account SID"));
    }
    let mut text = null_mut();
    // SAFETY: On success this API returns a LocalAlloc-owned, NUL-terminated ASCII SID.
    unsafe {
        if ConvertSidToStringSidA(sid, &mut text) == 0 {
            return Err(io::Error::last_os_error());
        }
        let result = CStr::from_ptr(text.cast()).to_string_lossy().into_owned();
        LocalFree(text.cast());
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::windows::named_pipe::ServerOptions,
    };

    #[tokio::test]
    async fn pipe_checks_the_owner_and_carries_bytes_both_ways() {
        let sid = account_sid().unwrap();
        assert!(sid.starts_with("S-1-"));
        let name = format!(r"\\.\pipe\rex-rune-test-{}", std::process::id());
        let server = |name: &str| {
            ServerOptions::new()
                .first_pipe_instance(true)
                .create(name)
                .unwrap()
        };
        let mut listener = server(&name);
        // Elevated test runners can create objects owned by the Administrators group.
        let owner = pipe_owner(&listener).unwrap();
        let mut client = open(&name, &owner).await.unwrap();
        listener.connect().await.unwrap();
        client.write_all(b"control").await.unwrap();
        let mut data = [0; 7];
        listener.read_exact(&mut data).await.unwrap();
        assert_eq!(&data, b"control");
        listener.write_all(b"\x00\xff").await.unwrap();
        assert_eq!(client.read_u16().await.unwrap(), 255);

        let other = format!("{name}-reject");
        let _listener = server(&other);
        let error = open(&other, "other").await.unwrap_err();
        assert!(error.to_string().contains("different Windows account"));
    }
}
