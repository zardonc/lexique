"""Verify DMG packaging paths with Cargo metadata and a native command fixture."""

import json
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import package_macos


class MacPackageTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix='lexique-macos-')
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        shutil.copyfile(Path(__file__).resolve().parent.parent / 'rust-toolchain.toml', self.root / 'rust-toolchain.toml')
        self.enterContext(patch.dict(os.environ))
        os.environ.pop('CARGO_TARGET_DIR', None)
        os.environ.pop('CARGO_BUILD_TARGET', None)
        self.enterContext(patch.object(package_macos, 'ROOT', self.root))
        self.enterContext(patch.object(package_macos.platform, 'system', return_value='Darwin'))
        self.enterContext(patch.object(Path, 'symlink_to', return_value=None))
        self.write('Cargo.toml', b'[package]\nname="macos-fixture"\nversion="0.1.0"\nedition="2021"\n')
        self.write('src/main.rs', b'fn main() {}')
        self.write('apps/desktop/src-tauri/tauri.conf.json', json.dumps({'version': '0.1.0', 'bundle': {'resources': {}}}).encode())
        self.calls = []
        self.application = None
        self.omit_executable = False
        self.include_retired_freedict = False
        self.include_source_evidence = False
        self.failed_command = None
        self.run = subprocess.run
        self.enterContext(patch.object(package_macos.subprocess, 'run', side_effect=self.native_command))

    def write(self, name, data):
        destination = self.root / name
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_bytes(data)

    def native_command(self, command, **kwargs):
        if command[0] == 'cargo':
            return self.run(command, **kwargs)
        self.calls.append(command)
        if command[0] == self.failed_command:
            raise subprocess.CalledProcessError(1, command)
        if command[:2] == ['pnpm', 'desktop:build']:
            content = self.application / 'Contents'
            content.mkdir(parents=True)
            (content / 'Info.plist').write_bytes(plistlib.dumps({'CFBundleExecutable': 'lexique-desktop'}))
            for name in ['dictionary', 'conjugation', 'frequency', 'ocr-notices', 'mdx-notices', 'backup-notices']:
                (content / 'Resources' / name).mkdir(parents=True)
            (content / 'Resources/LICENSE').write_text('MIT')
            core = content / 'Resources/dictionary/core-pilot-79/core.sqlite3'
            core.parent.mkdir()
            core.write_bytes(b'reviewed core')
            for name in package_macos.RUNTIME_INPUTS:
                core.with_name(name).write_text('runtime material')
            if self.include_source_evidence:
                core.with_name('field-review.json').write_text('build evidence')
            if self.include_retired_freedict:
                retired = content / 'Resources/conjugation/freedict-fra-eng-0.4.1'
                retired.mkdir(parents=True)
                (retired / 'README.md').write_text('retired source')
            override = Path(command[command.index('--config') + 1])
            resources = json.loads(override.read_text())['bundle']['resources']
            for source, destination in resources.items():
                if destination == 'speech/':
                    shutil.copytree(source, content / 'Resources/speech')
            if not self.omit_executable:
                (content / 'MacOS').mkdir()
                (content / 'MacOS/lexique-desktop').write_bytes(b'native command fixture')
        elif command[0] == 'hdiutil':
            Path(command[-1]).write_bytes(b'DMG command fixture')
        return subprocess.CompletedProcess(command, 0)

    def test_external_directory_and_custom_profile_supply_the_selected_app(self):
        with tempfile.TemporaryDirectory(prefix='lexique-mac-final outputs-') as temporary:
            external = Path(temporary)
            self.application = external / 'aarch64-apple-darwin/desktop-ci/bundle/macos/Lexique.app'
            with patch.dict(os.environ, {'CARGO_TARGET_DIR': str(external)}):
                package_macos.package(self.root / 'delivery', 'arm64', 'lite', None, profile='desktop-ci')
            copied = self.root / 'delivery/image/Lexique.app/Contents'
            self.assertEqual((copied / 'MacOS/lexique-desktop').read_bytes(), b'native command fixture')
            self.assertEqual((copied / 'Resources/dictionary/core-pilot-79/core.sqlite3').read_bytes(), b'reviewed core')
            self.assertTrue(any(command[:3] == ['lipo', '-verify_arch', 'arm64'] for command in self.calls))
            self.assertFalse((self.root / 'target').exists())

    def test_source_evidence_prevents_dmg_creation(self):
        self.application = self.root / 'target/x86_64-apple-darwin/release/bundle/macos/Lexique.app'
        self.include_source_evidence = True
        with self.assertRaisesRegex(ValueError, 'source or review evidence'):
            package_macos.package(self.root / 'evidence', 'x64', 'lite', None)
        self.assertFalse(any(command[0] == 'hdiutil' for command in self.calls))

    def test_missing_app_executable_prevents_dmg_creation(self):
        self.application = self.root / 'target/x86_64-apple-darwin/release/bundle/macos/Lexique.app'
        self.omit_executable = True
        with self.assertRaises(FileNotFoundError):
            package_macos.package(self.root / 'missing', 'x64', 'lite', None)
        self.assertFalse(any(command[0] == 'hdiutil' for command in self.calls))

    def test_retired_freedict_resource_prevents_dmg_creation(self):
        self.application = self.root / 'target/x86_64-apple-darwin/release/bundle/macos/Lexique.app'
        self.include_retired_freedict = True
        with self.assertRaisesRegex(ValueError, 'retired FreeDict'):
            package_macos.package(self.root / 'retired', 'x64', 'lite', None)
        self.assertFalse(any(command[0] == 'hdiutil' for command in self.calls))

    def test_default_x64_full_package_preserves_verified_speech(self):
        self.application = self.root / 'target/x86_64-apple-darwin/release/bundle/macos/Lexique.app'
        speech = self.root / 'speech'
        speech.mkdir()
        (speech / 'model.onnx').write_bytes(b'verified speech fixture')
        inventory = {'model.onnx': package_macos.digest(speech / 'model.onnx')}
        (speech / 'inventory.json').write_text(json.dumps(inventory))
        package_macos.package(self.root / 'full', 'x64', 'full', speech)
        copied = self.root / 'full/image/Lexique.app/Contents/Resources/speech/model.onnx'
        self.assertEqual(copied.read_bytes(), b'verified speech fixture')
        self.assertTrue(any(command[:3] == ['lipo', '-verify_arch', 'x86_64'] for command in self.calls))

    def test_wrong_native_architecture_prevents_dmg_creation(self):
        self.application = self.root / 'target/aarch64-apple-darwin/release/bundle/macos/Lexique.app'
        self.failed_command = 'lipo'
        with self.assertRaises(subprocess.CalledProcessError):
            package_macos.package(self.root / 'wrong-architecture', 'arm64', 'lite', None)
        self.assertFalse(any(command[0] == 'hdiutil' for command in self.calls))

    def test_unsupported_profiles_fail_before_native_build_or_delivery(self):
        for profile in ('test', 'bench'):
            with self.subTest(profile=profile):
                with self.assertRaisesRegex(ValueError, 'Tauri.*profile'):
                    package_macos.package(self.root / profile, 'x64', 'lite', None, profile=profile)
                self.assertFalse((self.root / profile).exists())
                self.assertEqual(self.calls, [])


if __name__ == '__main__':
    unittest.main()
