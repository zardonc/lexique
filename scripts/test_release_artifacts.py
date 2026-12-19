import hashlib
import json
import os
import re
from pathlib import Path
import tempfile
import unittest
from subprocess import CompletedProcess
from unittest.mock import patch
import release_artifacts


class ReleaseArtifactsTests(unittest.TestCase):
    def test_release_workflow_has_only_a_manual_trigger(self):
        workflow = (release_artifacts.ROOT / '.github/workflows/release.yml').read_text()
        triggers = workflow.split('on:\n', 1)[1].split('\npermissions:', 1)[0]
        self.assertEqual(re.findall(r'^  (\w+):', triggers, re.M), ['workflow_dispatch'])

    def test_release_lookup_preserves_api_errors(self):
        with patch('subprocess.run', return_value=CompletedProcess([], 1, '', 'gh: Not Found (HTTP 404)')):
            self.assertIsNone(release_artifacts.release_assets('v0.1.0-beta.1'))
        with patch('subprocess.run', return_value=CompletedProcess([], 1, '', 'HTTP 403')):
            with self.assertRaisesRegex(RuntimeError, '403'):
                release_artifacts.release_assets('v0.1.0-beta.1')

    def test_release_lookup_resolves_unpublished_draft_assets(self):
        assets = [{'name': 'Lexique-0.1.0-beta.4-windows-x64-lite.zip'}]

        def lookup(command, **kwargs):
            if command[:3] == ['gh', 'release', 'view']:
                return CompletedProcess(command, 0, json.dumps({'assets': assets}), '')
            return CompletedProcess(command, 1, '', 'gh: Not Found (HTTP 404)')

        with patch('subprocess.run', side_effect=lookup):
            self.assertEqual(release_artifacts.release_assets('v0.1.0-beta.4'), assets)

    def test_release_lookup_returns_none_for_missing_release(self):
        with patch('subprocess.run', return_value=CompletedProcess([], 1, '', 'release not found')):
            self.assertIsNone(release_artifacts.release_assets('v0.1.0-beta.4'))

    def test_reuse_fetches_existing_application_and_speech_assets(self):
        with tempfile.TemporaryDirectory() as temp:
            with patch.object(release_artifacts, 'release_assets', side_effect=[
                [{'name': 'Lexique-old-full.zip'}], [{'name': 'Lexique-speech-windows-x64-v1.zip'}, {'name': 'speech-assets-manifest.json'}]
            ]), patch('subprocess.check_call') as command:
                release_artifacts.reuse(Path(temp), 'v0.1.0-beta.1')
                self.assertEqual(command.call_count, 2)
                self.assertTrue(all('--clobber' in call.args[0] for call in command.call_args_list))

    def test_reuse_flattens_downloaded_macos_artifacts_for_validation(self):
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            nested = directory / 'macos-lite'
            nested.mkdir()
            name = 'Lexique-0.1.0-beta.2-macos-arm64-lite.dmg'
            (nested / name).write_bytes(b'dmg fixture')
            (nested / (name + '.sha256')).write_text('checksum fixture')
            existing = directory / 'Lexique-0.1.0-beta.2-windows-x64-lite.zip'
            existing.write_bytes(b'windows fixture')
            with patch.object(release_artifacts, 'release_assets', return_value=[]):
                release_artifacts.reuse(directory, 'v0.1.0-beta.2')
            self.assertEqual((directory / name).read_bytes(), b'dmg fixture')
            self.assertEqual((directory / (name + '.sha256')).read_text(), 'checksum fixture')
            self.assertEqual(existing.read_bytes(), b'windows fixture')

    def test_reuse_preserves_duplicate_artifacts(self):
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            nested = directory / 'macos-lite'
            nested.mkdir()
            name = 'Lexique-0.1.0-beta.2-macos-arm64-lite.dmg'
            (directory / name).write_bytes(b'existing')
            (nested / name).write_bytes(b'downloaded')
            with self.assertRaisesRegex(FileExistsError, 'Preserving existing release artifact'):
                release_artifacts.reuse(directory, 'v0.1.0-beta.2')
            self.assertEqual((directory / name).read_bytes(), b'existing')
            self.assertEqual((nested / name).read_bytes(), b'downloaded')

    def test_speech_publication_appends_platform_without_overwriting_archives(self):
        old = {'file': 'Lexique-speech-windows-x64-v1.zip', 'sha256': 'a' * 64}
        new = {'file': 'Lexique-speech-macos-arm64-v1.zip', 'sha256': 'b' * 64}
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            for item in [old, new]:
                (directory / item['file']).write_bytes(b'fixture')
            manifest = directory / 'speech-assets-manifest.json'
            manifest.write_text(json.dumps({'version': 1, 'assets': [old, new]}))
            with patch.object(release_artifacts, 'release_assets', return_value=[
                {'name': old['file']}, {'name': manifest.name}
            ]) as available, patch('subprocess.check_output', side_effect=lambda *args, **kwargs: json.dumps(remote)), patch('subprocess.check_call') as command:
                remote = {'version': 1, 'assets': [old]}
                release_artifacts.publish(directory, 'speech-assets-v1', directory / 'notes.md', False)
                uploads = [call.args[0] for call in command.call_args_list if call.args[0][2] == 'upload']
                self.assertEqual(len(uploads), 2)
                self.assertNotIn(str(directory / old['file']), uploads[0])
                self.assertIn(str(directory / new['file']), uploads[0])
                self.assertNotIn('--clobber', uploads[0])
                self.assertEqual(uploads[1][-2:], [str(manifest), '--clobber'])
                self.assertEqual(command.call_args.args[0][2], 'edit')
                remote['assets'].append(new)
                available.return_value.append({'name': new['file']})
                command.reset_mock()
                release_artifacts.publish(directory, 'speech-assets-v1', directory / 'notes.md', False)
                self.assertEqual(command.call_count, 1)
                self.assertEqual(command.call_args.args[0][2], 'edit')
                old['sha256'] = 'c' * 64
                command.reset_mock()
                with self.assertRaisesRegex(ValueError, 'immutable'):
                    release_artifacts.publish(directory, 'speech-assets-v1', directory / 'notes.md', False)
                command.assert_not_called()

    def test_new_application_release_remains_draft_and_prerelease(self):
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            (directory / 'Lexique-0.1.0-beta.1-windows-x64-lite.zip').write_bytes(b'fixture')
            with patch.object(release_artifacts, 'release_assets', return_value=None), patch.dict(os.environ, {'GITHUB_SHA': 'a' * 40}), patch('subprocess.check_call') as command:
                release_artifacts.publish(directory, 'v0.1.0-beta.1', directory / 'notes.md', True)
                arguments = command.call_args.args[0]
                self.assertIn('--draft', arguments)
                self.assertIn('--prerelease', arguments)
                self.assertNotIn('--latest', arguments)
                self.assertIn('a' * 40, arguments)

    def test_new_formal_application_release_omits_prerelease_and_draft(self):
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            (directory / 'Lexique-0.1.0-windows-x64-lite.zip').write_bytes(b'fixture')
            with patch.object(release_artifacts, 'release_assets', return_value=None), patch.dict(os.environ, {'GITHUB_SHA': 'b' * 40}), patch('subprocess.check_call') as command:
                release_artifacts.publish(directory, 'v0.1.0', directory / 'notes.md', False, prerelease=False)
                arguments = command.call_args.args[0]
                self.assertNotIn('--draft', arguments)
                self.assertNotIn('--prerelease', arguments)
                self.assertIn('--latest', arguments)
                self.assertIn('b' * 40, arguments)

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
