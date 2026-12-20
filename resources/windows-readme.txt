Rex Rune for Windows x64
Community build from https://github.com/thapecroth/rex-rune

OPEN THE CLIENT

Portable ZIP     Choose Extract All, then open Rex Rune.exe in the extracted folder.
Windows MSI      Open Rex Rune (Community) from Start after installation.

You need only one download. This package includes the desktop and console
clients. It does not install a Rex server, a service or an updater.
No developer tools are required to run it.

CONNECT TO AN EXISTING SERVER

1. For SSH, first verify the server's host key with your administrator
   and set up Windows OpenSSH with your own key or agent. In PowerShell
   check that the following works without a password prompt. Replace
   devbox with your own trusted SSH alias.

       ssh -o BatchMode=yes -o StrictHostKeyChecking=yes devbox exit

2. On first launch choose Enter endpoint. Give the host a name and enter
   your own address, for example ssh://devbox or a trusted HTTPS URL.
   For another server later, choose Add host, then Enter an endpoint.

3. Select the host and open a session. If the SSH server uses a
   non-default socket, include the absolute path in the URL.
   The SSH client must support forwarding to Unix sockets with -W.

To start from PowerShell in the application directory, you can run

    .\Tools\rex-rune.exe --endpoint ssh://devbox

SETTINGS AND UPDATES

Your SSH configuration and keys stay on the PC. They are never included
in a public download. The ZIP needs no setup and still uses the normal
Windows user profile for settings. The default settings folder is
%APPDATA%\rex-rune. Existing Rex Rune preferences may be reused.
For a separate workspace, use --config with a new workspace.json path.

For updates, close the app and download the next release. Extract the
ZIP into a new folder or run the new MSI. To remove the portable copy,
delete its folder. To remove the installed copy, use Windows Settings,
Apps, Installed apps. Your settings and remote sessions are kept.

Releases and SHA-256 checksums
https://github.com/thapecroth/rex-rune/releases

Connection guide
https://github.com/thapecroth/rex-rune/blob/windows-release/docs/hosts.md#ssh-hosts

This is an unsigned community build. See LICENSE.txt and Third-party
notices.txt for credits, licenses and source information.
