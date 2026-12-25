import importlib.util
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import zipfile

spec = importlib.util.spec_from_file_location('rehearsal', Path(__file__).with_name('native_archive_rehearsal.py'))
rehearsal = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rehearsal)


class NativeArchiveTests(unittest.TestCase):
    def test_kit_layout_roundtrips_tar_and_zip_and_detects_tampering(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for target, extension in [('aarch64-apple-darwin', 'tar.gz'), ('x86_64-pc-windows-msvc', 'zip')]:
                build = root / 'target' / target / 'release'
                build.mkdir(parents=True)
                suffix = '.exe' if 'windows' in target else ''
                for name in ('trus', 'trus-daemon'):
                    (build / (name + suffix)).write_bytes(name.encode())
                (root / 'bundle').mkdir(exist_ok=True)
                (root / 'bundle' / 'notice').write_text('notice')
                config = {'project': {'archive_prefix': 'trus'}, 'target': {'target': target, 'archive': extension},
                          'binaries': [{'name': 'trus'}, {'name': 'trus-daemon', 'bundled_paths': [
                              {'source': 'bundle', 'destination': 'share/trus'}]}]}
                output = root / target
                output.mkdir()
                with patch.object(rehearsal, 'ROOT', root), patch.object(rehearsal.subprocess, 'run'):
                    archive, name, expected = rehearsal.package(config, '1.2.3', output)
                extracted, members = rehearsal.unpack(archive, name, expected, root / (target + '-extracted'))
                self.assertEqual((extracted / 'bin' / ('trus' + suffix)).read_bytes(), b'trus')
                self.assertIn(f'{name}/share/trus/notice', members)
                wrong = dict(expected, **{'share/trus/notice': 'incorrect'})
                with self.assertRaisesRegex(ValueError, 'bytes differ'):
                    rehearsal.unpack(archive, name, wrong, root / (target + '-bad'))

    def test_unexpected_archive_member_fails_the_staged_comparison(self):
        with tempfile.TemporaryDirectory() as directory:
            archive = Path(directory) / 'extra.zip'
            with zipfile.ZipFile(archive, 'w') as output:
                output.writestr('root/unexpected', 'extra')
            with self.assertRaisesRegex(ValueError, 'bytes differ'):
                rehearsal.unpack(archive, 'root', {}, Path(directory) / 'out')

    def test_checksum_and_inventory_use_portable_lf_bytes(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory)
            archive = output / 'test.zip'
            archive.write_bytes(b'archive')
            with patch.object(rehearsal.sys, 'argv', ['rehearsal', '--target', 'target', '--version', '1.2.3', '--output', directory]), \
                 patch.object(rehearsal, 'package_config', return_value={}), \
                 patch.object(rehearsal, 'package', return_value=(archive, 'root', {})), \
                 patch.object(rehearsal, 'unpack', return_value=(output, ['root/bin/trus', 'root/bin/trus-daemon'])), \
                 patch.object(rehearsal, 'smoke'):
                rehearsal.main()
            self.assertEqual((output / 'test.zip.members.txt').read_bytes(), b'root/bin/trus\nroot/bin/trus-daemon\n')
            self.assertEqual((output / 'test.zip.sha256').read_bytes(), f'{rehearsal.digest(archive)}  test.zip\n'.encode())


if __name__ == '__main__':
    unittest.main()
