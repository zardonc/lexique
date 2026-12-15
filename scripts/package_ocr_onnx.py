"""Reproducible packaging and validation for Lexique local ONNX OCR runtimes, model packs, and manifest.json."""
import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import re
import stat
import zipfile

VALID_PLATFORMS = ('windows-x64', 'macos-arm64', 'macos-x64')
VALID_TIERS = ('mobile', 'server')
VALID_LANGUAGES = ('latin', 'ch')
PLATFORM_LIBRARIES = {
    'windows-x64': 'onnxruntime.dll',
    'macos-arm64': 'libonnxruntime.dylib',
    'macos-x64': 'libonnxruntime.dylib',
}
RUNTIME_LICENSE_FILES = ('onnxruntime-LICENSE.txt', 'ATTRIBUTION.md')
MODEL_LICENSE_FILES = ('rapidocr-LICENSE.txt', 'paddleocr-LICENSE.txt', 'ATTRIBUTION.md')
REQUIRED_MODEL_FILES = ('det.onnx', 'rec.onnx', 'keys.txt')
OPTIONAL_MODEL_FILES = ('cls.onnx',)
REQUIRED_FRENCH_CHARS = ('é', 'è', 'ê', 'ç', 'œ', '’')
SHA256_RE = re.compile(r'^[0-9a-f]{64}$')
FIXED_ZIP_TIME = (2026, 1, 1, 0, 0, 0)


def digest(path: Path) -> str:
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def _validate_sha256(value: str, label: str) -> None:
    if not isinstance(value, str) or not SHA256_RE.match(value):
        raise ValueError(f'Invalid SHA-256 for {label}: {value!r}')


def _validate_https_url(url: str, label: str) -> None:
    if not isinstance(url, str) or not url.startswith('https://') or len(url) <= len('https://'):
        raise ValueError(f'Expected HTTPS URL for {label}: {url!r}')


def load_lockfile(path: Path) -> dict:
    data = json.loads(Path(path).read_text(encoding='utf-8'))
    if data.get('schema_version') != 1:
        raise ValueError(f"Unsupported lockfile schema_version: {data.get('schema_version')!r}")
    for platform in VALID_PLATFORMS:
        if platform not in data.get('runtimes', {}):
            raise ValueError(f'Missing runtime platform in lockfile: {platform}')
        rt = data['runtimes'][platform]
        _validate_sha256(rt.get('sha256', ''), f'runtime:{platform}')
        if not isinstance(rt.get('size'), int) or rt['size'] <= 0:
            raise ValueError(f'Invalid runtime size for {platform}')
        for url in rt.get('urls', []):
            _validate_https_url(url, f'runtime:{platform}')
    for pack_id, pack in data.get('packs', {}).items():
        if pack.get('tier') not in VALID_TIERS:
            raise ValueError(f'Invalid tier for pack {pack_id}')
        if pack.get('language') not in VALID_LANGUAGES:
            raise ValueError(f'Invalid language for pack {pack_id}')
        files = pack.get('files', {})
        for req in REQUIRED_MODEL_FILES:
            if req not in files:
                raise ValueError(f'Pack {pack_id} missing required file entry {req}')
        for fname, entry in files.items():
            _validate_sha256(entry.get('sha256', ''), f'pack:{pack_id}:{fname}')
            _validate_https_url(entry.get('url', ''), f'pack:{pack_id}:{fname}')
    return data


