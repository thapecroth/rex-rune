# Windows desktop and console clients

For a ready-to-run ZIP or an installer, see the
[Windows community release](windows-release.md). The section below covers
building a local client from source.

These are local, unsigned x64 source builds. They run the client only. You
need an existing Rex server to use a terminal pane. There is no Windows
server, updater or background service in this package.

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
and version resources, checks both executables, then puts the finished
folder in place. It leaves any existing destination alone.

| File | Use |
| --- | --- |
| `Rex Rune.exe` | Open a desktop window without a console. |
| `rex-rune.exe` | Run the same client from PowerShell with help, output and exit status. |
| `SHA256SUMS.txt` | Compare the local builds with `Get-FileHash`. The hashes do not authenticate a publisher. |

To test a connection, replace the example with your own trusted endpoint.

```powershell
& "$dir\rex-rune.exe" --endpoint https://rex.example.org
```

See [Hosts](hosts.md) for supported endpoints. Settings stay outside the
package. The build does not copy your configuration or credentials. Use the
[release builder](windows-release.md#build-these-downloads) to bundle the
third-party notices and check the distribution files.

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

### Private profiles

Use a short name made of letters, digits, underscores or hyphens, starting
with a letter or digit. Each name gets a separate workspace under
`%APPDATA%\rex-rune\profiles\start-<name>` (or under `REX_CONFIG_DIR`).
The profile stays local. The shortcut contains its path, so keep both out
of source control. To recreate a link, remove the old link and pass just
`-AppDirectory` and `-ProfileName`. The script reuses your existing
workspace without editing it. Remove a profile folder only if you want to
discard its preferences and saved selections too.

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
```

These tests check the icon directory, executable headers and refusal to
overwrite an existing folder. The build itself also runs both clients
with `--version` and the console client with `--help`.
The Windows shortcut tests use temporary folders and real shell links
without launching the app, contacting a host or touching the Start menu.
