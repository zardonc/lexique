"""Reproducible packaging and validation for Lexique local ONNX OCR runtimes, model packs, and manifest.json."""
import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import re
import stat
import subprocess
import sys
import tarfile
import tempfile
from urllib.error import HTTPError, URLError
from urllib.parse import urlsplit
from urllib.request import Request, urlopen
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
DEFAULT_RELEASE_BASE_URL = 'https://github.com/zardonc/lexique/releases/download/ocr-onnx-v1'
MAX_UPSTREAM_BYTES = 512 * 1024 * 1024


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
            if not isinstance(entry.get('size'), int) or entry['size'] <= 0:
                raise ValueError(f'Invalid size for pack:{pack_id}:{fname}')
            _validate_https_url(entry.get('url', ''), f'pack:{pack_id}:{fname}')
            for url in entry.get('urls', []):
                _validate_https_url(url, f'pack:{pack_id}:{fname}')
    return data


def _write_deterministic_zip(
    archive: Path,
    entries: list[tuple[str, Path]],
    executable_entries: set[str] | frozenset[str] = frozenset(),
) -> tuple[str, int]:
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
            is_exec = arcname in executable_entries or bool(src.stat().st_mode & stat.S_IXUSR)
            mode = 0o755 if is_exec else 0o644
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

    executable = {lib_name} if platform.startswith('macos-') else frozenset()
    archive = output_dir / f'Lexique-ocr-runtime-{platform}-v{version}.zip'
    checksum, size = _write_deterministic_zip(archive, entries, executable_entries=executable)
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
    modes: dict[str, int] = {}
    with zipfile.ZipFile(archive_path, 'r') as zf:
        for info in zf.infolist():
            name = info.filename
            _validate_member_path(name)
            mode = info.external_attr >> 16
            if stat.S_ISLNK(mode):
                raise ValueError(f'Symlink entry forbidden in archive: {name!r}')
            names.add(name)
            modes[name] = mode

        if expected_kind == 'runtime':
            if platform not in PLATFORM_LIBRARIES:
                raise ValueError(f'Platform required to validate runtime archive: {platform!r}')
            lib_name = PLATFORM_LIBRARIES[platform]
            required = {lib_name} | {f'licenses/{f}' for f in RUNTIME_LICENSE_FILES}
            missing = sorted(required - names)
            if missing:
                raise ValueError(f'Runtime archive missing required entries: {missing}')
            if platform.startswith('macos-') and (modes[lib_name] & 0o111) == 0:
                raise ValueError(f'macOS runtime library must be executable: {lib_name}')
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


def _normalize_https_urls(
    urls: list[str],
    *,
    strip_trailing_slash: bool = True,
    label: str = 'base_url',
) -> list[str]:
    cleaned: list[str] = []
    for raw in urls:
        url = raw.strip()
        if strip_trailing_slash:
            url = url.rstrip('/')
        if not url:
            continue
        _validate_https_url(url, label)
        if url not in cleaned:
            cleaned.append(url)
    if not cleaned:
        raise ValueError(f'At least one HTTPS {label} is required')
    return cleaned


def probe_mirror_detail(url: str, timeout: float = 10.0) -> tuple[bool, str | None]:
    _validate_https_url(url, 'mirror_url')
    last_reason = 'no probe response'
    for method, headers in (('HEAD', {}), ('GET', {'Range': 'bytes=0-0'})):
        req = Request(url, headers=headers, method=method)
        try:
            with urlopen(req, timeout=timeout) as resp:
                status = getattr(resp, 'status', 200)
                final_url = resp.geturl()
                if not final_url.startswith('https://'):
                    return False, f'non-HTTPS redirect to {final_url}'
                if status in (200, 206):
                    return True, None
                last_reason = f'HTTP {status}'
                return False, last_reason
        except HTTPError as err:
            err.close()
            last_reason = f'HTTP {err.code} {err.reason}'.strip()
            if method == 'HEAD' and err.code in (405, 501):
                continue
            return False, last_reason
        except (URLError, OSError, TimeoutError) as err:
            last_reason = f'{type(err).__name__}: {err}'
            return False, last_reason
    return False, last_reason


