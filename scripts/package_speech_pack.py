"""Create an immutable, deterministic speech ZIP and its SHA-256 sidecar."""
import argparse
import hashlib
import json
from pathlib import Path
import stat
import zipfile


def digest(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def package(source, output, os_name, arch):
    source, output = Path(source), Path(output)
    inventory = json.loads((source / 'inventory.json').read_text(encoding='utf-8'))
    if os_name == 'windows':
        from prepare_speech import INVENTORY, ENCODER
        if digest(source / 'inventory.json') != INVENTORY or digest(source / 'opusenc.dll') != ENCODER:
            raise ValueError('Windows speech inventory or encoder mismatch')
        inventory = {name: checksum for name, checksum in inventory.items()
                     if name.startswith(('runtime/', 'assets/', 'docs/evidence/issue-14/supertonic-licenses/'))}
    for name, checksum in inventory.items():
        path = source / name
        if path.is_symlink() or not path.is_file() or digest(path) != checksum:
            raise ValueError(f'Speech inventory mismatch: {name}')
    output.mkdir(parents=True, exist_ok=True)
    archive = output / f'Lexique-speech-{os_name}-{arch}-v1.zip'
    sidecar = archive.with_suffix('.zip.sha256')
    if archive.exists() or sidecar.exists():
        raise FileExistsError(f'Preserving existing speech pack: {archive}')
    with zipfile.ZipFile(archive, 'x', zipfile.ZIP_DEFLATED, compresslevel=9) as zipped:
        for path in sorted(source.rglob('*')):
            if path.is_symlink():
                raise ValueError(f'Speech links must be materialized before packaging: {path}')
            if not path.is_file():
                continue
            info = zipfile.ZipInfo('speech/' + path.relative_to(source).as_posix(), (2026, 1, 1, 0, 0, 0))
            info.create_system = 3
            mode = 0o755 if path.stat().st_mode & stat.S_IXUSR else 0o644
            info.external_attr = (stat.S_IFREG | mode) << 16
            info.compress_type = zipfile.ZIP_DEFLATED
            zipped.writestr(info, path.read_bytes(), compresslevel=9)
    checksum = digest(archive)
    sidecar.write_text(f'{checksum}  {archive.name}\n', encoding='utf-8')
    return {'file': archive.name, 'sha256': checksum, 'bytes': archive.stat().st_size, 'platform': os_name, 'arch': arch, 'version': 1}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('--os', required=True, choices=['windows', 'macos'])
    parser.add_argument('--arch', required=True, choices=['x64', 'arm64'])
    args = parser.parse_args()
    report = package(args.source, args.output, args.os, args.arch)
    (args.output / f'speech-assets-{args.os}-{args.arch}.json').write_text(json.dumps(report, indent=2)+'\n', encoding='utf-8')
    print(json.dumps(report, indent=2))