def _write_deterministic_zip(archive: Path, entries: list[tuple[str, Path]]) -> tuple[str, int]:
    sidecar = archive.with_suffix('.zip.sha256')
    if archive.exists() or sidecar.exists():
        raise FileExistsError(f'Preserving existing OCR archive: {archive}')
    archive.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(archive, 'x', zipfile.ZIP_DEFLATED, compresslevel=9) as zipped:
        for arcname, src in sorted(entries, key=lambda item: item[0]):
            if src.is_symlink() or not src.is_file():
                raise ValueError(f'Archive source must be a regular file (no symlinks): {src}')
            info = zipfile.ZipInfo(arcname, FIXED_ZIP_TIME)
            info.create_system = 3
            mode = 0o755 if src.stat().st_mode & stat.S_IXUSR else 0o644
            info.external_attr = (stat.S_IFREG | mode) << 16
            info.compress_type = zipfile.ZIP_DEFLATED
            zipped.writestr(info, src.read_bytes(), compresslevel=9)
    checksum = digest(archive)
    sidecar.write_text(f'{checksum}  {archive.name}\n', encoding='utf-8')
    return checksum, archive.stat().st_size


def _collect_licenses(license_dir: Path, names: tuple[str, ...]) -> list[tuple[str, Path]]:
    result: list[tuple[str, Path]] = []
    for name in names:
        path = license_dir / name
        if path.is_symlink() or not path.is_file():
            raise ValueError(f'Missing required license file: {path}')
        result.append((f'licenses/{name}', path))
    return result


def package_runtime(
    source_dir: Path,
    output_dir: Path,
    platform: str,
    version: str,
    license_dir: Path,
) -> dict:
    if platform not in PLATFORM_LIBRARIES:
        raise ValueError(f'Unsupported runtime platform: {platform}')
    source_dir, output_dir, license_dir = Path(source_dir), Path(output_dir), Path(license_dir)
    lib_name = PLATFORM_LIBRARIES[platform]
    lib_path = source_dir / lib_name
    if lib_path.is_symlink() or not lib_path.is_file():
        raise ValueError(f'Missing required runtime library {lib_name} in {source_dir}')

    entries: list[tuple[str, Path]] = [(lib_name, lib_path)]
    entries.extend(_collect_licenses(license_dir, RUNTIME_LICENSE_FILES))

    archive = output_dir / f'Lexique-ocr-runtime-{platform}-v{version}.zip'
    checksum, size = _write_deterministic_zip(archive, entries)
    return {
        'id': f'onnxruntime-{platform}',
        'tier': None,
        'language': None,
        'platform': platform,
        'version': version,
        'file': archive.name,
        'size': size,
        'sha256': checksum,
        'license': {
            'spdx': 'MIT',
            'files': [f'licenses/{name}' for name in RUNTIME_LICENSE_FILES],
        },
    }


def _verify_french_accents(keys_path: Path) -> None:
    chars = set(keys_path.read_text(encoding='utf-8').splitlines())
    missing = [ch for ch in REQUIRED_FRENCH_CHARS if ch not in chars]
    if missing:
        raise ValueError(f'Latin keys.txt missing required French characters: {missing}')


def package_model_pack(
    source_dir: Path,
    output_dir: Path,
    pack_id: str,
    tier: str,
    language: str,
    version: str,
    license_dir: Path,
) -> dict:
    if tier not in VALID_TIERS:
        raise ValueError(f'Unsupported model tier: {tier}')
    if language not in VALID_LANGUAGES:
        raise ValueError(f'Unsupported model language: {language}')
    source_dir, output_dir, license_dir = Path(source_dir), Path(output_dir), Path(license_dir)

    entries: list[tuple[str, Path]] = []
    for name in REQUIRED_MODEL_FILES:
        path = source_dir / name
        if path.is_symlink() or not path.is_file():
            raise ValueError(f'Missing required model file {name} in {source_dir}')
        entries.append((name, path))
    if language == 'latin':
        _verify_french_accents(source_dir / 'keys.txt')
    for name in OPTIONAL_MODEL_FILES:
        path = source_dir / name
        if path.exists():
            if path.is_symlink() or not path.is_file():
                raise ValueError(f'Optional model file must be a regular file: {path}')
            entries.append((name, path))

    entries.extend(_collect_licenses(license_dir, MODEL_LICENSE_FILES))

    archive = output_dir / f'Lexique-ocr-{pack_id}-v{version}.zip'
    checksum, size = _write_deterministic_zip(archive, entries)
    return {
        'id': pack_id,
        'tier': tier,
        'language': language,
        'platform': 'any',
        'version': version,
        'file': archive.name,
        'size': size,
        'sha256': checksum,
        'license': {
            'spdx': 'Apache-2.0',
            'files': [f'licenses/{name}' for name in MODEL_LICENSE_FILES],
        },
    }


