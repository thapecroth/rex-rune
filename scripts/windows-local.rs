//! Explicit local launch only. The desktop client never starts a server on attachment.
#![windows_subsystem = "windows"]

use std::{
    env,
    ffi::{OsStr, OsString},
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::{Component, Path, Prefix},
    process::{Command, Stdio},
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn drive_path(path: &Path) -> bool {
    path.is_absolute()
        && matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)))
}

fn start_args(tailscale: bool) -> Vec<&'static str> {
    let mut args = vec!["server", "start"];
    if tailscale {
        args.extend(["--tailscale", "--tailscale-allow-tailnet-members=false"]);
    }
    args
}

fn local(program: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .env_remove("REX_SERVER")
        .env_remove("REX_RUNTIME_DIR")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

fn launch(args: &[OsString]) -> Result<(), &'static str> {
    let usage = "Expected --server <rex.exe> --config <workspace.json> [--tailscale]";
    let [flag, server, option, config, extra @ ..] = args else {
        return Err(usage);
    };
    let tailscale = match extra {
        [] => false,
        [arg] if arg == "--tailscale" => true,
        _ => return Err(usage),
    };
    let server = Path::new(server);
    let config = Path::new(config);
    if flag != "--server" || option != "--config" || !drive_path(config) {
        return Err(usage);
    }
    if !drive_path(server)
        || !server
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("rex.exe"))
        || !server.is_file()
    {
        return Err("Check the shortcut's path to the local rex.exe.");
    }
    let client = env::current_exe()
        .map_err(|_| "Cannot locate this launcher.")?
        .with_file_name("Rex Rune.exe");
    if !client.is_file() {
        return Err("Cannot find Rex Rune.exe beside the launcher.");
    }
    // Rex handles concurrent starts and leaves an existing server and its settings alone.
    let status = local(server)
        .args(start_args(tailscale))
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|_| "Could not launch the local rex.exe.")?;
    if !status.success() {
        return Err("Rex server start failed. Run rex server status in PowerShell.");
    }
    let mut gui = local(&client);
    if let Some(home) = env::var_os("USERPROFILE").filter(|p| Path::new(p).is_dir()) {
        gui.current_dir(home);
    }
    gui.args(["--endpoint", "unix:///rex/server.sock", "--config"])
        .arg(config)
        .spawn()
        .map_err(|_| "Could not launch Rex Rune.exe.")?;
    Ok(())
}

fn main() {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if let Err(error) = launch(&args) {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn MessageBoxW(
                hwnd: *mut std::ffi::c_void,
                text: *const u16,
                title: *const u16,
                kind: u32,
            ) -> i32;
        }
        let wide = |s: &str| OsStr::new(s).encode_wide().chain([0]).collect::<Vec<_>>();
        let (body, title) = (wide(error), wide("Rex Rune - Local"));
        // SAFETY: both NUL-terminated strings stay alive until the dialog returns.
        unsafe { MessageBoxW(std::ptr::null_mut(), body.as_ptr(), title.as_ptr(), 0x10) };
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_by_default_and_owner_only_when_requested() {
        assert_eq!(start_args(false), ["server", "start"]);
        assert_eq!(
            start_args(true),
            [
                "server",
                "start",
                "--tailscale",
                "--tailscale-allow-tailnet-members=false"
            ]
        );
    }

    #[test]
    fn rejects_unknown_switches_before_opening_any_executable() {
        for flag in [
            "--allow-anonymous",
            "--tailscale-allow-tailnet-members",
            "--extra-listen",
        ] {
            let args = ["--server", "unused", "--config", "unused", flag].map(OsString::from);
            assert!(launch(&args).unwrap_err().starts_with("Expected"));
        }
    }

    #[test]
    fn reject_remote_relative_and_device_paths() {
        assert!(drive_path(Path::new(
            r"C:\Program Files\Rex Server\rex.exe"
        )));
        for path in [
            r"\\host\app\rex.exe",
            r"\rex.exe",
            r".\rex.exe",
            r"\\.\pipe\rex",
            r"C:rex.exe",
        ] {
            assert!(!drive_path(Path::new(path)));
        }
    }
}
