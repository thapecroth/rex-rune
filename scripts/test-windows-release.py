#!/usr/bin/env python3
"""Offline packaging tests. No compiler, Start menu change or server required."""
from pathlib import Path
import runpy
import tempfile
import unittest
import xml.etree.ElementTree as ET
import zipfile

SCRIPTS = Path(__file__).resolve().parent
release = runpy.run_path(str(SCRIPTS / 'windows-release.py'))


class DistributionTests(unittest.TestCase):
    def test_zip_allowlist_and_top_level_gui(self):
        with tempfile.TemporaryDirectory() as temp:
            folder = Path(temp)
            app = folder / 'Rex Rune'
            (app / 'Tools').mkdir(parents=True)
            for name in release['FILES']:
                (app / name).write_text(name, encoding='utf-8')
            (app / 'workspace.json').write_text('private')
            (app / 'Tools/dev.pdb').write_text('debug')
            archive = release['portable'](app, folder)
            with zipfile.ZipFile(archive) as z:
                self.assertEqual(z.namelist(), [f'Rex Rune/{name}' for name in release['FILES']])
                self.assertEqual(z.read('Rex Rune/Rex Rune.exe'), b'Rex Rune.exe')
                self.assertEqual(z.read('Rex Rune/Tools/rex-rune.exe'), b'Tools/rex-rune.exe')

    def test_builder_paths_block_release(self):
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            path = directory / 'artifact'
            for encoding in ('utf-8', 'utf-16-le'):
                path.write_bytes(str(directory).upper().encode(encoding))
                with self.assertRaises(ValueError):
                    release['check_private_paths'](path, [directory])
            path.write_bytes(b'No path')
            release['check_private_paths'](path, [directory])

    def test_installer_scope_and_payload(self):
        xml = ET.parse(SCRIPTS / 'windows-release.wxs')
        ns = {'w': 'http://schemas.microsoft.com/wix/2006/wi'}
        package = xml.find('.//w:Package', ns)
        self.assertEqual(package.get('InstallScope'), 'perUser')
        self.assertEqual(package.get('InstallPrivileges'), 'limited')
        self.assertEqual([v.get('Root') for v in xml.findall('.//w:RegistryValue', ns)], ['HKCU'] * 2)
        sources = {f.get('Source').replace('\\', '/') for f in xml.findall('.//w:File', ns)}
        self.assertEqual(sources, {'Rex Rune/' + name for name in release['FILES']})
        shortcut = xml.find('.//w:Shortcut', ns)
        self.assertEqual(shortcut.get('Directory'), 'ProgramMenuFolder')
        self.assertEqual(shortcut.get('Target'), '[#Gui]')
        for tag in ('CustomAction', 'ServiceInstall', 'Environment'):
            self.assertEqual(xml.findall(f'.//w:{tag}', ns), [])


if __name__ == '__main__':
    unittest.main()
