//! Where a Rex server on this machine listens.
use std::path::PathBuf;

#[cfg(windows)]
mod pipe;

/// An explicit Rex endpoint from the environment, ignoring a blank value.
pub fn env_endpoint() -> Option<String> {
    std::env::var("REX_SERVER")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(normalize_endpoint)
}

/// A Windows Rex shell sets REX_SERVER to its full pipe URL. Recognize only our
/// own default address and keep one stable host identity for it and the Local entry.
pub(crate) fn normalize_endpoint(endpoint: String) -> String {
    #[cfg(windows)]
    if let Some(sid) = endpoint.strip_prefix("npipe:////./pipe/rex-")
        && pipe::account_sid().is_ok_and(|ours| ours == sid)
    {
        return default_socket_endpoint();
    }
    endpoint
}

/// The endpoint of this user's own server: nonblank `REX_SERVER`, else its local endpoint.
///
/// | Platform | Socket |
/// | --- | --- |
/// | Linux and other Unix | `$XDG_RUNTIME_DIR/rex/server.sock`, else `/run/user/<uid>/rex/server.sock` |
/// | macOS | `~/Library/Application Support/rex/server.sock` |
/// | Windows | `unix:///rex/server.sock` (alias for the current user's default named pipe) |
pub fn default_endpoint() -> String {
    env_endpoint().unwrap_or_else(default_socket_endpoint)
}

pub fn default_socket_endpoint() -> String {
    format!("unix://{}", default_socket().display())
}

/// The local socket or its Windows alias, whatever `REX_SERVER` says. A probe that
/// creates sessions must never be pointed at this user's own server.
pub fn default_socket() -> PathBuf {
    #[cfg(windows)]
    {
        // Keep the existing Local host and its saved selections across upgrades.
        // The SID belongs to this computer and never goes into workspace.json.
        PathBuf::from("/rex/server.sock")
    }
    #[cfg(unix)]
    {
        let folder = if cfg!(target_os = "macos") {
            super::dirs::home().join("Library/Application Support")
        } else {
            super::dirs::xdg_runtime().unwrap_or_else(|| {
                PathBuf::from(format!("/run/user/{}", super::process::user_id()))
            })
        };
        folder.join("rex/server.sock")
    }
}

/// Open the local transport without starting a server.
pub async fn connect(path: &std::path::Path) -> anyhow::Result<Box<dyn crate::transport::Io>> {
    #[cfg(unix)]
    {
        Ok(Box::new(tokio::net::UnixStream::connect(path).await?))
    }
    #[cfg(windows)]
    {
        anyhow::ensure!(
            path.as_os_str() == default_socket().as_os_str(),
            "Windows supports only unix:///rex/server.sock for the local Rex server"
        );
        Ok(Box::new(pipe::connect().await?))
    }
}

/// Whether this client may reach saved tailnet hosts through the local Rex server's
/// `/api/tailnet/dial` route. It needs the server's own Unix socket, so it is off where there
/// is none yet.
pub const TAILNET_RELAY: bool = cfg!(unix);

/// Operating system family for platform-specific path tables (such as SSH agent discovery).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostOs {
    Linux,
    MacOs,
    Windows,
}

pub const HOST_OS: HostOs = if cfg!(target_os = "macos") {
    HostOs::MacOs
} else if cfg!(windows) {
    HostOs::Windows
} else {
    HostOs::Linux
};

/// Whether SSH setup, agent selection and managed port forwards are available.
/// Windows supports attachment separately, through OpenSSH's standard streams.
pub const SSH_AVAILABLE: bool = !cfg!(windows);

pub(crate) const SSH_STDIO: bool = cfg!(windows);

/// Run both lookup and forwarding with the same OpenSSH client. On Windows use
/// the system installation even when the app starts in an untrusted directory.
pub(crate) fn ssh_command(program: &std::ffi::OsStr) -> anyhow::Result<tokio::process::Command> {
    #[cfg(unix)]
    {
        Ok(tokio::process::Command::new(program))
    }
    #[cfg(windows)]
    {
        use anyhow::Context;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut cmd = if program == "ssh" {
            let root = std::env::var_os("SystemRoot")
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .context("Cannot locate Windows OpenSSH without SystemRoot")?;
            tokio::process::Command::new(root.join("System32/OpenSSH/ssh.exe"))
        } else {
            tokio::process::Command::new(program)
        };
        cmd.creation_flags(CREATE_NO_WINDOW).args([
            "-T",
            "-o",
            "ClearAllForwardings=yes",
            "-o",
            "ForwardAgent=no",
            "-o",
            "ForwardX11=no",
            "-o",
            "PermitLocalCommand=no",
        ]);
        Ok(cmd)
    }
}

pub fn ssh_available() -> bool {
    SSH_AVAILABLE
}

/// Features that need Unix support beyond ordinary attachment.
pub fn require_ssh() -> anyhow::Result<()> {
    if !SSH_AVAILABLE {
        anyhow::bail!("SSH setup, agent selection and port forwarding are unavailable on Windows");
    }
    Ok(())
}

