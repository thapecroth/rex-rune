//! One OpenSSH process per WebSocket. With an absolute socket path, `-W`
//! requests direct-streamlocal forwarding. There is no listening port, local
//! socket, shell relay or command on the remote end of the data connection.
use super::{Target, ssh_error};
use anyhow::{Context, Result, ensure};
use std::{
    ffi::OsStr,
    pin::Pin,
    process::Stdio,
    task::{Context as TaskContext, Poll},
};
use tokio::{
    io::{AsyncRead, ReadBuf},
    process::{Child, ChildStdout, Command},
};

/// A server can supply this value during lookup. Only pass a single Unix path
/// to `-W`, never a host:port pair or OpenSSH's alternate forwarding syntax.
fn check_path(path: &str) -> Result<()> {
    ensure!(
        path.starts_with('/')
            && path.len() > 1
            && !path.contains([':', '[', ']', '\\', '\'', '"', '$', '`'])
            && !path.contains(|c: char| c.is_control() || c.is_whitespace()),
        "SSH forwarding needs an absolute Unix socket path"
    );
    Ok(())
}

pub(super) fn resolved_endpoint(target: &Target, socket: String) -> Result<String> {
    check_path(&socket)?;
    let mut resolved = target.clone();
    resolved.socket = Some(socket);
    Ok(resolved.endpoint())
}

fn command(target: &Target) -> Result<Command> {
    let path = target
        .socket
        .as_deref()
        .context("Missing SSH socket path")?;
    check_path(path)?;
    let mut cmd = crate::platform::local::ssh_command(OsStr::new("ssh"))?;
    cmd.args(target.options())
        .arg("-W")
        .arg(path)
        .arg("--")
        .arg(target.destination())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    Ok(cmd)
}

pub(crate) fn connect(target: &Target) -> Result<Box<dyn crate::transport::Io>> {
    let mut child = command(target)?.spawn().map_err(ssh_error)?;
    let input = child.stdin.take().context("Missing ssh stdin")?;
    let output = child.stdout.take().context("Missing ssh stdout")?;
    Ok(Box::new(tokio::io::join(
        Reader {
            output,
            _child: child,
        },
        input,
    )))
}

/// Keep the child with the stream so cancellation, handshake failure or a
/// closed WebSocket all drop the same kill-on-drop guard.
struct Reader {
    output: ChildStdout,
    _child: Child,
}

impl AsyncRead for Reader {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut TaskContext<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.output).poll_read(cx, buf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolved_socket_is_the_only_forward_and_no_command_runs() {
        let target = Target::parse("ssh://dev@[2001:db8::1]:2222")
            .unwrap()
            .unwrap();
        let path = "/run/rex/server.sock";
        let endpoint = resolved_endpoint(&target, path.into()).unwrap();
        assert_eq!(endpoint, "ssh://dev@[2001:db8::1]:2222/run/rex/server.sock");
        let resolved = Target::parse(&endpoint).unwrap().unwrap();
        let cmd = command(&resolved).unwrap();
        let args: Vec<_> = cmd
            .as_std()
            .get_args()
            .map(|arg| arg.to_str().unwrap())
            .collect();
        assert!(args.windows(2).any(|pair| pair == ["-p", "2222"]));
        assert!(args.ends_with(&["-W", path, "--", "dev@2001:db8::1"]));
        for opt in [
            "BatchMode=yes",
            "StrictHostKeyChecking=yes",
            "UpdateHostKeys=no",
            "ControlPath=none",
        ] {
            assert!(args.contains(&opt));
        }
        assert!(!args.iter().any(|arg| matches!(*arg, "-L" | "-R" | "-D")));
        assert_eq!(target.socket, None);
    }

    #[test]
    fn lookup_cannot_substitute_a_tcp_destination_or_an_option() {
        let mut target = Target::parse("ssh://devbox").unwrap().unwrap();
        assert!(command(&target).is_err());
        for path in [
            "",
            "/",
            "-V",
            "devbox:22",
            "/sock:22",
            "/[host]",
            "/a\\b",
            "/a b",
            "/bad\npath",
            "/bad\0path",
        ] {
            assert!(resolved_endpoint(&target, path.into()).is_err(), "{path:?}");
            target.socket = Some(path.into());
            assert!(command(&target).is_err(), "{path:?}");
        }
    }
}
