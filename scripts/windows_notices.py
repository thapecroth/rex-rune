"""Collect notices for the locked Windows client. Run from windows-release.py."""
from collections import defaultdict
from html.parser import HTMLParser
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tarfile

ROOT = Path(__file__).resolve().parents[1]
TARGET = 'x86_64-pc-windows-msvc'
# The pinned crate releases below leave the license text out of their archives.
# Preserve the source revisions and texts in resources/windows-notices.txt.
EXTERNAL = {
    'accesskit': '0.25.2',
    'accesskit_consumer': '0.39.3',
    'rune-accesskit-windows': '0.35.2',
    'clipboard-win': '5.4.3',
    'profiling': '1.0.18',
    'taffy': '0.15.1',
}
# Only include the Zig packages used by the VT build, even in a shared cache.
ZIG_PACKAGES = {
    'aro-0.0.0-JSD1QtuBNwCASyBtNF3pqTl_W3oAJQGEVyFAtrBSE_Pa': 'Aro',
    'N-V-__8AAB0eQwD-0MdOEBmz7intriBReIsIDNlukNVoNu6o': 'zlib',
    'N-V-__8AADYiAAB_80AWnH1AxXC0tql9thT-R-DYO1gBqTLc': 'Wuffs pixel fixtures',
    'N-V-__8AAGmZhABbsPJLfbqrh6JTHsXhY6qCaLAQyx25e0XE': 'Highway',
    'N-V-__8AAP5JWgCGP_AD0teWpa4krRvE9VPZzvviGdbmN4jI': 'Wuffs',
    'translate_c-2.0.0-Q_BUWltOBwBYABF84EUL208pIFeUIwbBs29FmVBaafN5': 'Zig translate-c',
    'uucode-0.2.0-ZZjBPoGFVgCiflJNFc6Io8xzC67B6PA5bUkk4LT0kCxg': 'uucode',
}
TERMS = re.compile(r'^(?:licen[cs]e|copying|copyright|notice|unlicense)(?:\b|_)', re.I)


def run(*args):
    return subprocess.check_output(args, cwd=ROOT, encoding='utf-8').strip()


class PlainText(HTMLParser):
    """Keep Rust's bundled notices as text, without shipping HTML or links to local files."""

    def __init__(self):
        super().__init__()
        self.text = []

    def handle_data(self, data):
        self.text.append(data)

    def handle_endtag(self, tag):
        if tag in ('p', 'h1', 'h2', 'h3', 'div', 'pre', 'li', 'section', 'td', 'tr'):
            self.text.append('\n')


def rust_packages():
    rows = run('cargo', 'tree', '--frozen', '--target', TARGET,
               '--edges', 'normal', '--prefix', 'none', '--format', '{p}')
    wanted = {(s.split()[0], s.split()[1].removeprefix('v')) for s in rows.splitlines()}
    meta = json.loads(run('cargo', 'metadata', '--frozen', '--format-version', '1'))
    selected = [p for p in meta['packages'] if (p['name'], p['version']) in wanted]
    if len(selected) != len(wanted):
        raise ValueError('ambiguous Cargo package list, review the Windows dependency notices')
    return sorted(selected, key=lambda p: (p['name'], p['version']))


def write_notices(output):
    # Never print Cargo's manifest paths or copy arbitrary files from the build directory.
    records = defaultdict(set)
    index = []
    packages = rust_packages()
    theme = Path(next(p for p in packages if p['name'] == 'rune-theme-opencode')['manifest_path']).parent
    rune = theme.parents[1]
    records[(rune / 'THIRD_PARTY_NOTICES.md').read_text(encoding='utf-8').strip()].add('Rune')
    for filename in ('FONT_NOTICE.txt', 'OFL.txt'):
        notice = rune / 'crates/rune-kit-core/assets/math' / filename
        records[notice.read_text(encoding='utf-8-sig').strip()].add('KaTeX fonts')
    for p in packages:
        name, version, license_id = p['name'], p['version'], p['license']
        if not license_id:
            raise ValueError(f'missing license for {name}')
        label = f'{name} {version}'
        index.append(f'{label}  |  {license_id}')
        folder = Path(p['manifest_path']).parent
        files = [f for f in folder.iterdir() if f.is_file() and TERMS.match(f.name)]
        if EXTERNAL.get(name) == version:
            continue
        if not files and folder.is_relative_to(rune) and license_id in ('MIT', 'MIT AND OFL-1.1'):
            files = [rune / 'LICENSE']
        if name == 'rune-highlights':
            files = [rune / 'LICENSE', *folder.glob('vendor/**/LICENSE.md')]
            if len(files) != 2:
                raise ValueError('check Rune syntax highlighter notices')
        if not files and folder == ROOT / 'vendor/rune/crates/rune':
            files = [ROOT / 'vendor/rune/LICENSE']
        if not files:
            raise ValueError(f'review missing notice for {label}')
        for f in files:
            records[f.read_text(encoding='utf-8-sig').strip()].add(label)
    fonts = sorted(theme.rglob('*-LICENSE.txt'))
    if {f.name for f in fonts} != {'IBMPlexMono-LICENSE.txt', 'Inter-LICENSE.txt'}:
        raise ValueError('check the Rune theme fonts')
    for path in fonts:
        records[path.read_text(encoding='utf-8-sig').strip()].add(path.name)
    for name, path in (
        ('Symbols Nerd Font', ROOT / 'resources/fonts/SymbolsNerdFont-LICENSE'),
        ('Ghostty', Path(os.environ['GHOSTTY_SOURCE_DIR']) / 'LICENSE'),
        ('Zig', Path(shutil.which('zig')).parent / 'LICENSE'),
    ):
        records[path.read_text(encoding='utf-8-sig').strip()].add(name)
    for package, name in ZIG_PACKAGES.items():
        source = Path(os.environ['ZIG_GLOBAL_CACHE_DIR']) / 'p' / f'{package}.tar.gz'
        count = 0
        with tarfile.open(source, 'r:gz') as archive:
            for member in archive:
                if (member.isfile() and member.name.startswith(package + '/')
                        and member.name.count('/') == 1 and TERMS.match(Path(member.name).name)):
                    text = archive.extractfile(member).read().decode('utf-8-sig').strip()
                    records[text].add(f'{name} | {package}')
                    count += 1
        if not count:
            raise ValueError(f'review Zig package {package}')
    sysroot = Path(run('rustc', '--print', 'sysroot'))
    rust = PlainText()
    rust.feed((sysroot / 'share/doc/rust/COPYRIGHT-library.html').read_text(encoding='utf-8'))
    rust.close()
    sections = [
        'Rex Rune for Windows | Third-party notices',
        'Includes code from https://github.com/shuv1337/rex-rune and the pinned dependencies below.',
        'The source for option-ext 0.2.0 (MPL-2.0, unmodified) is available at\n'
        'https://crates.io/api/v1/crates/option-ext/0.2.0/download',
        'Cargo dependencies for Windows x64\n\n' + '\n'.join(index),
    ]
    for text, names in records.items():
        if not text:
            raise ValueError('empty license file')
        sections.append('\n'.join(sorted(names)) + '\n\n' + text)
    sections.append((ROOT / 'resources/windows-notices.txt').read_text(encoding='utf-8').strip())
    sections.append(''.join(rust.text).strip())
    output.write_text(('\n\n' + '=' * 72 + '\n\n').join(sections) + '\n', encoding='utf-8-sig')