def resolve_base_urls(
    primary_url: str,
    mirror_url: str | None = None,
    expected_files: list[str] | tuple[str, ...] = (),
    probe=probe_mirror_detail,
) -> list[str]:
    primary = _normalize_https_urls([primary_url], strip_trailing_slash=True, label='base_url')[0]
    if mirror_url is None or not mirror_url.strip():
        return [primary]
    mirror = mirror_url.strip().rstrip('/')
    _validate_https_url(mirror, 'mirror_url')
    if mirror == primary:
        return [primary]
    if expected_files and probe is not None:
        for filename in expected_files:
            candidate = f'{mirror}/{filename}'
            ok, reason = probe(candidate)
            if not ok:
                detail = f' ({reason})' if reason else ''
                print(
                    f'WARNING: Mirror URL unavailable {candidate}{detail}; falling back to single source {primary}',
                    file=sys.stderr,
                )
                return [primary]
    return [primary, mirror]


def _asset_api_endpoint(asset: dict, repo: str) -> str:
    api_url = asset.get('apiUrl', '')
    path = urlsplit(api_url).path.lstrip('/')
    prefix = f'repos/{repo}/releases/assets/'
    if not path.startswith(prefix) or not path[len(prefix):].isdigit():
        raise ValueError(f'Invalid release asset apiUrl for {asset.get("name")!r}: {api_url!r}')
    return path


def _fetch_release_assets(tag: str, repo: str, run=subprocess.run) -> list[dict]:
    result = run(
        ['gh', 'release', 'view', tag, '--repo', repo, '--json', 'assets'],
        capture_output=True,
        text=True,
        check=True,
    )
    return json.loads(result.stdout).get('assets', [])


def _verify_staged_manifest(
    tag: str,
    repo: str,
    next_asset: dict,
    expected_size: int,
    expected_sha256: str,
    work_dir: Path,
    run=subprocess.run,
) -> str:
    next_endpoint = _asset_api_endpoint(next_asset, repo)
    remote_size = next_asset.get('size')
    remote_digest = next_asset.get('digest')
    if remote_size != expected_size:
        run(['gh', 'api', '-X', 'DELETE', next_endpoint], check=False)
        raise ValueError(
            f'Staged manifest.json.next verification failed: size {remote_size}/{expected_size}'
        )
    if isinstance(remote_digest, str) and remote_digest.lower().startswith('sha256:'):
        if remote_digest.lower() != f'sha256:{expected_sha256}':
            run(['gh', 'api', '-X', 'DELETE', next_endpoint], check=False)
            raise ValueError(
                f'Staged manifest.json.next verification failed: digest {remote_digest!r}'
            )
        return next_endpoint

    # GitHub did not supply a SHA-256 digest: download staged asset and verify exact hash.
    verify_dir = work_dir / 'verify-next'
    verify_dir.mkdir(exist_ok=True)
    run(
        ['gh', 'release', 'download', tag, '--repo', repo, '--pattern', 'manifest.json.next', '--dir', str(verify_dir)],
        check=True,
    )
    actual_sha256 = digest(verify_dir / 'manifest.json.next')
    if actual_sha256 != expected_sha256:
        run(['gh', 'api', '-X', 'DELETE', next_endpoint], check=False)
        raise ValueError(
            f'Staged manifest.json.next verification failed: '
            f'downloaded SHA-256 {actual_sha256}, expected {expected_sha256}'
        )
    return next_endpoint


