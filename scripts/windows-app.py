#!/usr/bin/env python3
"""Build a local x64 Windows desktop app and console client in a new folder.

Run from a Visual Studio Developer PowerShell. See docs/windows.md for setup.
Nothing is installed or registered by default.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / 'dist' / 'Rex Rune'
CLI = 'rex-rune.exe'
GUI = 'Rex Rune.exe'


def icon():
    """ICO directory followed by the same native PNGs as the desktop entry."""
    sizes = (32, 128, 256)
    directory = bytearray(struct.pack('<HHH', 0, 1, len(sizes)))
    images = bytearray()
    offset = len(directory) + 16 * len(sizes)
    for size in sizes:
        path = ROOT / f'resources/icons/{size}x{size}/apps/dev.shuv.rex-rune.png'
        image = path.read_bytes()
        if image[:8] != b'\x89PNG\r\n\x1a\n' or struct.unpack_from('>II', image, 16) != (size, size):
            raise ValueError(f'expected a {size}px PNG at {path}')
        dimension = size % 256  # zero means 256 in an ICO directory
        directory.extend(struct.pack('<BBBBHHII', dimension, dimension, 0, 0, 1, 32,
                                     len(image), offset + len(images)))
        images.extend(image)
    return directory + images


def resources(directory, version):
    # Keep paths out of the .rc file so non-ASCII checkout names work too.
    if not re.fullmatch(r'[0-9]+\.[0-9]+\.[0-9]+', version):
        raise ValueError(f'expected a three-part Cargo version, got {version!r}')
    numeric = version.replace('.', ',') + ',0'
    (directory / 'app.ico').write_bytes(icon())
    (directory / 'app.rc').write_text(f'''1 ICON "app.ico"
1 VERSIONINFO
FILEVERSION {numeric}
PRODUCTVERSION {numeric}
FILEOS 0x40004
FILETYPE 1
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "FileDescription", "Rex Rune\\0"
            VALUE "FileVersion", "{version}\\0"
            VALUE "ProductName", "Rex Rune\\0"
            VALUE "ProductVersion", "{version}\\0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
''', encoding='ascii')
    subprocess.run(['rc.exe', '/nologo', 'app.rc'], cwd=directory, check=True)
    return directory / 'app.res'


def compile_client(resource):
    # Ask Cargo for its actual artifact, including a non-default CARGO_TARGET_DIR.
    # The extra linker input belongs only to this binary, never to the probes.
    result = subprocess.run(
        ['cargo', 'rustc', '--locked', '--release', '--bin', 'rex-rune',
         '--message-format=json-render-diagnostics', '--', '-C', f'link-arg={resource}'],
        cwd=ROOT, check=True, stdout=subprocess.PIPE)
    for line in result.stdout.splitlines():
        message = json.loads(line)
        if (message['reason'] == 'compiler-artifact' and message.get('executable')
                and message['target']['name'] == 'rex-rune'):
            return Path(message['executable'])
    raise ValueError('Cargo reported no rex-rune executable')


def compile_launcher(directory, resource):
    # Keep the linker's PDB, which may contain build paths, outside the package.
    binary = resource.parent / 'Rex Local.exe'
    launcher = directory / 'Rex Local.exe'
    subprocess.run(['rustc', '--edition=2024', '-O', 'scripts/windows-local.rs',
                    '-C', f'link-arg={resource}', '-o', binary], cwd=ROOT, check=True)
    check_image(binary, 2)
    shutil.copyfile(binary, launcher)
    return launcher


def check_image(path, subsystem):
    """Require an x64 PE32+ image with the requested Windows subsystem."""
    with path.open('rb') as file:
        if file.read(2) != b'MZ':
            raise ValueError(f'{path} is not a Windows executable')
        file.seek(0x3c)
        file.seek(int.from_bytes(file.read(4), 'little'))
        header = file.read(94)
    if (header[:6] != b'PE\0\0\x64\x86' or header[24:26] != b'\x0b\x02'
            or int.from_bytes(header[92:94], 'little') != subsystem):
        raise ValueError(f'expected an x64 Windows executable with subsystem {subsystem} at {path}')


def package(destination):
    if destination.exists():
        raise FileExistsError(f'choose a new output folder or move the old one aside: {destination}')
    version = tomllib.loads((ROOT / 'Cargo.toml').read_text(encoding='utf-8'))['package']['version']
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=destination.parent) as tmp:
        work = Path(tmp)
        app = work / 'package'
        app.mkdir()
        resource = resources(work, version)
        binary = compile_client(resource)
        cli, gui = app / CLI, app / GUI
        shutil.copyfile(binary, cli)
        check_image(cli, 3)
        got = subprocess.check_output([cli, '--version'], text=True).strip()
        if got != f'rex-rune {version}':
            raise ValueError(f'unexpected client version: {got!r}')
        subprocess.run([cli, '--help'], check=True, stdout=subprocess.DEVNULL)
        # Preserve Rust's CRT startup. Change only the desktop copy so a terminal
        # invocation of the console client still has stdout, stderr and exit status.
        shutil.copyfile(cli, gui)
        subprocess.run(['editbin.exe', '/nologo', '/subsystem:windows', gui], check=True)
        check_image(gui, 2)
        subprocess.run([gui, '--version'], check=True, timeout=30)
        launcher = compile_launcher(app, resource)
        shutil.copyfile(ROOT / 'LICENSE', app / 'LICENSE')
        shutil.copyfile(ROOT / 'resources/icons/README.md', app / 'icon-credits.md')
        shutil.copyfile(ROOT / 'resources/fonts/SymbolsNerdFont-LICENSE', app / 'SymbolsNerdFont-LICENSE')
        with (app / 'SHA256SUMS.txt').open('w', encoding='ascii', newline='\n') as sums:
            for path in (cli, gui, launcher):
                with path.open('rb') as file:
                    digest = hashlib.file_digest(file, 'sha256').hexdigest()
                sums.write(f'{digest}  {path.name}\n')
        # On Windows rename refuses an existing target, even if it appeared mid-build.
        app.rename(destination)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, default=OUTPUT, help='new folder (default: dist/Rex Rune)')
    args = parser.parse_args()
    if sys.platform != 'win32':
        parser.error('use a Windows x64 Developer PowerShell')
    for tool in ('cargo.exe', 'rustc.exe', 'rc.exe', 'editbin.exe'):
        if not shutil.which(tool):
            parser.error(f'{tool} is missing, check the Rust MSVC and Windows SDK setup')
    try:
        package(args.output.absolute())
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        sys.exit(f'windows-app: {error}')
    print(f'Built unsigned Windows clients in {args.output.absolute()}')


if __name__ == '__main__':
    main()
