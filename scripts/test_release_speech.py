import json
import io
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from build_macos_speech import fetch, materialize_links
from prepare_release_speech import prepare


class ReleaseSpeechTests(unittest.TestCase):
    def test_missing_platform_in_published_manifest_allows_first_build(self):
        manifest = {'version': 1, 'assets': [{'file': 'Lexique-speech-windows-x64-v1.zip', 'sha256': 'a' * 64}]}
        with tempfile.TemporaryDirectory() as temp:
            with patch('urllib.request.urlopen', return_value=io.BytesIO(json.dumps(manifest).encode())):
                self.assertIsNone(prepare(Path(temp), 'macos', 'arm64'))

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
