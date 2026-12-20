#!/usr/bin/env python3
"""Test the Windows package builder without Cargo, a server or a live user profile."""
from pathlib import Path
import runpy
import struct
import tempfile
import unittest

builder = runpy.run_path(str(Path(__file__).with_name('windows-app.py')))


class PackageTests(unittest.TestCase):
    def test_icon_directory(self):
        icon = builder['icon']()
        self.assertEqual(struct.unpack_from('<HHH', icon), (0, 1, 3))
        for i, size in enumerate((32, 128, 256)):
            width, height, _, _, planes, bits, length, offset = struct.unpack_from(
                '<BBBBHHII', icon, 6 + 16 * i)
            self.assertEqual((width or 256, height or 256, planes, bits), (size, size, 1, 32))
            png = builder['ROOT'] / f'resources/icons/{size}x{size}/apps/dev.shuv.rex-rune.png'
            self.assertEqual(icon[offset:offset + length], png.read_bytes())

    def test_subsystems(self):
        with tempfile.TemporaryDirectory() as tmp:
            binary = Path(tmp) / 'test.exe'
            header = bytearray(256)
            header[:2] = b'MZ'
            struct.pack_into('<I', header, 0x3c, 128)
            header[128:134] = b'PE\0\0\x64\x86'
            struct.pack_into('<H', header, 128 + 24, 0x20b)
            for subsystem in (2, 3):
                struct.pack_into('<H', header, 128 + 92, subsystem)
                binary.write_bytes(header)
                builder['check_image'](binary, subsystem)
                with self.assertRaises(ValueError):
                    builder['check_image'](binary, 5 - subsystem)
            binary.write_bytes(header[:150])
            with self.assertRaises(ValueError):
                builder['check_image'](binary, 3)

    def test_existing_folder_is_never_a_staging_area(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            (folder / 'user.txt').write_text('keep')
            with self.assertRaises(FileExistsError):
                builder['package'](folder)
            self.assertEqual([file.name for file in folder.iterdir()], ['user.txt'])
            self.assertEqual((folder / 'user.txt').read_text(), 'keep')


if __name__ == '__main__':
    unittest.main()
