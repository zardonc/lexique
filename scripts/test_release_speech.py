import json
from pathlib import Path
import tempfile
import unittest
from build_macos_speech import fetch, materialize_links


class ReleaseSpeechTests(unittest.TestCase):
    def test_rejects_corrupt_cached_download_before_use(self):
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            (directory / 'resource').write_bytes(b'corrupt')
            with self.assertRaisesRegex(ValueError, 'checksum'):
                fetch({'name': 'resource', 'sha256': 'a' * 64, 'url': 'https://example.invalid'}, directory)

    def test_fixed_source_lock_covers_both_native_architectures(self):
        lock = json.loads(Path(__file__).with_name('macos-speech-lock.json').read_text())
        self.assertEqual(set(lock['python']), {'arm64', 'x64'})
        assets = [*lock['python'].values(), lock['model'], *lock['sources']]
        for arch in ['arm64', 'x64']:
            self.assertEqual(len(lock['wheels'][arch]), 3)
            assets.extend(lock['wheels'][arch])
        for asset in assets:
            self.assertRegex(asset['sha256'], r'^[0-9a-f]{64}$')
            self.assertTrue(asset['url'].startswith('https://'))


if __name__ == '__main__':
    unittest.main()