def replace_manifest_asset(
    tag: str,
    repo: str,
    manifest_path: Path,
    run=subprocess.run,
) -> str:
    """Replace manifest.json without using destructive upload --clobber.

    Stages manifest.json.next first and verifies its remote size and SHA-256
    (downloading the staged asset whenever GitHub omits digest metadata), then
    deletes the old manifest and renames the staged asset. Because GitHub
    Releases has no atomic replace endpoint, this minimizes rather than
    mathematically eliminates the DELETE->PATCH window: it reconciles lost
    responses on DELETE/PATCH and restores the backed-up manifest on failure,
    raising both errors with the staged recovery endpoint if rollback fails.
    """
    manifest_path = Path(manifest_path)
    new_bytes = manifest_path.read_bytes()
    new_size = len(new_bytes)
    new_sha256 = hashlib.sha256(new_bytes).hexdigest()
    assets = _fetch_release_assets(tag, repo, run=run)
    by_name = {asset['name']: asset for asset in assets if 'name' in asset}
    old_asset = by_name.get('manifest.json')

    if old_asset is None:
        run(['gh', 'release', 'upload', tag, '--repo', repo, str(manifest_path)], check=True)
        return 'uploaded'

    with tempfile.TemporaryDirectory(prefix='lexique-manifest-swap-') as temp_root:
        work_dir = Path(temp_root)
        backup_path = work_dir / 'manifest.json'
        run(
            ['gh', 'release', 'download', tag, '--repo', repo, '--pattern', 'manifest.json', '--dir', str(work_dir)],
            check=True,
        )
        if backup_path.read_bytes() == new_bytes:
            return 'unchanged'

        stale_next = by_name.get('manifest.json.next')
        if stale_next is not None:
            run(['gh', 'api', '-X', 'DELETE', _asset_api_endpoint(stale_next, repo)], check=True)

        staged_dir = work_dir / 'staged'
        staged_dir.mkdir()
        staged_path = staged_dir / 'manifest.json.next'
        staged_path.write_bytes(new_bytes)
        run(['gh', 'release', 'upload', tag, '--repo', repo, str(staged_path)], check=True)

        refreshed = _fetch_release_assets(tag, repo, run=run)
        next_asset = next((a for a in refreshed if a.get('name') == 'manifest.json.next'), None)
        if next_asset is None:
            raise RuntimeError('Staged manifest.json.next not found after upload')
        next_endpoint = _verify_staged_manifest(
            tag, repo, next_asset, new_size, new_sha256, work_dir, run=run
        )

        old_endpoint = _asset_api_endpoint(old_asset, repo)
        try:
            run(['gh', 'api', '-X', 'DELETE', old_endpoint], check=True)
        except Exception:
            post_delete = _fetch_release_assets(tag, repo, run=run)
            if any(a.get('name') == 'manifest.json' for a in post_delete):
                raise
            print(
                'WARNING: DELETE response lost but old manifest.json is already removed; '
                'continuing to rename manifest.json.next',
                file=sys.stderr,
            )

        try:
            run(
                ['gh', 'api', '-X', 'PATCH', next_endpoint, '-f', 'name=manifest.json'],
                check=True,
            )
        except Exception as patch_err:
            post_patch = _fetch_release_assets(tag, repo, run=run)
            if any(
                a.get('name') == 'manifest.json' and a.get('apiUrl') == next_asset.get('apiUrl')
                for a in post_patch
            ):
                print(
                    'WARNING: PATCH response lost but manifest.json is already live',
                    file=sys.stderr,
                )
                return 'replaced'
            print('ERROR: Rename of manifest.json.next failed; restoring previous manifest.json', file=sys.stderr)
            try:
                run(['gh', 'release', 'upload', tag, '--repo', repo, str(backup_path)], check=True)
            except Exception as restore_err:
                raise RuntimeError(
                    f'Manifest rename failed ({patch_err}) and rollback upload failed ({restore_err}); '
                    f'manifest.json is missing on {tag}. '
                    f'Recover by renaming {next_endpoint} to manifest.json.'
                ) from patch_err
            raise
    return 'replaced'


def verify_sidecar_content(sidecar_path: Path, expected_filename: str, expected_sha256: str) -> None:
    _validate_sha256(expected_sha256.lower(), expected_filename)
    expected = f'{expected_sha256.lower()}  {expected_filename}'
    actual = Path(sidecar_path).read_text(encoding='utf-8').strip()
    if actual != expected:
        raise ValueError(
            f'Published checksum sidecar mismatch for {expected_filename}.sha256: '
            f'remote {actual!r}, expected {expected!r}'
        )


def verify_release_compatibility(manifest: dict, remote_assets: list[dict]) -> list[str]:
    """Fail if any already-published release asset conflicts with manifest size/SHA-256.

    Returns filenames whose remote metadata matched size but lacked a sha256 digest.
    """
    assets_by_name = {asset['name']: asset for asset in remote_assets if 'name' in asset}
    unverified_digests: list[str] = []
    for entry in (*manifest.get('runtimes', []), *manifest.get('packs', [])):
        name = entry['file']
        remote = assets_by_name.get(name)
        if remote is None:
            continue
        remote_size = remote.get('size')
        if remote_size != entry['size']:
            raise ValueError(
                f'Published asset size mismatch for {name}: remote {remote_size}, manifest {entry["size"]}'
            )
        digest_value = remote.get('digest')
        if isinstance(digest_value, str) and digest_value.startswith('sha256:'):
            remote_sha = digest_value[len('sha256:'):].lower()
            if remote_sha != entry['sha256'].lower():
                raise ValueError(
                    f'Published asset SHA-256 mismatch for {name}: remote {remote_sha}, manifest {entry["sha256"]}'
                )
        else:
            unverified_digests.append(name)
    return unverified_digests


