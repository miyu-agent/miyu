#!/usr/bin/env python3
# 桌面安装包版本换算（packaging/installer-version.py，方案 A）单元测试。
#   python3 -m unittest packaging/test-installer-version.py -v
import importlib.util, json, pathlib, subprocess, sys, tempfile, unittest

SCRIPT = pathlib.Path(__file__).resolve().parent / 'installer-version.py'


def load_module():
    spec = importlib.util.spec_from_file_location('installer_version', SCRIPT)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class InstallerVersionTest(unittest.TestCase):
    def test_wix_mapping_examples_and_ordering(self):
        mod = load_module()
        self.assertEqual(mod.wix('2026.12.0'), '26.12.99')
        self.assertEqual(mod.wix('2026.12.1-rc.1'), '26.12.101')
        self.assertEqual(mod.wix('2026.12.1-rc.10'), '26.12.110')
        self.assertEqual(mod.wix('2026.12.1'), '26.12.199')
        self.assertEqual(mod.wix('2026.12.0-rc.98'), '26.12.98')
        order = [
            '2026.12.0-rc.98',
            '2026.12.0',
            '2026.12.1-rc.1',
            '2026.12.1-rc.2',
            '2026.12.1-rc.10',
            '2026.12.1',
        ]
        keys = [tuple(int(part) for part in mod.wix(v).split('.')) for v in order]
        self.assertEqual(keys, sorted(keys))
        self.assertEqual(len(set(keys)), len(keys))

    def test_overlay_and_expect_cli(self):
        with tempfile.TemporaryDirectory() as tmp:
            win_out = pathlib.Path(tmp) / 'win.json'
            mac_out = pathlib.Path(tmp) / 'mac.json'
            for args, want_file, want_json in [
                (['--overlay', 'windows', '--tag', 'v2026.12.1-rc.10', '--out', str(win_out)], win_out,
                 {'version': '2026.12.1-rc.10', 'bundle': {'windows': {'wix': {'version': '26.12.110'}}}}),
                (['--overlay', 'macos', '--tag', 'v2026.12.1', '--out', str(mac_out)], mac_out,
                 {'version': '2026.12.1'}),
            ]:
                done = subprocess.run([sys.executable, str(SCRIPT), *args], capture_output=True, text=True)
                self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
                self.assertEqual(json.loads(want_file.read_text(encoding='utf-8')), want_json)
            for platform, tag, expected in [
                ('msi', 'v2026.12.0', '26.12.99'),
                ('msi', 'v2026.12.1-rc.1', '26.12.101'),
                ('msi', 'v2026.12.1-rc.10', '26.12.110'),
                ('msi', 'v2026.12.1', '26.12.199'),
                ('macos', 'v2026.12.0-rc.98', '2026.12.0-rc.98'),
            ]:
                done = subprocess.run(
                    [sys.executable, str(SCRIPT), '--expect', platform, '--tag', tag],
                    capture_output=True,
                    text=True,
                )
                self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
                self.assertEqual(done.stdout.strip(), expected)

    def test_rejects_invalid_tags(self):
        mod = load_module()
        for bad in [
            '2026.12.0',
            'v2026.13.0',
            'v2026.0.0',
            'v2026.01.0',
            'v2026.12.0-rc.0',
            'v2026.12.0-rc.99',
            'v2026.12.655',
            'v1999.12.0',
            'v2256.1.0',
            'v2026.12.0-alpha.1',
            'v0.1.0',
        ]:
            with self.subTest(tag=bad):
                with self.assertRaises(SystemExit):
                    mod.parse_tag(bad)


if __name__ == '__main__':
    unittest.main()
