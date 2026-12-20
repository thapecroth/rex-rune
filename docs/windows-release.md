# Rex Rune for Windows x64

[Get the latest community build](https://github.com/thapecroth/rex-rune/releases/latest)

Choose one download. Both are clients for an existing Rex server.

| Download | How to open it |
| --- | --- |
| [Portable ZIP](https://github.com/thapecroth/rex-rune/releases/latest/download/Rex-Rune-Windows-x64-Portable.zip) | Choose **Extract All** and open **Rex Rune.exe** in the extracted folder. |
| [Setup MSI](https://github.com/thapecroth/rex-rune/releases/latest/download/Rex-Rune-Windows-x64-Setup.msi) | Run the installer and open **Rex Rune (Community)** from Start. |

Both downloads are unsigned. Windows may show an unknown-publisher warning.
Use the [SHA-256 checksums](https://github.com/thapecroth/rex-rune/releases/latest/download/SHA256SUMS.txt)
from the **same release** to check the downloaded bytes. The checksums
alone cannot authenticate the publisher.

```powershell
Get-FileHash .\Rex-Rune-Windows-x64-Portable.zip -Algorithm SHA256
```

## Connect a new PC

For SSH, set up Windows OpenSSH on that PC and verify the server's host
key with a trusted source before connecting. Replace `devbox` with your own
alias. The command should finish without asking for a password.

```powershell
ssh -o BatchMode=yes -o StrictHostKeyChecking=yes devbox exit
```

On first launch, choose **Enter endpoint…**, give the host a name and
enter `ssh://devbox`. For another server later, use **Add host → Enter
an endpoint…**. The client uses Windows OpenSSH to reach an existing
Rex socket. [SSH requirements and custom socket paths](hosts.md#ssh-hosts)
describe the details. If your server already has an HTTPS URL, enter that
URL instead. The console client in `Tools` also accepts `--endpoint`.

The portable build runs from the extracted folder. Both builds use
`%APPDATA%\rex-rune` for normal settings and the current user's SSH setup.
No accounts, keys or custom profiles are included. See the
[optional profile and theme guide](windows.md#private-profiles) to create
a separate local workspace. Ctrl+click opens web links in the default browser.

## Update or remove

Close the client before updating. Extract the next ZIP into a new folder
or run the newer MSI. The installer uses `%LOCALAPPDATA%\Rex Rune Community`
and adds one Start menu shortcut for the current user. Neither package
installs an updater, changes `PATH` or runs a local Rex server.

Remove the portable copy by deleting its folder. Remove the installed
copy from **Settings → Apps → Installed apps**. Settings and remote
sessions remain.

## Build these downloads

Use the `windows-release` branch and [Windows build prerequisites](building.md#windows)
in an x64 Developer PowerShell. The release uses Rust 1.99.1 MSVC, Zig
0.17.1 with its bundled license, and Python 3.11. The Rust distribution
needs its standard library copyright notices in `share/doc/rust`.
To build the MSI as well, put the [WiX 3.14.1](https://github.com/wixtoolset/wix3/releases/tag/wix3141rtm)
tools in a separate directory. The build accepts the `tools` folder of the
signed `wix` NuGet package. Verify the package before use.

```powershell
$build = New-Item -ItemType Directory (Join-Path $env:TEMP ("rex-build-" + [guid]::NewGuid()))
$env:ZIG_GLOBAL_CACHE_DIR = Join-Path $build.FullName 'zig-cache'
$env:CARGO_TARGET_DIR = Join-Path $build.FullName 'target'
$env:CARGO_PROFILE_RELEASE_OPT_LEVEL = '2'
$env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = '24'
cargo fetch --locked
if ($LASTEXITCODE -ne 0) { throw 'Cargo fetch failed' }
python scripts/prefetch-ghostty.py --work-dir $build.FullName --zig-cache $env:ZIG_GLOBAL_CACHE_DIR
if ($LASTEXITCODE -ne 0) { throw 'Ghostty prefetch failed' }
$env:GHOSTTY_SOURCE_DIR = Join-Path $build.FullName 'ghostty-src'
python scripts/windows-release.py --output .\dist\windows --wix C:\Tools\wix\tools
```

Omit `--wix` and its argument to build just the ZIP and checksums.
Use a fresh output folder. For an SDK outside Visual Studio's default
locations, set `ZIG_LIBC` and see [custom SDK setup](building.md#windows).
The release helper uses the offline Cargo cache, links the C runtime
statically, and checks the GUI, console client, third-party notices and ZIP.
It stages only five named files. A local build under a common temporary
root can supply `--build-root` to remap that path as well.

Review the [community artwork](../resources/icons/README.md),
[program monograms](../resources/program-icons/NOTICE.md) and
[font subset](../resources/fonts/README.md) on this branch when merging
upstream changes. Recheck the pinned Zig packages and supplementary
notices when updating dependencies.

Run the following checks before publishing. Also compare the extracted MSI
and ZIP byte for byte, test with a fresh profile, check imported DLLs, scan
for private data, and scan the final assets with a local antivirus tool.

```powershell
python scripts/test-windows-app.py
python scripts/test-windows-shortcut.py
python scripts/test-windows-release.py
cargo test --locked --release --all-features
```
