import hashlib
import io
import json
from pathlib import Path
import re
import stat
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import patch
import zipfile

from package_ocr_onnx import (
    DEFAULT_RELEASE_BASE_URL,
    REQUIRED_FRENCH_CHARS,
    build_from_lock,
    download_verified_file,
    extract_member,
    generate_manifest,
    load_lockfile,
    package_model_pack,
    package_runtime,
    probe_mirror_detail,
    replace_manifest_asset,
    resolve_base_urls,
    validate_archive,
    validate_manifest,
    verify_release_compatibility,
    verify_sidecar_content,
)


class FakeHttpResponse:
    def __init__(self, data=b'', url='', status=200):
        self._stream = io.BytesIO(data)
        self._url = url
        self.status = status

    def geturl(self):
        return self._url

    def read(self, size=-1):
        return self._stream.read(size)

    def __enter__(self):
        return self

    def __exit__(self, *args):
        return False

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
                self.assertIsInstance(entry['size'], int)
                self.assertGreater(entry['size'], 0)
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

            non_exec_mac = root / 'mac-no-exec.zip'
            with zipfile.ZipFile(non_exec_mac, 'w') as zf:
                info = zipfile.ZipInfo('libonnxruntime.dylib')
                info.create_system = 3
                info.external_attr = (stat.S_IFREG | 0o644) << 16
                zf.writestr(info, b'dylib')
                zf.writestr('licenses/onnxruntime-LICENSE.txt', b'MIT')
                zf.writestr('licenses/ATTRIBUTION.md', b'notice')
            with self.assertRaises(ValueError):
                validate_archive(non_exec_mac, expected_kind='runtime', platform='macos-arm64')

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

            # Mutating to HTTP URL or empty URL list must fail validation
            bad = json.loads(json.dumps(loaded))
            bad['packs'][0]['urls'] = ['http://insecure.example.com/a.zip']
            with self.assertRaises(ValueError):
                validate_manifest(bad)

            bad_empty = json.loads(json.dumps(loaded))
            bad_empty['packs'][0]['urls'] = []
            with self.assertRaises(ValueError):
                validate_manifest(bad_empty)

            bad_sha = json.loads(json.dumps(loaded))
            bad_sha['runtimes'][0]['sha256'] = 'not-a-sha'
            with self.assertRaises(ValueError):
                validate_manifest(bad_sha)

            # Single-source manifest (GitHub Release only) must succeed
            single = generate_manifest(
                runtimes=[rt_entry],
                packs=[model_entry],
                version='1.0.0',
                min_app_version='0.1.0-beta.4',
                base_urls=[DEFAULT_RELEASE_BASE_URL],
            )
            self.assertEqual(single['runtimes'][0]['urls'], [f'{DEFAULT_RELEASE_BASE_URL}/{rt_entry["file"]}'])
            self.assertEqual(single['packs'][0]['urls'], [f'{DEFAULT_RELEASE_BASE_URL}/{model_entry["file"]}'])
            validate_manifest(single)

    def test_resolve_base_urls_handles_hf_mirror_and_single_source_fallback(self):
        primary = 'https://github.com/zardonc/lexique/releases/download/ocr-onnx-v1'
        hf = 'https://huggingface.co/zardonc/lexique-ocr/resolve/main/ocr-onnx-v1/'
        files = ['a.zip', 'b.zip']

        self.assertEqual(resolve_base_urls(primary, None, files), [primary])
        self.assertEqual(resolve_base_urls(primary, '   ', files), [primary])
        self.assertEqual(resolve_base_urls(primary, primary + '/', files), [primary])

        # Reachable mirror adds HuggingFace as second source
        probed = []
        result = resolve_base_urls(
            primary,
            hf,
            files,
            probe=lambda url: (probed.append(url), (True, None))[1],
        )
        self.assertEqual(result, [primary, hf.rstrip('/')])
        self.assertEqual(
            probed,
            [
                'https://huggingface.co/zardonc/lexique-ocr/resolve/main/ocr-onnx-v1/a.zip',
                'https://huggingface.co/zardonc/lexique-ocr/resolve/main/ocr-onnx-v1/b.zip',
            ],
        )

        # Missing file on mirror falls back cleanly to single primary source with diagnostic reason
        stderr = io.StringIO()
        with patch('sys.stderr', stderr):
            fallback = resolve_base_urls(
                primary,
                hf,
                files,
                probe=lambda url: (True, None) if url.endswith('/a.zip') else (False, 'HTTP 404 Not Found'),
            )
        self.assertEqual(fallback, [primary])
        self.assertIn('falling back to single source', stderr.getvalue())
        self.assertIn('HTTP 404 Not Found', stderr.getvalue())

        # Insecure HTTP mirror must still raise loudly
        with self.assertRaises(ValueError):
            resolve_base_urls(primary, 'http://huggingface.co/example', files)

    def test_probe_mirror_url_retries_get_range_on_405_and_rejects_http_redirect(self):
        from urllib.error import HTTPError

        calls = []

        def fake_urlopen(req, timeout=10.0):
            calls.append((req.get_method(), req.get_header('Range')))
            if req.get_method() == 'HEAD':
                raise HTTPError(req.full_url, 405, 'Method Not Allowed', {}, None)
            return FakeHttpResponse(b'', req.full_url, status=206)

        with patch('package_ocr_onnx.urlopen', side_effect=fake_urlopen):
            self.assertEqual(probe_mirror_detail('https://huggingface.co/org/repo/resolve/main/a.zip'), (True, None))
        self.assertEqual(calls, [('HEAD', None), ('GET', 'bytes=0-0')])

        with patch('package_ocr_onnx.urlopen', return_value=FakeHttpResponse(b'', 'http://insecure.example/a.zip', status=200)):
            ok, reason = probe_mirror_detail('https://huggingface.co/org/repo/resolve/main/a.zip')
            self.assertFalse(ok)
            self.assertIn('non-HTTPS redirect', reason)

        with patch(
            'package_ocr_onnx.urlopen',
            side_effect=HTTPError('https://huggingface.co/org/repo/resolve/main/a.zip', 404, 'Not Found', {}, None),
        ):
            ok, reason = probe_mirror_detail('https://huggingface.co/org/repo/resolve/main/a.zip')
            self.assertFalse(ok)
            self.assertIn('404', reason)

    def test_extract_member_supports_zip_tgz_and_rejects_symlinks_or_traversal(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            zip_path = root / 'rt.zip'
            with zipfile.ZipFile(zip_path, 'w') as zf:
                zf.writestr('pkg/lib/onnxruntime.dll', b'win-dll')
            out_win = root / 'out' / 'onnxruntime.dll'
            extract_member(zip_path, 'pkg/lib/onnxruntime.dll', out_win)
            self.assertEqual(out_win.read_bytes(), b'win-dll')

            tgz_path = root / 'rt.tgz'
            with tarfile.open(tgz_path, 'w:gz') as tf:
                payload = b'mac-dylib'
                info = tarfile.TarInfo('pkg/lib/libonnxruntime.1.23.2.dylib')
                info.size = len(payload)
                tf.addfile(info, io.BytesIO(payload))
                sym = tarfile.TarInfo('pkg/lib/link.dylib')
                sym.type = tarfile.SYMTYPE
                sym.linkname = '/etc/passwd'
                tf.addfile(sym)
            out_mac = root / 'out' / 'libonnxruntime.dylib'
            extract_member(tgz_path, 'pkg/lib/libonnxruntime.1.23.2.dylib', out_mac)
            self.assertEqual(out_mac.read_bytes(), b'mac-dylib')

            # Packaging extracted macOS dylib must preserve 0o755 executable bit even via temp file
            mac_entry = package_runtime(out_mac.parent, root / 'mac-dist', 'macos-arm64', '1.23.2', LICENSE_DIR)
            with zipfile.ZipFile(root / 'mac-dist' / mac_entry['file']) as zf:
                mode = (zf.getinfo('libonnxruntime.dylib').external_attr >> 16) & 0o777
                self.assertEqual(mode, 0o755)
            validate_archive(
                root / 'mac-dist' / mac_entry['file'],
                expected_kind='runtime',
                expected_sha256=mac_entry['sha256'],
                platform='macos-arm64',
            )

            with self.assertRaises(ValueError):
                extract_member(tgz_path, 'pkg/lib/link.dylib', root / 'out' / 'bad.dylib')
            with self.assertRaises(ValueError):
                extract_member(zip_path, '../evil', root / 'out' / 'evil')

    def test_download_verified_file_falls_back_and_rejects_sha_mismatch(self):
        payload = b'verified-model-bytes'
        expected_sha = hashlib.sha256(payload).hexdigest()
        bad_payload = b'corrupted-bytes'

        def fake_urlopen(req, timeout=120.0):
            if 'bad-primary' in req.full_url:
                return FakeHttpResponse(bad_payload, req.full_url)
            return FakeHttpResponse(payload, req.full_url)

        with tempfile.TemporaryDirectory() as temp:
            dest = Path(temp) / 'det.onnx'
            with patch('package_ocr_onnx.urlopen', side_effect=fake_urlopen):
                download_verified_file(
                    ['https://bad-primary.example/det.onnx', 'https://good-mirror.example/det.onnx'],
                    dest,
                    expected_sha,
                    expected_size=len(payload),
                )
            self.assertEqual(dest.read_bytes(), payload)

            # Reuse verified cached file without hitting network
            with patch('package_ocr_onnx.urlopen', side_effect=AssertionError('should use cache')):
                download_verified_file(['https://unused.example/det.onnx'], dest, expected_sha, expected_size=len(payload))

            # All mirrors failing raises RuntimeError and leaves no partial file
            missing_dest = Path(temp) / 'missing.onnx'
            with patch('package_ocr_onnx.urlopen', return_value=FakeHttpResponse(bad_payload, 'https://bad.example/m.onnx')):
                with self.assertRaises(RuntimeError):
                    download_verified_file(['https://bad.example/m.onnx'], missing_dest, expected_sha, expected_size=len(payload))
            self.assertFalse(missing_dest.exists())

    def test_build_from_lock_and_generate_manifest_cli_with_hf_fallback(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            rt_buf = io.BytesIO()
            with zipfile.ZipFile(rt_buf, 'w') as zf:
                zf.writestr('ort/lib/onnxruntime.dll', b'ort-dll-bytes')
            rt_bytes = rt_buf.getvalue()
            det_bytes = b'det-bytes'
            rec_bytes = b'rec-bytes'
            keys_bytes = ('\n'.join(list('abc') + list(REQUIRED_FRENCH_CHARS)) + '\n').encode('utf-8')
            url_map = {
                'https://upstream.example/rt.zip': rt_bytes,
                'https://upstream.example/det.onnx': det_bytes,
                'https://upstream.example/rec.onnx': rec_bytes,
                'https://upstream.example/keys.txt': keys_bytes,
            }

            lock = {
                'schema_version': 1,
                'min_app_version': '0.1.0-beta.4',
                'runtimes': {
                    'windows-x64': {
                        'id': 'onnxruntime-windows-x64',
                        'platform': 'windows-x64',
                        'version': '1.23.2',
                        'archive_name': 'rt.zip',
                        'library_name': 'onnxruntime.dll',
                        'library_member': 'ort/lib/onnxruntime.dll',
                        'size': len(rt_bytes),
                        'sha256': hashlib.sha256(rt_bytes).hexdigest(),
                        'urls': ['https://upstream.example/rt.zip'],
                    },
                    'macos-arm64': {
                        'id': 'onnxruntime-macos-arm64',
                        'platform': 'macos-arm64',
                        'version': '1.23.2',
                        'archive_name': 'unused.tgz',
                        'library_name': 'libonnxruntime.dylib',
                        'library_member': 'unused',
                        'size': 1,
                        'sha256': '0' * 64,
                        'urls': ['https://upstream.example/unused.tgz'],
                    },
                    'macos-x64': {
                        'id': 'onnxruntime-macos-x64',
                        'platform': 'macos-x64',
                        'version': '1.23.2',
                        'archive_name': 'unused.tgz',
                        'library_name': 'libonnxruntime.dylib',
                        'library_member': 'unused',
                        'size': 1,
                        'sha256': '0' * 64,
                        'urls': ['https://upstream.example/unused.tgz'],
                    },
                },
                'packs': {
                    'rapidocr-latin-mobile': {
                        'id': 'rapidocr-latin-mobile',
                        'tier': 'mobile',
                        'language': 'latin',
                        'version': '1.0.0',
                        'files': {
                            'det.onnx': {'upstream_name': 'det.onnx', 'url': 'https://upstream.example/det.onnx', 'size': len(det_bytes), 'sha256': hashlib.sha256(det_bytes).hexdigest()},
                            'rec.onnx': {'upstream_name': 'rec.onnx', 'url': 'https://upstream.example/rec.onnx', 'size': len(rec_bytes), 'sha256': hashlib.sha256(rec_bytes).hexdigest()},
                            'keys.txt': {'upstream_name': 'keys.txt', 'url': 'https://upstream.example/keys.txt', 'size': len(keys_bytes), 'sha256': hashlib.sha256(keys_bytes).hexdigest()},
                        },
                    }
                },
            }
            lock_path = root / 'lock.json'
            lock_path.write_text(json.dumps(lock), encoding='utf-8')

            def fake_urlopen(req, timeout=120.0):
                return FakeHttpResponse(url_map[req.full_url], req.full_url)

            dist_dir = root / 'dist'
            with patch('package_ocr_onnx.urlopen', side_effect=fake_urlopen), patch(
                'package_ocr_onnx.probe_mirror_detail', return_value=(False, 'HTTP 404 Not Found')
            ), patch('sys.stderr', io.StringIO()):
                manifest = build_from_lock(
                    lockfile_path=lock_path,
                    output_dir=dist_dir,
                    license_dir=LICENSE_DIR,
                    primary_base_url=DEFAULT_RELEASE_BASE_URL,
                    mirror_url='https://huggingface.co/zardonc/lexique-ocr/resolve/main/ocr-onnx-v1',
                    probe_mirror=True,
                    platforms=('windows-x64',),
                    pack_ids=('rapidocr-latin-mobile',),
                )
            self.assertTrue((dist_dir / 'manifest.json').is_file())
            self.assertEqual(len(manifest['runtimes'][0]['urls']), 1)
            self.assertEqual(len(manifest['packs'][0]['urls']), 1)
            validate_manifest(manifest)

            # Verify generate-manifest CLI emits single-source manifest when --mirror-url is blank
            rt_meta = root / 'rt-meta.json'
            pack_meta = root / 'pack-meta.json'
            rt_meta.write_text(json.dumps(manifest['runtimes'][0]), encoding='utf-8')
            pack_meta.write_text(json.dumps(manifest['packs'][0]), encoding='utf-8')
            cli_out = root / 'cli-manifest.json'
            subprocess.check_call([
                sys.executable, '-B', '-X', 'utf8',
                str(REPO_ROOT / 'scripts' / 'package_ocr_onnx.py'),
                'generate-manifest',
                '--metadata', str(rt_meta), str(pack_meta),
                '--version', '1.0.0',
                '--min-app-version', '0.1.0-beta.4',
                '--base-url', DEFAULT_RELEASE_BASE_URL,
                '--mirror-url', '',
                '--output', str(cli_out),
            ])
            cli_manifest = json.loads(cli_out.read_text(encoding='utf-8'))
            validate_manifest(cli_manifest)
            self.assertEqual(len(cli_manifest['runtimes'][0]['urls']), 1)

    def test_verify_release_compatibility_rejects_mismatched_existing_assets(self):
        manifest = {
            'runtimes': [{
                'file': 'Lexique-ocr-runtime-windows-x64-v1.23.2.zip',
                'size': 100,
                'sha256': 'a' * 64,
            }],
            'packs': [{
                'file': 'Lexique-ocr-rapidocr-latin-mobile-v1.0.0.zip',
                'size': 200,
                'sha256': 'b' * 64,
            }],
        }
        matching = [
            {'name': 'Lexique-ocr-runtime-windows-x64-v1.23.2.zip', 'size': 100, 'digest': 'sha256:' + 'a' * 64},
        ]
        self.assertEqual(verify_release_compatibility(manifest, matching), [])

        with self.assertRaisesRegex(ValueError, 'size mismatch'):
            verify_release_compatibility(manifest, [
                {'name': 'Lexique-ocr-runtime-windows-x64-v1.23.2.zip', 'size': 99, 'digest': 'sha256:' + 'a' * 64},
            ])

        with self.assertRaisesRegex(ValueError, 'SHA-256 mismatch'):
            verify_release_compatibility(manifest, [
                {'name': 'Lexique-ocr-runtime-windows-x64-v1.23.2.zip', 'size': 100, 'digest': 'sha256:' + 'c' * 64},
            ])

        unverified = verify_release_compatibility(manifest, [
            {'name': 'Lexique-ocr-runtime-windows-x64-v1.23.2.zip', 'size': 100},
        ])
        self.assertEqual(unverified, ['Lexique-ocr-runtime-windows-x64-v1.23.2.zip'])

    def test_verify_sidecar_content_detects_mismatched_checksum_or_filename(self):
        with tempfile.TemporaryDirectory() as temp:
            sidecar = Path(temp) / 'Lexique-ocr-runtime-windows-x64-v1.23.2.zip.sha256'
            sha = 'a' * 64
            name = 'Lexique-ocr-runtime-windows-x64-v1.23.2.zip'
            sidecar.write_text(f'{sha}  {name}\n', encoding='utf-8')
            verify_sidecar_content(sidecar, name, sha)

            sidecar.write_text(f'{"b" * 64}  {name}\n', encoding='utf-8')
            with self.assertRaisesRegex(ValueError, 'sidecar mismatch'):
                verify_sidecar_content(sidecar, name, sha)

            sidecar.write_text(f'{sha}  wrong.zip\n', encoding='utf-8')
            with self.assertRaisesRegex(ValueError, 'sidecar mismatch'):
                verify_sidecar_content(sidecar, name, sha)

    def test_replace_manifest_asset_stages_verifies_and_rolls_back(self):
        repo = 'zardonc/lexique'
        tag = 'ocr-onnx-v1'
        old_bytes = b'{"version":"1.0.0"}\n'
        new_bytes = b'{"version":"1.0.1"}\n'
        new_sha = hashlib.sha256(new_bytes).hexdigest()
        old_asset = {
            'name': 'manifest.json',
            'size': len(old_bytes),
            'apiUrl': f'https://api.github.com/repos/{repo}/releases/assets/101',
        }
        stale_asset = {
            'name': 'manifest.json.next',
            'size': 1,
            'apiUrl': f'https://api.github.com/repos/{repo}/releases/assets/100',
        }
        next_asset = {
            'name': 'manifest.json.next',
            'size': len(new_bytes),
            'digest': f'sha256:{new_sha}',
            'apiUrl': f'https://api.github.com/repos/{repo}/releases/assets/102',
        }

        def make_result(stdout=''):
            return subprocess.CompletedProcess([], 0, stdout, '')

        with tempfile.TemporaryDirectory() as temp:
            manifest_path = Path(temp) / 'manifest.json'
            manifest_path.write_bytes(new_bytes)

            # 1. Missing manifest uploads directly without --clobber
            calls = []

            def run_first(cmd, **kwargs):
                calls.append(cmd)
                if cmd[:3] == ['gh', 'release', 'view']:
                    return make_result(json.dumps({'assets': []}))
                return make_result()

            self.assertEqual(replace_manifest_asset(tag, repo, manifest_path, run=run_first), 'uploaded')
            self.assertFalse(any('--clobber' in c for c in calls))

            # 2. Identical remote manifest skips delete/upload/patch completely
            calls = []

            def run_same(cmd, **kwargs):
                calls.append(cmd)
                if cmd[:3] == ['gh', 'release', 'view']:
                    return make_result(json.dumps({'assets': [old_asset]}))
                if cmd[:3] == ['gh', 'release', 'download']:
                    out_dir = Path(cmd[cmd.index('--dir') + 1])
                    (out_dir / 'manifest.json').write_bytes(new_bytes)
                return make_result()

            self.assertEqual(replace_manifest_asset(tag, repo, manifest_path, run=run_same), 'unchanged')
            self.assertEqual(len(calls), 2)

            # 3. Happy path cleans stale .next, uploads .next, deletes old, renames .next
            calls = []
            view_count = 0

            def run_swap(cmd, **kwargs):
                nonlocal view_count
                calls.append(cmd)
                if cmd[:3] == ['gh', 'release', 'view']:
                    view_count += 1
                    payload = [old_asset, stale_asset] if view_count == 1 else [old_asset, next_asset]
                    return make_result(json.dumps({'assets': payload}))
                if cmd[:3] == ['gh', 'release', 'download']:
                    out_dir = Path(cmd[cmd.index('--dir') + 1])
                    (out_dir / 'manifest.json').write_bytes(old_bytes)
                return make_result()

            self.assertEqual(replace_manifest_asset(tag, repo, manifest_path, run=run_swap), 'replaced')
            self.assertFalse(any('--clobber' in c for c in calls))
            delete_old = calls.index(['gh', 'api', '-X', 'DELETE', f'repos/{repo}/releases/assets/101'])
            patch_next = calls.index(['gh', 'api', '-X', 'PATCH', f'repos/{repo}/releases/assets/102', '-f', 'name=manifest.json'])
            upload_next = next(i for i, c in enumerate(calls) if c[:3] == ['gh', 'release', 'upload'])
            self.assertLess(upload_next, delete_old)
            self.assertLess(delete_old, patch_next)

            # 4. Staged upload verification mismatch deletes .next and never touches live manifest
            calls = []
            view_count = 0

            def run_bad_stage(cmd, **kwargs):
                nonlocal view_count
                calls.append(cmd)
                if cmd[:3] == ['gh', 'release', 'view']:
                    view_count += 1
                    bad_next = {**next_asset, 'digest': f'sha256:{"0" * 64}'}
                    return make_result(json.dumps({'assets': [old_asset] if view_count == 1 else [old_asset, bad_next]}))
                if cmd[:3] == ['gh', 'release', 'download']:
                    out_dir = Path(cmd[cmd.index('--dir') + 1])
                    (out_dir / 'manifest.json').write_bytes(old_bytes)
                return make_result()

            with self.assertRaisesRegex(ValueError, 'verification failed'):
                replace_manifest_asset(tag, repo, manifest_path, run=run_bad_stage)
            self.assertNotIn(['gh', 'api', '-X', 'DELETE', f'repos/{repo}/releases/assets/101'], calls)
            self.assertIn(['gh', 'api', '-X', 'DELETE', f'repos/{repo}/releases/assets/102'], calls)

            # 5. Rename PATCH failure after DELETE immediately restores previous manifest.json
            calls = []
            view_count = 0

            def run_patch_fail(cmd, **kwargs):
                nonlocal view_count
                calls.append(cmd)
                if cmd[:3] == ['gh', 'release', 'view']:
                    view_count += 1
                    if view_count == 1:
                        return make_result(json.dumps({'assets': [old_asset]}))
                    if view_count == 2:
                        return make_result(json.dumps({'assets': [old_asset, next_asset]}))
                    return make_result(json.dumps({'assets': [next_asset]}))
                if cmd[:3] == ['gh', 'release', 'download']:
                    out_dir = Path(cmd[cmd.index('--dir') + 1])
                    (out_dir / 'manifest.json').write_bytes(old_bytes)
                if cmd[:4] == ['gh', 'api', '-X', 'PATCH']:
                    raise subprocess.CalledProcessError(1, cmd)
                return make_result()

            stderr = io.StringIO()
            with patch('sys.stderr', stderr), self.assertRaises(subprocess.CalledProcessError):
                replace_manifest_asset(tag, repo, manifest_path, run=run_patch_fail)
            self.assertIn('restoring previous manifest.json', stderr.getvalue())
            self.assertEqual(calls[-1][:3], ['gh', 'release', 'upload'])
            self.assertTrue(calls[-1][-1].endswith('manifest.json'))

            # 6. Missing digest downloads staged file and rejects same-size tampered bytes
            tampered_same_size = b'{"version":"9.9.9"}\n'
            self.assertEqual(len(tampered_same_size), len(new_bytes))
            no_digest_next = {k: v for k, v in next_asset.items() if k != 'digest'}
            calls = []
            view_count = 0

            def run_no_digest_bad(cmd, **kwargs):
                nonlocal view_count
                calls.append(cmd)
                if cmd[:3] == ['gh', 'release', 'view']:
                    view_count += 1
                    return make_result(json.dumps({'assets': [old_asset] if view_count == 1 else [old_asset, no_digest_next]}))
                if cmd[:3] == ['gh', 'release', 'download']:
                    out_dir = Path(cmd[cmd.index('--dir') + 1])
                    pattern = cmd[cmd.index('--pattern') + 1]
                    (out_dir / pattern).write_bytes(tampered_same_size if pattern.endswith('.next') else old_bytes)
                return make_result()

            with self.assertRaisesRegex(ValueError, 'downloaded SHA-256'):
                replace_manifest_asset(tag, repo, manifest_path, run=run_no_digest_bad)
            self.assertNotIn(['gh', 'api', '-X', 'DELETE', f'repos/{repo}/releases/assets/101'], calls)
            self.assertIn(['gh', 'api', '-X', 'DELETE', f'repos/{repo}/releases/assets/102'], calls)

            # 7. Missing digest with matching downloaded bytes succeeds
            view_count = 0

            def run_no_digest_ok(cmd, **kwargs):
                nonlocal view_count
                if cmd[:3] == ['gh', 'release', 'view']:
                    view_count += 1
                    return make_result(json.dumps({'assets': [old_asset] if view_count == 1 else [old_asset, no_digest_next]}))
                if cmd[:3] == ['gh', 'release', 'download']:
                    out_dir = Path(cmd[cmd.index('--dir') + 1])
                    pattern = cmd[cmd.index('--pattern') + 1]
                    (out_dir / pattern).write_bytes(new_bytes if pattern.endswith('.next') else old_bytes)
                return make_result()

            self.assertEqual(replace_manifest_asset(tag, repo, manifest_path, run=run_no_digest_ok), 'replaced')

            # 8. Lost DELETE response when old manifest is already gone continues to PATCH rename
            view_count = 0

            def run_delete_lost_response(cmd, **kwargs):
                nonlocal view_count
                if cmd[:3] == ['gh', 'release', 'view']:
                    view_count += 1
                    if view_count == 1:
                        return make_result(json.dumps({'assets': [old_asset]}))
                    if view_count == 2:
                        return make_result(json.dumps({'assets': [old_asset, next_asset]}))
                    return make_result(json.dumps({'assets': [next_asset]}))
                if cmd[:3] == ['gh', 'release', 'download']:
                    out_dir = Path(cmd[cmd.index('--dir') + 1])
                    (out_dir / 'manifest.json').write_bytes(old_bytes)
                if cmd[:4] == ['gh', 'api', '-X', 'DELETE']:
                    raise subprocess.CalledProcessError(1, cmd, stderr='connection reset')
                return make_result()

            stderr = io.StringIO()
            with patch('sys.stderr', stderr):
                self.assertEqual(replace_manifest_asset(tag, repo, manifest_path, run=run_delete_lost_response), 'replaced')
            self.assertIn('DELETE response lost', stderr.getvalue())

            # 9. DELETE failure when old manifest is still live aborts without calling PATCH
            calls = []
            view_count = 0

            def run_delete_still_live(cmd, **kwargs):
                nonlocal view_count
                calls.append(cmd)
                if cmd[:3] == ['gh', 'release', 'view']:
                    view_count += 1
                    return make_result(json.dumps({'assets': [old_asset] if view_count == 1 else [old_asset, next_asset]}))
                if cmd[:3] == ['gh', 'release', 'download']:
                    out_dir = Path(cmd[cmd.index('--dir') + 1])
                    (out_dir / 'manifest.json').write_bytes(old_bytes)
                if cmd[:4] == ['gh', 'api', '-X', 'DELETE']:
                    raise subprocess.CalledProcessError(1, cmd)
                return make_result()

            with self.assertRaises(subprocess.CalledProcessError):
                replace_manifest_asset(tag, repo, manifest_path, run=run_delete_still_live)
            self.assertFalse(any(c[:4] == ['gh', 'api', '-X', 'PATCH'] for c in calls))

            # 10. Lost PATCH response when manifest.json is already live reports replaced without rollback upload
            calls = []
            view_count = 0

            def run_patch_lost_response(cmd, **kwargs):
                nonlocal view_count
                calls.append(cmd)
                if cmd[:3] == ['gh', 'release', 'view']:
                    view_count += 1
                    if view_count == 1:
                        return make_result(json.dumps({'assets': [old_asset]}))
                    if view_count == 2:
                        return make_result(json.dumps({'assets': [old_asset, next_asset]}))
                    return make_result(json.dumps({'assets': [{**next_asset, 'name': 'manifest.json'}]}))
                if cmd[:3] == ['gh', 'release', 'download']:
                    out_dir = Path(cmd[cmd.index('--dir') + 1])
                    (out_dir / 'manifest.json').write_bytes(old_bytes)
                if cmd[:4] == ['gh', 'api', '-X', 'PATCH']:
                    raise subprocess.CalledProcessError(1, cmd)
                return make_result()

            stderr = io.StringIO()
            with patch('sys.stderr', stderr):
                self.assertEqual(replace_manifest_asset(tag, repo, manifest_path, run=run_patch_lost_response), 'replaced')
            self.assertIn('PATCH response lost', stderr.getvalue())
            self.assertEqual(sum(1 for c in calls if c[:3] == ['gh', 'release', 'upload']), 1)

            # 11. Both rename PATCH and rollback upload fail: raises RuntimeError preserving both errors + recovery endpoint
            view_count = 0
            upload_count = 0

            def run_patch_and_rollback_fail(cmd, **kwargs):
                nonlocal view_count, upload_count
                if cmd[:3] == ['gh', 'release', 'view']:
                    view_count += 1
                    if view_count == 1:
                        return make_result(json.dumps({'assets': [old_asset]}))
                    if view_count == 2:
                        return make_result(json.dumps({'assets': [old_asset, next_asset]}))
                    return make_result(json.dumps({'assets': [next_asset]}))
                if cmd[:3] == ['gh', 'release', 'download']:
                    out_dir = Path(cmd[cmd.index('--dir') + 1])
                    (out_dir / 'manifest.json').write_bytes(old_bytes)
                if cmd[:4] == ['gh', 'api', '-X', 'PATCH']:
                    raise subprocess.CalledProcessError(1, cmd)
                if cmd[:3] == ['gh', 'release', 'upload']:
                    upload_count += 1
                    if upload_count == 2:
                        raise subprocess.CalledProcessError(2, cmd)
                return make_result()

            with self.assertRaisesRegex(RuntimeError, r'rename failed.*rollback upload failed.*releases/assets/102'):
                replace_manifest_asset(tag, repo, manifest_path, run=run_patch_and_rollback_fail)

    def test_ocr_assets_workflow_has_only_manual_trigger(self):
        workflow = (REPO_ROOT / '.github' / 'workflows' / 'ocr-assets.yml').read_text(encoding='utf-8')
        triggers = workflow.split('on:\n', 1)[1].split('\npermissions:', 1)[0]
        self.assertEqual(re.findall(r'^  (\w+):', triggers, re.M), ['workflow_dispatch'])
        self.assertIn('[ "$RELEASE_TAG" != "ocr-onnx-v1" ]', workflow)
        self.assertNotRegex(workflow, r'gh release upload[^\n]*--clobber')


if __name__ == '__main__':
    unittest.main()
