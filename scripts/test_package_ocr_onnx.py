import hashlib
import json
from pathlib import Path
import stat
import tempfile
import unittest
import zipfile

from package_ocr_onnx import (
    REQUIRED_FRENCH_CHARS,
    generate_manifest,
    load_lockfile,
    package_model_pack,
    package_runtime,
    validate_archive,
    validate_manifest,
)

REPO_ROOT = Path(__file__).resolve().parent.parent
LOCKFILE_PATH = REPO_ROOT / 'resources' / 'ocr-onnx' / 'ocr-onnx-lock.json'
LICENSE_DIR = REPO_ROOT / 'resources' / 'ocr-onnx' / 'licenses'


class OcrOnnxPackagingTests(unittest.TestCase):
    def test_lockfile_pins_all_runtimes_packs_and_licenses(self):
        lock = load_lockfile(LOCKFILE_PATH)
        self.assertEqual(lock['schema_version'], 1)
        self.assertEqual(
            set(lock['runtimes'].keys()),
            {'windows-x64', 'macos-arm64', 'macos-x64'},
        )
        self.assertEqual(
            set(lock['packs'].keys()),
            {
                'rapidocr-latin-mobile',
                'rapidocr-ch-mobile',
                'paddleocr-latin-server',
                'paddleocr-ch-server',
            },
        )
        for platform, runtime in lock['runtimes'].items():
            self.assertEqual(runtime['platform'], platform)
            self.assertEqual(len(runtime['sha256']), 64)
            self.assertGreater(runtime['size'], 0)
            self.assertTrue(all(u.startswith('https://') for u in runtime['urls']))
            for rel in runtime['license']['files']:
                self.assertTrue((REPO_ROOT / 'resources' / 'ocr-onnx' / rel).is_file(), rel)

        for pack_id, pack in lock['packs'].items():
            self.assertEqual(pack['id'], pack_id)
            self.assertIn(pack['tier'], {'mobile', 'server'})
            self.assertIn(pack['language'], {'latin', 'ch'})
            self.assertTrue({'det.onnx', 'rec.onnx', 'keys.txt'}.issubset(pack['files'].keys()))
            for entry in pack['files'].values():
                self.assertEqual(len(entry['sha256']), 64)
                self.assertTrue(entry['url'].startswith('https://'))
            for rel in pack['license']['files']:
                self.assertTrue((REPO_ROOT / 'resources' / 'ocr-onnx' / rel).is_file(), rel)

    def test_runtime_packaging_is_deterministic_and_bundles_licenses(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            source = root / 'rt-src'
            source.mkdir()
            (source / 'onnxruntime.dll').write_bytes(b'fake-ort-dll')

            first = package_runtime(source, root / 'out-a', 'windows-x64', '1.23.2', LICENSE_DIR)
            second = package_runtime(source, root / 'out-b', 'windows-x64', '1.23.2', LICENSE_DIR)

            self.assertEqual(first['sha256'], second['sha256'])
            self.assertEqual(first['size'], second['size'])
            archive = root / 'out-a' / first['file']
            sidecar = archive.with_suffix('.zip.sha256')
            self.assertTrue(sidecar.is_file())
            self.assertIn(first['sha256'], sidecar.read_text(encoding='utf-8'))

            validate_archive(
                archive,
                expected_kind='runtime',
                expected_sha256=first['sha256'],
                platform='windows-x64',
            )

            with self.assertRaises(FileExistsError):
                package_runtime(source, root / 'out-a', 'windows-x64', '1.23.2', LICENSE_DIR)

            empty = root / 'empty-src'
            empty.mkdir()
            with self.assertRaises(ValueError):
                package_runtime(empty, root / 'out-c', 'windows-x64', '1.23.2', LICENSE_DIR)

    def test_model_pack_packaging_checks_french_accents_and_optional_cls(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            latin_src = root / 'latin-src'
            latin_src.mkdir()
            (latin_src / 'det.onnx').write_bytes(b'det-bytes')
            (latin_src / 'rec.onnx').write_bytes(b'rec-bytes')
            (latin_src / 'keys.txt').write_text(
                '\n'.join(list('abc') + list(REQUIRED_FRENCH_CHARS)) + '\n',
                encoding='utf-8',
            )

            first = package_model_pack(
                latin_src, root / 'out-a', 'rapidocr-latin-mobile', 'mobile', 'latin', '1.0.0', LICENSE_DIR
            )
            second = package_model_pack(
                latin_src, root / 'out-b', 'rapidocr-latin-mobile', 'mobile', 'latin', '1.0.0', LICENSE_DIR
            )
            self.assertEqual(first['sha256'], second['sha256'])

            validate_archive(
                root / 'out-a' / first['file'],
                expected_kind='model',
                expected_sha256=first['sha256'],
                language='latin',
            )

            # Optional cls.onnx is included when present
            (latin_src / 'cls.onnx').write_bytes(b'cls-bytes')
            with_cls = package_model_pack(
                latin_src, root / 'out-cls', 'rapidocr-latin-mobile', 'mobile', 'latin', '1.0.0', LICENSE_DIR
            )
            with zipfile.ZipFile(root / 'out-cls' / with_cls['file']) as zf:
                self.assertIn('cls.onnx', zf.namelist())

            # Latin pack missing French accents must fail
            bad_latin = root / 'bad-latin'
            bad_latin.mkdir()
            (bad_latin / 'det.onnx').write_bytes(b'det')
            (bad_latin / 'rec.onnx').write_bytes(b'rec')
            (bad_latin / 'keys.txt').write_text('a\nb\nc\n', encoding='utf-8')
            with self.assertRaises(ValueError):
                package_model_pack(
                    bad_latin, root / 'out-bad', 'rapidocr-latin-mobile', 'mobile', 'latin', '1.0.0', LICENSE_DIR
                )

    def test_validate_archive_rejects_traversal_symlinks_and_tampering(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)

            traversal = root / 'traversal.zip'
            with zipfile.ZipFile(traversal, 'w') as zf:
                zf.writestr('../evil.txt', b'nope')
            with self.assertRaises(ValueError):
                validate_archive(traversal, expected_kind='runtime', platform='windows-x64')

            symlink_zip = root / 'symlink.zip'
            with zipfile.ZipFile(symlink_zip, 'w') as zf:
                info = zipfile.ZipInfo('onnxruntime.dll')
                info.create_system = 3
                info.external_attr = (stat.S_IFLNK | 0o777) << 16
                zf.writestr(info, '/etc/passwd')
                zf.writestr('licenses/onnxruntime-LICENSE.txt', b'MIT')
                zf.writestr('licenses/ATTRIBUTION.md', b'notice')
            with self.assertRaises(ValueError):
                validate_archive(symlink_zip, expected_kind='runtime', platform='windows-x64')

            missing_license = root / 'no-license.zip'
            with zipfile.ZipFile(missing_license, 'w') as zf:
                zf.writestr('onnxruntime.dll', b'dll')
            with self.assertRaises(ValueError):
                validate_archive(missing_license, expected_kind='runtime', platform='windows-x64')

    def test_manifest_generation_and_schema_validation(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            rt_src = root / 'rt'
            rt_src.mkdir()
            (rt_src / 'onnxruntime.dll').write_bytes(b'dll')
            rt_entry = package_runtime(rt_src, root / 'dist', 'windows-x64', '1.23.2', LICENSE_DIR)

            model_src = root / 'model'
            model_src.mkdir()
            (model_src / 'det.onnx').write_bytes(b'det')
            (model_src / 'rec.onnx').write_bytes(b'rec')
            (model_src / 'keys.txt').write_text(
                '\n'.join(list(REQUIRED_FRENCH_CHARS)) + '\n', encoding='utf-8'
            )
            model_entry = package_model_pack(
                model_src, root / 'dist', 'rapidocr-latin-mobile', 'mobile', 'latin', '1.0.0', LICENSE_DIR
            )

            manifest_path = root / 'dist' / 'manifest.json'
            manifest = generate_manifest(
                runtimes=[rt_entry],
                packs=[model_entry],
                version='1.0.0',
                min_app_version='0.1.0-beta.4',
                base_urls=[
                    'https://github.com/zardonc/lexique/releases/download/ocr-onnx-v1.0.0',
                    'https://mirror.example.com/lexique/ocr-onnx-v1.0.0',
                ],
                output_path=manifest_path,
            )

            self.assertTrue(manifest_path.is_file())
            loaded = json.loads(manifest_path.read_text(encoding='utf-8'))
            self.assertEqual(loaded, manifest)
            validate_manifest(loaded)

            # Mutating to HTTP URL or missing mirror must fail validation
            bad = json.loads(json.dumps(loaded))
            bad['packs'][0]['urls'] = ['http://insecure.example.com/a.zip']
            with self.assertRaises(ValueError):
                validate_manifest(bad)

            bad_sha = json.loads(json.dumps(loaded))
            bad_sha['runtimes'][0]['sha256'] = 'not-a-sha'
            with self.assertRaises(ValueError):
                validate_manifest(bad_sha)


if __name__ == '__main__':
    unittest.main()
