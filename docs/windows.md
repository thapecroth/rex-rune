# Windows desktop and console clients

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
package. The build does not copy your configuration or credentials. Keep
the package local. See the [icon credits](../resources/icons/README.md)
before considering redistribution.

## Update or remove

Close the app before moving its folder. To update, build into a new folder
and check the console client's version. Move the old folder aside and put
the new one at the previous path. Keep the old copy until you have verified
the upgrade. To uninstall, remove any shortcuts you made and the package
folder. Your settings and remote sessions remain.

## Check the build helper

```powershell
python scripts/test-windows-app.py
```

These tests check the icon directory, executable headers and refusal to
overwrite an existing folder. The build itself also runs both clients
with `--version` and the console client with `--help`.