def validate_archive(
    archive_path: Path,
    expected_kind: str,
    expected_sha256: str | None = None,
    platform: str | None = None,
    language: str | None = None,
) -> None:
    archive_path = Path(archive_path)
    if expected_sha256 is not None:
        actual = digest(archive_path)
        if actual != expected_sha256:
            raise ValueError(f'Archive SHA-256 mismatch: expected {expected_sha256}, got {actual}')

    names: set[str] = set()
    with zipfile.ZipFile(archive_path, 'r') as zf:
        for info in zf.infolist():
            name = info.filename
            if name.startswith('/') or '\\' in name:
                raise ValueError(f'Unsafe archive path: {name!r}')
            parts = PurePosixPath(name).parts
            if any(part in ('..', '') for part in parts):
                raise ValueError(f'Path traversal in archive entry: {name!r}')
            mode = info.external_attr >> 16
            if stat.S_ISLNK(mode):
                raise ValueError(f'Symlink entry forbidden in archive: {name!r}')
            names.add(name)

        if expected_kind == 'runtime':
            if platform not in PLATFORM_LIBRARIES:
                raise ValueError(f'Platform required to validate runtime archive: {platform!r}')
            required = {PLATFORM_LIBRARIES[platform]} | {f'licenses/{f}' for f in RUNTIME_LICENSE_FILES}
            missing = sorted(required - names)
            if missing:
                raise ValueError(f'Runtime archive missing required entries: {missing}')
        elif expected_kind == 'model':
            required = set(REQUIRED_MODEL_FILES) | {f'licenses/{f}' for f in MODEL_LICENSE_FILES}
            missing = sorted(required - names)
            if missing:
                raise ValueError(f'Model archive missing required entries: {missing}')
            if language == 'latin':
                chars = set(zf.read('keys.txt').decode('utf-8').splitlines())
                missing_chars = [ch for ch in REQUIRED_FRENCH_CHARS if ch not in chars]
                if missing_chars:
                    raise ValueError(f'Latin archive keys.txt missing French chars: {missing_chars}')
        else:
            raise ValueError(f'Unknown archive kind: {expected_kind!r}')


def generate_manifest(
    runtimes: list[dict],
    packs: list[dict],
    version: str,
    min_app_version: str,
    base_urls: list[str],
    output_path: Path | None = None,
) -> dict:
    if len(base_urls) < 2:
        raise ValueError('At least two base_urls (primary + mirror) are required')
    cleaned_bases = [url.rstrip('/') for url in base_urls]
    for url in cleaned_bases:
        _validate_https_url(url, 'base_url')

    def _enrich(entry: dict) -> dict:
        enriched = dict(entry)
        enriched['min_app_version'] = min_app_version
        enriched['urls'] = [f"{base}/{entry['file']}" for base in cleaned_bases]
        return enriched

    manifest = {
        'schema_version': 1,
        'version': version,
        'min_app_version': min_app_version,
        'runtimes': [_enrich(rt) for rt in runtimes],
        'packs': [_enrich(pack) for pack in packs],
    }
    validate_manifest(manifest)
    if output_path is not None:
        output_path = Path(output_path)
        output_path.parent.mkdir(parents=True, exist_ok=True)
        output_path.write_text(json.dumps(manifest, indent=2) + '\n', encoding='utf-8')
    return manifest