def _validate_member_path(member_name: str) -> None:
    if not member_name or member_name.startswith('/') or '\\' in member_name:
        raise ValueError(f'Unsafe archive member path: {member_name!r}')
    parts = PurePosixPath(member_name).parts
    if any(part in ('..', '') for part in parts):
        raise ValueError(f'Path traversal in archive member: {member_name!r}')


def extract_member(archive_path: Path, member_name: str, destination: Path) -> None:
    _validate_member_path(member_name)
    archive_path, destination = Path(archive_path), Path(destination)
    destination.parent.mkdir(parents=True, exist_ok=True)
    name_lower = archive_path.name.lower()

    if name_lower.endswith('.zip'):
        with zipfile.ZipFile(archive_path, 'r') as zf:
            try:
                info = zf.getinfo(member_name)
            except KeyError as exc:
                raise ValueError(f'Member {member_name!r} not found in {archive_path}') from exc
            mode = info.external_attr >> 16
            if stat.S_ISLNK(mode) or info.is_dir():
                raise ValueError(f'Archive member must be a regular file: {member_name!r}')
            data = zf.read(info)
    elif name_lower.endswith(('.tgz', '.tar.gz')):
        with tarfile.open(archive_path, 'r:gz') as tf:
            try:
                info = tf.getmember(member_name)
            except KeyError as exc:
                raise ValueError(f'Member {member_name!r} not found in {archive_path}') from exc
            if not info.isreg():
                raise ValueError(f'Archive member must be a regular file: {member_name!r}')
            stream = tf.extractfile(info)
            if stream is None:
                raise ValueError(f'Could not read archive member: {member_name!r}')
            data = stream.read()
    else:
        raise ValueError(f'Unsupported upstream archive format: {archive_path.name}')

    with tempfile.NamedTemporaryFile(dir=destination.parent, delete=False) as tmp:
        tmp.write(data)
        tmp_path = Path(tmp.name)
    tmp_path.replace(destination)


def download_verified_file(
    urls: list[str],
    destination: Path,
    expected_sha256: str,
    expected_size: int | None = None,
    timeout: float = 120.0,
) -> Path:
    _validate_sha256(expected_sha256, str(destination.name))
    cleaned_urls = _normalize_https_urls(urls, strip_trailing_slash=False, label='download_url')
    destination = Path(destination)
    destination.parent.mkdir(parents=True, exist_ok=True)
    if destination.is_file():
        size_ok = expected_size is None or destination.stat().st_size == expected_size
        if size_ok and digest(destination) == expected_sha256:
            return destination

    limit = expected_size if expected_size is not None else MAX_UPSTREAM_BYTES
    errors: list[str] = []
    for url in cleaned_urls:
        tmp_path: Path | None = None
        try:
            req = Request(url, headers={'User-Agent': 'lexique-ocr-packager/1.0'})
            with urlopen(req, timeout=timeout) as resp:
                if not resp.geturl().startswith('https://'):
                    raise ValueError(f'Non-HTTPS redirect rejected for {url}')
                hasher = hashlib.sha256()
                total = 0
                with tempfile.NamedTemporaryFile(dir=destination.parent, delete=False) as tmp:
                    tmp_path = Path(tmp.name)
                    while True:
                        chunk = resp.read(64 * 1024)
                        if not chunk:
                            break
                        total += len(chunk)
                        if total > limit:
                            raise ValueError(f'Download exceeded expected size limit ({limit} bytes)')
                        hasher.update(chunk)
                        tmp.write(chunk)
                if expected_size is not None and total != expected_size:
                    raise ValueError(f'Size mismatch: expected {expected_size}, got {total}')
                actual_sha = hasher.hexdigest()
                if actual_sha != expected_sha256:
                    raise ValueError(f'SHA-256 mismatch: expected {expected_sha256}, got {actual_sha}')
                tmp_path.replace(destination)
                return destination
        except Exception as exc:
            if tmp_path is not None:
                tmp_path.unlink(missing_ok=True)
            errors.append(f'{url}: {exc}')
    raise RuntimeError(f'Failed to download verified {destination.name}: ' + '; '.join(errors))


def _entry_urls(entry: dict) -> list[str]:
    urls: list[str] = []
    if 'url' in entry:
        urls.append(entry['url'])
    for extra in entry.get('urls', []):
        if extra not in urls:
            urls.append(extra)
    return urls


