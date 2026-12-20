#!/usr/bin/env python3
"""Prepare the Windows community ZIP, optional per-user MSI and checksums.

Run in a clean checkout of windows-release. See docs/windows-release.md.
This command uses only local inputs. It neither publishes nor installs.
"""
import argparse
import hashlib
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile
import tomllib
import zipfile

SCRIPTS = Path(__file__).resolve().parent
ROOT = SCRIPTS.parent
APP = runpy.run_path(str(SCRIPTS / 'windows-app.py'))
NOTICES = runpy.run_path(str(SCRIPTS / 'windows_notices.py'))
PREFIX = 'Rex-Rune-Windows-x64'
FILES = ('Rex Rune.exe', 'Tools/rex-rune.exe', 'Read me.txt', 'LICENSE.txt',
         'Third-party notices.txt')


def configure(root):
    # Cross-target flags keep the host compiler's procedural macros dynamically linked.
    flags = []
    for source, dest in ((Path.home(), '/home/builder'), (root, '/build')):
        for spelling in (str(source), source.as_posix()):
            flags.append(f'--remap-path-prefix={spelling}={dest}')
    flags.extend(['-C', 'target-feature=+crt-static', '-C', 'link-arg=/PDBALTPATH:%_PDB%'])
    os.environ.update(CARGO_BUILD_TARGET=NOTICES['TARGET'], CARGO_NET_OFFLINE='true',
                      CARGO_PROFILE_RELEASE_STRIP='symbols',
                      CARGO_ENCODED_RUSTFLAGS='\x1f'.join(flags),
                      REX_RUNE_NO_UPDATE_CHECK='1')
    os.environ.pop('REX_SERVER', None)


def sha256(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def check_private_paths(path, folders):
    data = path.read_bytes().lower()
    for folder in folders:
        for spelling in (str(folder), folder.as_posix()):
            for encoding in ('utf-8', 'utf-16-le'):
                if spelling.lower().encode(encoding) in data:
                    raise ValueError(f'local build path found in {path.name}')


def payload(work):
    raw = work / 'built'
    APP['package'](raw)
    app = work / 'Rex Rune'
    (app / 'Tools').mkdir(parents=True)
    shutil.copyfile(raw / APP['GUI'], app / 'Rex Rune.exe')
    shutil.copyfile(raw / APP['CLI'], app / 'Tools/rex-rune.exe')
    shutil.copyfile(raw / 'LICENSE', app / 'LICENSE.txt')
    shutil.copyfile(ROOT / 'resources/windows-readme.txt', app / 'Read me.txt')
    NOTICES['write_notices'](app / 'Third-party notices.txt')
    return app


def portable(app, output):
    target = output / f'{PREFIX}-Portable.zip'
    with zipfile.ZipFile(target, 'x', compression=zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for name in FILES:
            z.write(app / name, f'{app.name}/{name}')
    with zipfile.ZipFile(target) as z:
        if z.testzip() is not None:
            raise ValueError('corrupt portable ZIP')
    return target


def installer(work, output, tools):
    version = tomllib.loads((ROOT / 'Cargo.toml').read_text(encoding='utf-8'))['package']['version']
    target = output / f'{PREFIX}-Setup.msi'
    (work / 'app.ico').write_bytes(APP['icon']())
    terms = (ROOT / 'LICENSE').read_text(encoding='ascii')
    text = terms.replace('\\', r'\\').replace('{', r'\{').replace('}', r'\}').replace('\n', '\\par\n')
    (work / 'license.rtf').write_text(
        r'{\rtf1\ansi{\fonttbl{\f0 Segoe UI;}}\f0\fs18 '
        r'\b Rex Rune for Windows x64\b0\par '
        r'Installs the client and a Start menu shortcut for this account. '
        r'Connect to an existing Rex server after setup.\par\par ' + text + '}',
        encoding='ascii')
    subprocess.run([tools / 'candle.exe', '-nologo', '-arch', 'x64', '-wx',
                    f'-dVersion={version}', SCRIPTS / 'windows-release.wxs'], cwd=work, check=True)
    subprocess.run([tools / 'light.exe', '-nologo', '-ext', str(tools / 'WixUIExtension.dll'),
                    '-cultures:en-us', '-spdb', '-out', target, 'windows-release.wixobj'],
                   cwd=work, check=True)
    return target


def release(folder, root, tools):
    if folder.exists():
        raise FileExistsError('choose a new output directory')
    if sha256(ROOT / 'resources/fonts/SymbolsNerdFont-Regular.ttf') != (
            '90a05f83fda13c9e2966cf5292387612b47a2cdeeb2b1416af74a9150637b882'):
        raise ValueError('review the release font and notices before packaging')
    configure(root)
    folder.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=folder.parent) as tmp:
        work = Path(tmp)
        output = work / 'publish'
        output.mkdir()
        os.environ['REX_CONFIG_DIR'] = str(work / 'test-config')
        app = payload(work)
        for name in FILES:
            check_private_paths(app / name, [Path.home(), root, work])
        assets = [portable(app, output)]
        if tools is not None:
            msi = installer(work, output, tools)
            check_private_paths(msi, [Path.home(), root, work])
            assets.append(msi)
        (output / 'SHA256SUMS.txt').write_text(
            ''.join(f'{sha256(f)}  {f.name}\n' for f in assets), encoding='ascii', newline='\n')
        output.rename(folder)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', required=True, type=Path, help='new release output folder')
    parser.add_argument('--build-root', type=Path, default=ROOT, help='path to remap in the binary')
    parser.add_argument('--wix', type=Path, help='WiX 3.14.1 tools folder, omit for ZIP only')
    args = parser.parse_args()
    if sys.platform != 'win32':
        parser.error('use a Windows x64 Developer PowerShell')
    for key in ('GHOSTTY_SOURCE_DIR', 'ZIG_GLOBAL_CACHE_DIR'):
        if not os.environ.get(key):
            parser.error(f'set {key} from the Ghostty prefetch step')
    if args.wix and not all((args.wix / f).is_file()
                            for f in ('candle.exe', 'light.exe', 'WixUIExtension.dll')):
        parser.error('expected the WiX 3.14.1 tools folder')
    try:
        release(args.output.resolve(), args.build_root.resolve(), args.wix.resolve() if args.wix else None)
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        sys.exit(f'windows-release: {error}')
    print(f'Unsigned release assets ready for verification in {args.output.resolve()}')


if __name__ == '__main__':
    main()
