import hashlib
import json
from pathlib import Path
import tempfile
import unittest
import zipfile
from package_speech_pack import package


class SpeechPackTests(unittest.TestCase):
    def test_deterministic_checksum_and_preserves_delivery(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            source = root / 'speech'
            source.mkdir()
            (source / 'sample').write_bytes(b'fixture')
            (source / 'inventory.json').write_text(json.dumps({'sample': hashlib.sha256(b'fixture').hexdigest()}))
            first = package(source, root / 'a', 'macos', 'x64')
            second = package(source, root / 'b', 'macos', 'x64')
            self.assertEqual(first['sha256'], second['sha256'])
            with zipfile.ZipFile(root / 'a' / first['file']) as archive:
                self.assertEqual(archive.read('speech/sample'), b'fixture')
            with self.assertRaises(FileExistsError):
                package(source, root / 'a', 'macos', 'x64')
            (source / 'sample').write_bytes(b'tampered')
            with self.assertRaises(ValueError):
                package(source, root / 'c', 'macos', 'x64')


if __name__ == '__main__':
    unittest.main()