def build_from_lock(
    lockfile_path: Path,
    output_dir: Path,
    license_dir: Path,
    primary_base_url: str = DEFAULT_RELEASE_BASE_URL,
    mirror_url: str | None = None,
    probe_mirror: bool = True,
    cache_dir: Path | None = None,
    manifest_version: str = '1.0.0',
    platforms: tuple[str, ...] | None = None,
    pack_ids: tuple[str, ...] | None = None,
) -> dict:
    lock = load_lockfile(lockfile_path)
    output_dir, license_dir = Path(output_dir), Path(license_dir)
    output_dir.mkdir(parents=True, exist_ok=True)

    selected_platforms = platforms if platforms is not None else VALID_PLATFORMS
    for platform in selected_platforms:
        if platform not in lock['runtimes']:
            raise ValueError(f'Unknown runtime platform in lockfile: {platform}')

    selected_packs = pack_ids if pack_ids is not None else tuple(lock['packs'].keys())
    for pack_id in selected_packs:
        if pack_id not in lock['packs']:
            raise ValueError(f'Unknown model pack in lockfile: {pack_id}')

    with tempfile.TemporaryDirectory(prefix='lexique-ocr-build-') as temp_root:
        work_root = Path(temp_root)
        dl_cache = Path(cache_dir) if cache_dir is not None else work_root / 'cache'
        dl_cache.mkdir(parents=True, exist_ok=True)

        runtimes: list[dict] = []
        for platform in selected_platforms:
            rt = lock['runtimes'][platform]
            archive_path = download_verified_file(
                _entry_urls(rt),
                dl_cache / f"{rt['sha256'][:16]}-{rt['archive_name']}",
                rt['sha256'],
                expected_size=rt['size'],
            )
            rt_stage = work_root / f'rt-{platform}'
            extract_member(archive_path, rt['library_member'], rt_stage / rt['library_name'])
            entry = package_runtime(rt_stage, output_dir, platform, rt['version'], license_dir)
            validate_archive(
                output_dir / entry['file'],
                expected_kind='runtime',
                expected_sha256=None,
                platform=platform,
            )
            runtimes.append(entry)

        packs: list[dict] = []
        for pack_id in selected_packs:
            pack = lock['packs'][pack_id]
            pack_stage = work_root / f'pack-{pack_id}'
            for target_name, file_meta in pack['files'].items():
                cached_name = f"{file_meta['sha256'][:16]}-{file_meta.get('upstream_name', target_name)}"
                fetched = download_verified_file(
                    _entry_urls(file_meta),
                    dl_cache / cached_name,
                    file_meta['sha256'],
                    expected_size=file_meta.get('size'),
                )
                dest = pack_stage / target_name
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_bytes(fetched.read_bytes())
            entry = package_model_pack(
                pack_stage,
                output_dir,
                pack['id'],
                pack['tier'],
                pack['language'],
                pack['version'],
                license_dir,
            )
            validate_archive(
                output_dir / entry['file'],
                expected_kind='model',
                expected_sha256=None,
                language=pack['language'],
            )
            packs.append(entry)

    expected_files = [entry['file'] for entry in (*runtimes, *packs)]
    base_urls = resolve_base_urls(
        primary_base_url,
        mirror_url=mirror_url,
        expected_files=expected_files,
        probe=probe_mirror_detail if probe_mirror else None,
    )
    return generate_manifest(
        runtimes=runtimes,
        packs=packs,
        version=manifest_version,
        min_app_version=lock['min_app_version'],
        base_urls=base_urls,
        output_path=output_dir / 'manifest.json',
    )


