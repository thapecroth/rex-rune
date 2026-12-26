#!/usr/bin/env python3
"""Exercise real Windows shortcuts in a private directory. No client or SSH runs."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).with_name('windows-shortcut.ps1')
SHELL = ['powershell.exe', '-NoProfile', '-NonInteractive']


@unittest.skipUnless(sys.platform == 'win32', 'requires Windows Script Host')
class ShortcutTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory(prefix='Rex test [1] ')
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.exe = self.root / 'Rex Rune.exe'
        self.exe.touch()
        self.config = self.root / 'private'
        self.env = dict(os.environ, REX_CONFIG_DIR=str(self.config), REX_SERVER='')
        self.work = self.config / 'profiles/start-Work/workspace.json'

    def shortcut(self, *args, success=True):
        result = subprocess.run(
            [*SHELL, '-File', SCRIPT, '-AppDirectory', self.root, '-ShortcutDirectory',
             self.root, *args], env=self.env, capture_output=True)
        self.assertEqual(result.returncode == 0, success, result.stderr)

    def check_link(self, name, arguments, target=None):
        link = self.root / f'{name}.lnk'
        self.assertTrue(link.is_file())
        subprocess.run([*SHELL, '-Command', '''
            $ErrorActionPreference = 'Stop'
            $link = (New-Object -ComObject WScript.Shell).CreateShortcut($env:TEST_LINK)
            if ($link.TargetPath -ne $env:TEST_APP -or
                $link.WorkingDirectory -ne $env:TEST_DIR -or
                $link.Arguments -ne [string]$env:TEST_ARGS) { throw 'Unexpected shortcut' }
        '''], env=dict(self.env, TEST_LINK=str(link), TEST_APP=str(target or self.exe),
                       TEST_DIR=str(self.root), TEST_ARGS=arguments),
                       check=True)

    def test_default_and_existing_shortcut(self):
        self.shortcut('-WhatIf')
        self.assertEqual(list(self.root.iterdir()), [self.exe])
        self.shortcut()
        self.check_link('Rex Rune', '')
        self.assertFalse(self.config.exists())
        link = self.root / 'Rex Rune.lnk'
        before = link.read_bytes()
        self.shortcut(success=False)
        self.assertEqual(link.read_bytes(), before)

    def test_private_profile_and_reuse(self):
        palette = self.root / 'Evening'
        palette.write_text('background = #202436\nforeground = #efefef\n')
        args = ('-ProfileName', 'Work', '-SshAlias', 'devbox', '-ThemeFile', palette)
        self.shortcut(*args, '-WhatIf')
        self.assertFalse(self.config.exists())
        self.shortcut(*args)
        self.check_link('Rex Rune - Work', f'--config "{self.work}"')
        data = json.loads(self.work.read_bytes())
        self.assertEqual(data['last_host'], 'ssh://devbox')
        self.assertEqual(data['hosts'], [dict(label='Work', endpoint='ssh://devbox',
                                              remote_control=False)])
        self.assertFalse(data['sync_shared_hosts'])
        self.assertFalse(data['local_rex_config'])
        self.assertEqual(data['client_label'], 'Windows')
        self.assertEqual(data['chrome_theme'], 'custom:Evening')
        self.assertEqual(data['terminal_theme'], 'follow_chrome')
        self.assertEqual((self.work.parent / 'themes' / palette.name).read_bytes(), palette.read_bytes())
        (self.root / 'Rex Rune - Work.lnk').unlink()
        self.work.write_text('{"font_size": 16}')
        self.shortcut(*args, success=False)
        self.assertFalse((self.root / 'Rex Rune - Work.lnk').exists())
        self.shortcut('-ProfileName', 'Work')
        self.check_link('Rex Rune - Work', f'--config "{self.work}"')
        self.assertEqual(self.work.read_text(), '{"font_size": 16}')

    def test_theme_without_ssh(self):
        theme = self.root / 'Night sky.toml'
        theme.write_text('name = "Night sky"\nground = "#161d28"\n')
        self.shortcut('-ProfileName', 'Work', '-ThemeFile', theme)
        data = json.loads(self.work.read_bytes())
        self.assertNotIn('hosts', data)
        self.assertEqual(data['chrome_theme'], 'custom:Night sky')
        self.assertEqual((self.work.parent / 'themes' / theme.name).read_bytes(), theme.read_bytes())

    def test_local_start_is_explicit_and_uses_only_the_local_profile(self):
        server = self.root / 'rex.exe'
        server.touch()
        launcher = self.root / 'Rex Local.exe'
        args = ('-ProfileName', 'Work', '-LocalServer', server)
        self.shortcut(*args, success=False)
        launcher.touch()
        self.shortcut(*args, '-SshAlias', 'remote', success=False)
        self.shortcut(*args, '-WhatIf')
        self.assertFalse(self.config.exists())
        self.shortcut(*args)
        data = json.loads(self.work.read_bytes())
        self.assertEqual(data['hosts'], [dict(label='Work', endpoint='unix:///rex/server.sock',
                                              remote_control=False)])
        self.assertFalse(data['sync_shared_hosts'])
        expected = f'--server "{server}" --config "{self.work}"'
        self.check_link('Rex Rune - Work', expected, target=launcher)
        (self.root / 'Rex Rune - Work.lnk').unlink()
        self.shortcut('-ProfileName', 'Work', '-StartTailscale', success=False)
        self.shortcut(*args, '-StartTailscale')
        self.check_link('Rex Rune - Work', expected + ' --tailscale', target=launcher)

    def test_bad_inputs_leave_no_profile_or_link(self):
        for args in (['-ProfileName', '../escape'], ['-ThemeFile', self.exe], ['-SshAlias', 'devbox'],
                     ['-ProfileName', 'Work', '-ThemeFile', self.root],
                     ['-ProfileName', 'Work', '-SshAlias', 'not an alias'],
                     ['-ProfileName', 'Work', '-SshAlias', 'ssh://user@example.org']):
            self.shortcut(*args, success=False)
        self.assertEqual(list(self.root.iterdir()), [self.exe])


if __name__ == '__main__':
    unittest.main()