/// A synchronous byte stream to a local Unix socket.
pub trait ReadWrite: std::io::Read + std::io::Write {}
impl<T: std::io::Read + std::io::Write> ReadWrite for T {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnixSocketError {
    NotFound,
    NotSocket,
    WrongType,
    Refused,
    PermissionDenied,
    TimedOut,
    Unavailable(&'static str),
    Other(String),
}

#[cfg(unix)]
fn classify_unix_connect_error(error: std::io::Error) -> UnixSocketError {
    use std::io::ErrorKind;
    // EPROTOTYPE occurs both on live non-stream (SOCK_DGRAM) Unix sockets and on some
    // macOS/BSD socket teardown races, so report it separately from a missing listener.
    if error.raw_os_error() == Some(libc::EPROTOTYPE) {
        return UnixSocketError::WrongType;
    }
    if error.raw_os_error() == Some(libc::ENOTSOCK) {
        return UnixSocketError::NotSocket;
    }
    // macOS/BSD XNU can return ECONNRESET, ECONNABORTED, EPIPE, or ENOTCONN when
    // connecting to a stale or just-closed Unix domain socket.
    match error.kind() {
        ErrorKind::NotFound => UnixSocketError::NotFound,
        ErrorKind::ConnectionRefused
        | ErrorKind::ConnectionReset
        | ErrorKind::ConnectionAborted
        | ErrorKind::BrokenPipe
        | ErrorKind::NotConnected => UnixSocketError::Refused,
        ErrorKind::PermissionDenied => UnixSocketError::PermissionDenied,
        ErrorKind::TimedOut | ErrorKind::WouldBlock => UnixSocketError::TimedOut,
        _ => UnixSocketError::Other(error.to_string()),
    }
}

/// Connect to a local Unix domain socket with bounded read/write timeouts and run `f`.
pub fn with_unix_socket<T>(
    path: &std::path::Path,
    timeout: std::time::Duration,
    f: impl FnOnce(&mut dyn ReadWrite) -> T,
) -> Result<T, UnixSocketError> {
    #[cfg(unix)]
    {
        use std::{io::ErrorKind, os::unix::fs::FileTypeExt};
        let meta = std::fs::metadata(path).map_err(|error| match error.kind() {
            ErrorKind::NotFound => UnixSocketError::NotFound,
            ErrorKind::PermissionDenied => UnixSocketError::PermissionDenied,
            _ => UnixSocketError::Other(error.to_string()),
        })?;
        if !meta.file_type().is_socket() {
            return Err(UnixSocketError::NotSocket);
        }
        let mut stream =
            std::os::unix::net::UnixStream::connect(path).map_err(classify_unix_connect_error)?;
        let _ = stream.set_read_timeout(Some(timeout));
        let _ = stream.set_write_timeout(Some(timeout));
        Ok(f(&mut stream))
    }
    #[cfg(windows)]
    {
        let _ = (path, timeout, f);
        Err(UnixSocketError::Unavailable(
            "SSH agents are not available on Windows yet",
        ))
    }
}

/// Keep the tunnel folder private and remove only dead processes' old socket folders.
pub async fn prepare_tunnel_directory(parent: &std::path::Path) -> anyhow::Result<()> {
    #[cfg(unix)]
    {
        use anyhow::Context;
        // Every process's folder, then this one's: each ours alone, or no tunnel.
        for directory in [parent.parent().unwrap_or(parent), parent] {
            super::dirs::private(directory).with_context(|| {
                format!(
                    "{} is not a private folder for the tunnel",
                    directory.display()
                )
            })?;
        }
        if let Some(all) = parent.parent() {
            sweep_stale_tunnels(all);
        }
        Ok(())
    }
    #[cfg(windows)]
    {
        let _ = parent;
        require_ssh()
    }
}

/// Remove the socket directories of processes that are gone, which a crash or a kill leaves
/// behind. Only `ssh-<pid>` directories whose process no longer exists are touched.
#[cfg(unix)]
fn sweep_stale_tunnels(directory: &std::path::Path) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid) = name
            .to_str()
            .and_then(|n| n.strip_prefix("ssh-"))
            .and_then(|p| p.parse::<u32>().ok())
        else {
            continue;
        };
        if pid != std::process::id() && !crate::platform::process::exists(pid) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[tokio::test]
    async fn windows_only_maps_the_exact_local_alias_to_a_pipe() {
        assert_eq!(default_socket_endpoint(), "unix:///rex/server.sock");
        for path in [
            "/other.sock",
            "/rex/./server.sock",
            "/rex/server.sock/",
            r"\\.\pipe\other",
        ] {
            let error = connect(std::path::Path::new(path)).await.err().unwrap();
            assert!(error.to_string().contains("only unix:///rex/server.sock"));
        }
    }

