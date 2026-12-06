import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import release_artifacts


class ReleaseArtifactsTests(unittest.TestCase):
    def test_matrix_checksums_and_matching_notes(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / 'package.json').write_text(json.dumps({'version': '0.1.0-beta.1'}))
            (root / 'CHANGELOG.md').write_text('# Changelog\n\n## 0.1.0-beta.1\n\nTest release.\n\n## 0.0.1\n\nOlder.\n')
            artifacts = root / 'artifacts'
            artifacts.mkdir()
            for os_name, arch, extension in [('windows', 'x64', 'zip'), ('macos', 'arm64', 'dmg'), ('macos', 'x64', 'dmg')]:
                for variant in ['lite', 'full', 'speech']:
                    name = f'Lexique-speech-{os_name}-{arch}-v1.zip' if variant == 'speech' else f'Lexique-0.1.0-beta.1-{os_name}-{arch}-{variant}.{extension}'
                    (artifacts / name).write_bytes(b'fixture')
                    (artifacts / (name + '.sha256')).write_text(f'{hashlib.sha256(b"fixture").hexdigest()}  {name}\n')
            with patch.object(release_artifacts, 'ROOT', root):
                self.assertEqual(len(release_artifacts.validate(artifacts, 'v0.1.0-beta.1')), 3)
                self.assertEqual((artifacts / 'release-notes.md').read_text().strip(), 'Test release.')
                with self.assertRaises(ValueError):
                    release_artifacts.validate(artifacts, 'v0.1.0')
                (artifacts / 'Lexique-speech-windows-x64-v1.zip').write_bytes(b'corrupt')
                with self.assertRaises(ValueError):
                    release_artifacts.validate(artifacts, 'v0.1.0-beta.1')


if __name__ == '__main__':
    unittest.main()