def generate_manifest(
    runtimes: list[dict],
    packs: list[dict],
    version: str,
    min_app_version: str,
    base_urls: list[str],
    output_path: Path | None = None,
) -> dict:
    cleaned_bases = _normalize_https_urls(base_urls, strip_trailing_slash=True, label='base_url')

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
        if not isinstance(rt['urls'], list) or not rt['urls']:
            raise ValueError(f"Runtime {rt['id']} requires at least one HTTPS URL")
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
        if not isinstance(pack['urls'], list) or not pack['urls']:
            raise ValueError(f"Pack {pack['id']} requires at least one HTTPS URL")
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

    compat_cmd = sub.add_parser('verify-release-compat')
    compat_cmd.add_argument('--manifest', type=Path, required=True)
    compat_cmd.add_argument('--existing-json', type=Path, required=True)

    sidecar_cmd = sub.add_parser('verify-sidecar')
    sidecar_cmd.add_argument('--manifest', type=Path, required=True)
    sidecar_cmd.add_argument('--sidecar', type=Path, required=True)
    sidecar_cmd.add_argument('--archive-name', required=True)

    replace_cmd = sub.add_parser('replace-manifest')
    replace_cmd.add_argument('--tag', required=True)
    replace_cmd.add_argument('--repo', required=True)
    replace_cmd.add_argument('--manifest', type=Path, required=True)

    manifest_cmd = sub.add_parser('generate-manifest')
    manifest_cmd.add_argument('--metadata', type=Path, nargs='+', required=True)
    manifest_cmd.add_argument('--version', required=True)
    manifest_cmd.add_argument('--min-app-version', required=True)
    manifest_cmd.add_argument('--base-url', required=True)
    manifest_cmd.add_argument('--mirror-url', default='')
    manifest_cmd.add_argument('--probe-mirror', action='store_true')
    manifest_cmd.add_argument('--output', type=Path, required=True)

    build_cmd = sub.add_parser('build-from-lock')
    build_cmd.add_argument('--lockfile', type=Path, default=Path('resources/ocr-onnx/ocr-onnx-lock.json'))
    build_cmd.add_argument('--output', type=Path, required=True)
    build_cmd.add_argument('--licenses', type=Path, default=Path('resources/ocr-onnx/licenses'))
    build_cmd.add_argument('--cache-dir', type=Path)
    build_cmd.add_argument('--primary-base-url', default=DEFAULT_RELEASE_BASE_URL)
    build_cmd.add_argument('--mirror-url', default='')
    build_cmd.add_argument('--no-probe-mirror', action='store_true')
    build_cmd.add_argument('--manifest-version', default='1.0.0')
    build_cmd.add_argument('--platforms')
    build_cmd.add_argument('--packs')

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
    elif args.command == 'generate-manifest':
        runtimes: list[dict] = []
        packs: list[dict] = []
        for meta_path in args.metadata:
            entry = json.loads(meta_path.read_text(encoding='utf-8'))
            (packs if entry.get('platform') == 'any' else runtimes).append(entry)
        expected_files = [entry['file'] for entry in (*runtimes, *packs)]
        base_urls = resolve_base_urls(
            args.base_url,
            mirror_url=args.mirror_url,
            expected_files=expected_files,
            probe=probe_mirror_detail if args.probe_mirror else None,
        )
        manifest = generate_manifest(
            runtimes=runtimes,
            packs=packs,
            version=args.version,
            min_app_version=args.min_app_version,
            base_urls=base_urls,
            output_path=args.output,
        )
        print(json.dumps(manifest, indent=2))
    elif args.command == 'verify-release-compat':
        manifest = json.loads(args.manifest.read_text(encoding='utf-8'))
        existing_data = json.loads(args.existing_json.read_text(encoding='utf-8'))
        assets = existing_data.get('assets', existing_data) if isinstance(existing_data, dict) else existing_data
        unverified = verify_release_compatibility(manifest, assets)
        for name in unverified:
            print(name)
    elif args.command == 'verify-sidecar':
        manifest = json.loads(args.manifest.read_text(encoding='utf-8'))
        entry = next(
            (e for e in (*manifest.get('runtimes', []), *manifest.get('packs', [])) if e['file'] == args.archive_name),
            None,
        )
        if entry is None:
            raise ValueError(f'Archive not found in manifest: {args.archive_name}')
        verify_sidecar_content(args.sidecar, entry['file'], entry['sha256'])
    elif args.command == 'replace-manifest':
        print(replace_manifest_asset(args.tag, args.repo, args.manifest))
    elif args.command == 'build-from-lock':
        platforms = tuple(p.strip() for p in args.platforms.split(',') if p.strip()) if args.platforms else None
        pack_ids = tuple(p.strip() for p in args.packs.split(',') if p.strip()) if args.packs else None
        manifest = build_from_lock(
            lockfile_path=args.lockfile,
            output_dir=args.output,
            license_dir=args.licenses,
            primary_base_url=args.primary_base_url,
            mirror_url=args.mirror_url,
            probe_mirror=not args.no_probe_mirror,
            cache_dir=args.cache_dir,
            manifest_version=args.manifest_version,
            platforms=platforms,
            pack_ids=pack_ids,
        )
        print(json.dumps(manifest, indent=2))
    elif args.command == 'validate':
        if args.lockfile:
            load_lockfile(args.lockfile)
        if args.manifest:
            validate_manifest(json.loads(args.manifest.read_text(encoding='utf-8')))
        print('OK')


if __name__ == '__main__':
    main()