def validate_manifest(manifest: dict) -> None:
    if manifest.get('schema_version') != 1:
        raise ValueError(f"Unsupported manifest schema_version: {manifest.get('schema_version')!r}")
    if not manifest.get('version') or not manifest.get('min_app_version'):
        raise ValueError('Manifest requires non-empty version and min_app_version')

    for rt in manifest.get('runtimes', []):
        for key in ('id', 'platform', 'version', 'min_app_version', 'size', 'sha256', 'urls', 'license'):
            if key not in rt:
                raise ValueError(f'Runtime entry missing required field {key}')
        if rt['platform'] not in VALID_PLATFORMS:
            raise ValueError(f"Invalid runtime platform: {rt['platform']!r}")
        _validate_sha256(rt['sha256'], rt['id'])
        if not isinstance(rt['size'], int) or rt['size'] <= 0:
            raise ValueError(f"Invalid size for runtime {rt['id']}")
        if not isinstance(rt['urls'], list) or len(rt['urls']) < 2:
            raise ValueError(f"Runtime {rt['id']} requires primary + mirror URLs")
        for url in rt['urls']:
            _validate_https_url(url, rt['id'])
        if not rt['license'].get('spdx') or not rt['license'].get('files'):
            raise ValueError(f"Runtime {rt['id']} missing license metadata")

    for pack in manifest.get('packs', []):
        for key in ('id', 'tier', 'language', 'platform', 'version', 'min_app_version', 'size', 'sha256', 'urls', 'license'):
            if key not in pack:
                raise ValueError(f'Pack entry missing required field {key}')
        if pack['tier'] not in VALID_TIERS:
            raise ValueError(f"Invalid pack tier: {pack['tier']!r}")
        if pack['language'] not in VALID_LANGUAGES:
            raise ValueError(f"Invalid pack language: {pack['language']!r}")
        _validate_sha256(pack['sha256'], pack['id'])
        if not isinstance(pack['size'], int) or pack['size'] <= 0:
            raise ValueError(f"Invalid size for pack {pack['id']}")
        if not isinstance(pack['urls'], list) or len(pack['urls']) < 2:
            raise ValueError(f"Pack {pack['id']} requires primary + mirror URLs")
        for url in pack['urls']:
            _validate_https_url(url, pack['id'])
        if not pack['license'].get('spdx') or not pack['license'].get('files'):
            raise ValueError(f"Pack {pack['id']} missing license metadata")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest='command', required=True)

    rt_cmd = sub.add_parser('package-runtime')
    rt_cmd.add_argument('source', type=Path)
    rt_cmd.add_argument('output', type=Path)
    rt_cmd.add_argument('--platform', required=True, choices=VALID_PLATFORMS)
    rt_cmd.add_argument('--version', required=True)
    rt_cmd.add_argument('--licenses', type=Path, default=Path('resources/ocr-onnx/licenses'))

    model_cmd = sub.add_parser('package-model')
    model_cmd.add_argument('source', type=Path)
    model_cmd.add_argument('output', type=Path)
    model_cmd.add_argument('--id', required=True)
    model_cmd.add_argument('--tier', required=True, choices=VALID_TIERS)
    model_cmd.add_argument('--language', required=True, choices=VALID_LANGUAGES)
    model_cmd.add_argument('--version', required=True)
    model_cmd.add_argument('--licenses', type=Path, default=Path('resources/ocr-onnx/licenses'))

    val_cmd = sub.add_parser('validate')
    val_cmd.add_argument('--manifest', type=Path)
    val_cmd.add_argument('--lockfile', type=Path)

    args = parser.parse_args()
    if args.command == 'package-runtime':
        print(json.dumps(package_runtime(args.source, args.output, args.platform, args.version, args.licenses), indent=2))
    elif args.command == 'package-model':
        print(
            json.dumps(
                package_model_pack(args.source, args.output, args.id, args.tier, args.language, args.version, args.licenses),
                indent=2,
            )
        )
    elif args.command == 'validate':
        if args.lockfile:
            load_lockfile(args.lockfile)
        if args.manifest:
            validate_manifest(json.loads(args.manifest.read_text(encoding='utf-8')))
        print('OK')


if __name__ == '__main__':
    main()