    #[cfg(windows)]
    #[test]
    fn only_our_default_pipe_url_is_an_alias_for_local() {
        let address = format!("npipe:////./pipe/rex-{}", pipe::account_sid().unwrap());
        let options = crate::connection::Options::try_from_arguments(
            ["rex-rune", "--endpoint", &address],
            false,
        )
        .unwrap();
        assert_eq!(options.endpoint.unwrap(), default_socket_endpoint());
        for other in [
            format!("{address}-custom"),
            "npipe:////./pipe/rex-S-1-0-0".into(),
            address.replace("./pipe", "other/pipe"),
            "ssh://other".into(),
        ] {
            assert_eq!(normalize_endpoint(other.clone()), other);
        }
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn windows_ssh_supports_attachment_without_setup() {
        assert!(require_ssh().is_err());
        let target = crate::ssh::Target::parse("ssh://devbox").unwrap().unwrap();
        assert!(
            target
                .setup_offer(&crate::ssh::Problem::UnknownKey)
                .is_none()
        );
        assert!(
            crate::ssh::KeyProblem::Unknown
                .to_string()
                .contains("Windows OpenSSH")
        );
        assert!(
            !crate::ssh::KeyProblem::Changed
                .to_string()
                .contains("Check host key")
        );
        let cmd = ssh_command(std::ffi::OsStr::new("ssh")).unwrap();
        let program = std::path::Path::new(cmd.as_std().get_program());
        assert!(program.is_absolute() && program.ends_with("System32/OpenSSH/ssh.exe"));
        let args: Vec<_> = cmd.as_std().get_args().collect();
        for option in [
            "-T",
            "ClearAllForwardings=yes",
            "ForwardAgent=no",
            "ForwardX11=no",
            "PermitLocalCommand=no",
        ] {
            assert!(args.contains(&std::ffi::OsStr::new(option)));
        }
        assert!(
            crate::ssh::Tunnel::for_endpoint("https://example.com")
                .await
                .unwrap()
                .is_none()
        );
        let endpoint = default_endpoint();
        crate::settings::validate_host("Local", &endpoint).unwrap();
        assert_eq!(
            endpoint,
            env_endpoint().unwrap_or_else(default_socket_endpoint)
        );
    }

    #[cfg(unix)]
    #[test]
    fn stale_tunnel_directories_of_gone_processes_are_swept() {
        let root = std::env::temp_dir().join(format!("rex-sweep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // Linux pids never exceed 4194304, so this process is gone.
        let gone = root.join("ssh-4194305");
        let own = root.join(format!("ssh-{}", std::process::id()));
        let other = root.join("notes");
        for d in [&gone, &own, &other] {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join("x.sock"), b"").unwrap();
        }
        sweep_stale_tunnels(&root);
        assert!(!gone.exists(), "a gone process's directory is removed");
        assert!(own.exists(), "this process's directory stays");
        assert!(other.exists(), "anything else is left alone");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn unix_connect_errors_classify_stale_and_closed_sockets_as_refused() {
        use std::io::{Error, ErrorKind};

        for kind in [
            ErrorKind::ConnectionRefused,
            ErrorKind::ConnectionReset,
            ErrorKind::ConnectionAborted,
            ErrorKind::BrokenPipe,
            ErrorKind::NotConnected,
        ] {
            assert_eq!(
                classify_unix_connect_error(Error::from(kind)),
                UnixSocketError::Refused,
                "expected {kind:?} to classify as Refused"
            );
        }
        assert_eq!(
            classify_unix_connect_error(Error::from_raw_os_error(libc::EPROTOTYPE)),
            UnixSocketError::WrongType
        );
        assert_eq!(
            classify_unix_connect_error(Error::from_raw_os_error(libc::ENOTSOCK)),
            UnixSocketError::NotSocket
        );
        assert_eq!(
            classify_unix_connect_error(Error::from(ErrorKind::NotFound)),
            UnixSocketError::NotFound
        );
        assert_eq!(
            classify_unix_connect_error(Error::from(ErrorKind::PermissionDenied)),
            UnixSocketError::PermissionDenied
        );
        assert_eq!(
            classify_unix_connect_error(Error::from(ErrorKind::TimedOut)),
            UnixSocketError::TimedOut
        );
        assert_eq!(
            classify_unix_connect_error(Error::from(ErrorKind::WouldBlock)),
            UnixSocketError::TimedOut
        );
        assert!(matches!(
            classify_unix_connect_error(Error::from(ErrorKind::InvalidInput)),
            UnixSocketError::Other(_)
        ));
    }

    #[test]
    fn the_default_socket_is_where_this_platforms_server_listens() {
        let socket = default_socket();
        assert!(socket.ends_with("rex/server.sock"));
        if cfg!(target_os = "macos") {
            assert_eq!(
                socket,
                crate::platform::dirs::home().join("Library/Application Support/rex/server.sock")
            );
        } else if cfg!(unix) && std::env::var_os("XDG_RUNTIME_DIR").is_none() {
            assert!(socket.starts_with("/run/user"));
        }
    }
}
