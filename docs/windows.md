# Windows desktop and console clients

These unsigned x64 builds contain the client. Install the Windows Rex server
separately for local terminals, or connect to a remote host.

## Local Windows server

Install the [Windows server from Superlogical](https://www.superlogical.com/rex/docs/windows/installation)
and keep `rex.exe` and `OpenConsole.exe` together. With the directory on your
user PATH, open a new PowerShell window and run the following. Here `$dir`
is the folder containing your built Rex Rune client.

```powershell
rex server start
rex server status
& "$dir\rex-rune.exe" --endpoint unix:///rex/server.sock --new work
```

Use `--session work` instead of `--new work` to reopen that session.
Closing the window leaves the terminal running. `rex ls` lists sessions.
The [server](https://www.superlogical.com/rex/docs/windows/running) runs until
you stop it or sign out. Stopping it ends the running programs in its sessions.

The built-in Local host keeps its saved address `unix:///rex/server.sock`.
On Windows this selects `\\.\pipe\rex-<SID>` for your account. The client
checks the owner and opens the control and terminal connections directly.
It needs no WSL, SSH server, TCP port or firewall change. The server's own
default `npipe:` URL works in `REX_SERVER` and `--endpoint`. Custom pipe names
and nonempty `REX_RUNTIME_DIR` are unsupported.

### Optional remote access

Local setup leaves Tailscale off. To access every session on this server from
your other devices, use **Settings → Server → Built-in Tailscale**. Rex joins
your tailnet as a separate device. Use **Copy** next to the sign-in link,
open it in your browser and sign in privately. Keep access for other tailnet
members off. Once HTTPS is available, use the **Tailscale address** in
**Add host** on another device signed in with the same account.

This shares live terminals, including the ability to type commands. It does
not move sessions or change a separate SSH host. The PC and server must stay
running. See [Rex remote access](https://www.superlogical.com/rex/docs/linux/remote-access)
for MagicDNS and HTTPS requirements.

The switch applies to the running server. To turn it off, use the same
switch or run `rex server tailscale off`. To remove the device's login, use
`rex server tailscale logout`. Keep sign-in links and server logs out of bug reports.

## Build

Follow the [Windows prerequisites](building.md#windows) for Rust MSVC, Zig
and the Visual Studio C++ tools with a Windows SDK. Use Python 3.11 or newer
and an x64 Developer PowerShell in the checkout. The build needs `rc.exe`
from the SDK and `editbin.exe` from MSVC on `PATH`.

```powershell
$dir = Join-Path $env:LOCALAPPDATA 'Programs\Rex Rune'
python scripts/windows-app.py --output $dir
if ($LASTEXITCODE -ne 0) { throw "Windows build failed" }
& "$dir\rex-rune.exe" --version
& "$dir\Rex Rune.exe"
```

Choose a **new** directory. Without `--output`, the script uses
`dist\Rex Rune` under the checkout. Neither choice requires administrator
access or changes `PATH`. The script runs Cargo with `--locked`, adds icon
and version resources, checks all three executables, then puts the finished
folder in place. It leaves any existing destination alone.

| File | Use |
| --- | --- |
| `Rex Rune.exe` | Open a desktop window without a console. |
| `rex-rune.exe` | Run the same client from PowerShell with help, output and exit status. |
| `Rex Local.exe` | Start the personal Windows server and open the GUI from a local shortcut. |
| `SHA256SUMS.txt` | Compare the local builds with `Get-FileHash`. The hashes do not authenticate a publisher. |

To test a connection, replace the example with your own trusted endpoint.

```powershell
& "$dir\rex-rune.exe" --endpoint https://rex.example.org
```

See [Hosts](hosts.md) for supported endpoints. Settings stay outside the
package. The build does not copy your configuration or credentials. Keep
the package local. See the [icon credits](../resources/icons/README.md)
before considering redistribution.

## Optional Start menu shortcuts

From the checkout, use the same `$dir` as above. Omit `-AppDirectory` if
you built in the default `dist\Rex Rune` folder.

```powershell
.\scripts\windows-shortcut.ps1 -AppDirectory $dir
```

This creates **Rex Rune** in your Start menu. It points directly at the
GUI and uses the normal workspace. No Python or PowerShell runs at launch.
Add `-WhatIf` to preview the change, or pass `-ShortcutDirectory` with
an existing folder to put the link there. Existing shortcuts are never
replaced. Keep the app folder at the same path after creating a shortcut.

### Start the local server on demand

To create **Rex Rune - Local** with a separate workspace, supply the path to
your installed server. Use a new profile name or reuse an existing local profile.

```powershell
.\scripts\windows-shortcut.ps1 -AppDirectory $dir -ProfileName Local -LocalServer (Get-Command rex.exe).Source
```

This shortcut runs a native launcher. It asks Rex to start the personal server
if needed, then opens the local host. Use **New session** if the server is empty.
This creates no service or sign-in entry. Regular client launches and reconnects
only attach. Keep the client folder and server at the paths used to create
the shortcut.

To request owner-only Tailscale on every **new** server started by this
shortcut, add `-StartTailscale` when creating it. This is optional. The launcher
leaves an already running server's settings unchanged. To stop enabling
Tailscale on future starts, recreate the shortcut without that option.
Turning off the live switch alone lasts until the next server start.

### Private profiles

Use a short name made of letters, digits, underscores or hyphens, starting
with a letter or digit. Each name gets a separate workspace under
`%APPDATA%\rex-rune\profiles\start-<name>` (or under `REX_CONFIG_DIR`).
The profile stays local. The shortcut contains its path, so keep both out
of source control. To recreate a link, remove the old link and supply
`-AppDirectory` and `-ProfileName`. For a shortcut that also starts the
server, include `-LocalServer` again and optionally `-StartTailscale`.
The script reuses your existing workspace without editing it. Remove a
profile folder only if you want to discard its settings and saved selections.

On builds with [Windows SSH attachment](hosts.md#ssh-hosts), you can start
with an existing Windows OpenSSH alias. Replace `devbox` with your own
alias after verifying the server key and setting up non-interactive login
outside the app. The script stores only the alias as an SSH endpoint. It
never reads keys or connects to the server. Remote control and shared
host sync start off for this profile. An inherited `REX_SERVER` takes
priority over saved hosts.

```powershell
.\scripts\windows-shortcut.ps1 -AppDirectory $dir -ProfileName Work -SshAlias devbox
```

### Optional theme

For a new profile, `-ThemeFile` copies a [custom theme](configuration.md#themes)
beside its workspace and selects it for the interface and terminal. Use
a trusted file up to 256 KiB. The app parses it when the profile opens.
You may combine `-SshAlias` and `-ThemeFile` on the same command.

For example, to try [Obsidian](https://github.com/mbadolato/iTerm2-Color-Schemes/blob/812b65b2054134e6f359d997cc0149f211ac1ef4/ghostty/Obsidian)
from iTerm2-Color-Schemes, download and check this specific revision. The
theme is downloaded only when you run these commands.

```powershell
$themeDir = New-Item -ItemType Directory -Path (Join-Path $env:TEMP ("rex-theme-" + [guid]::NewGuid()))
$theme = Join-Path $themeDir.FullName 'Obsidian'
$url = 'https://raw.githubusercontent.com/mbadolato/iTerm2-Color-Schemes/812b65b2054134e6f359d997cc0149f211ac1ef4/ghostty/Obsidian'
curl.exe --proto '=https' --proto-redir '=https' -fsSL $url -o $theme
if ($LASTEXITCODE -ne 0) { throw 'Theme download failed' }
$expected = '6691a6424073d507fce6f4a56e54cb1b2b62e7bb981d28a6eb1547f04a75c69a'
if ((Get-FileHash -LiteralPath $theme -Algorithm SHA256).Hash -ne $expected) { throw 'Theme checksum mismatch' }
.\scripts\windows-shortcut.ps1 -AppDirectory $dir -ProfileName Night -ThemeFile $theme
```

The new **Rex Rune - Night** shortcut uses the copy in the profile. You
can remove the temporary download after setup. To add a palette to an
existing profile, put it in the `themes` folder beside `workspace.json`
and select it in Settings.

## Update or remove

Close the app before moving its folder. To update, build into a new folder
and check the console client's version. Move the old folder aside and put
the new one at the previous path. Keep the old copy until you have verified
the upgrade. To uninstall, remove any shortcuts you made and the package
folder. Your settings and remote sessions remain.

## Check the build helper

```powershell
python scripts/test-windows-app.py
python scripts/test-windows-shortcut.py
$test = Join-Path $env:TEMP ("rex-local-" + [guid]::NewGuid() + ".exe")
rustc --edition=2024 --test scripts/windows-local.rs -o $test
if ($LASTEXITCODE -eq 0) { & $test }
```

These tests check the icon directory, executable headers and refusal to
overwrite an existing folder. The build itself also runs both clients
with `--version` and the console client with `--help`.
The Windows shortcut tests use temporary folders and real shell links
without launching the app, contacting a host or touching the Start menu.
The launcher tests check local paths, accepted arguments and opt-in
Tailscale settings without starting a server.
