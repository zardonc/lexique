"""Validate complete pre-release artifacts and extract the matching changelog."""
import argparse
import hashlib
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parent.parent


def validate(directory, tag):
    version = json.loads((ROOT / 'package.json').read_text())['version']
    if tag != f'v{version}':
        raise ValueError('Release tag must match the application version')
    assets = []
    for os_name, arch, extension in [('windows', 'x64', 'zip'), ('macos', 'arm64', 'dmg'), ('macos', 'x64', 'dmg')]:
        for variant in ['lite', 'full', 'speech']:
            name = f'Lexique-speech-{os_name}-{arch}-v1.zip' if variant == 'speech' else f'Lexique-{version}-{os_name}-{arch}-{variant}.{extension}'
            path = directory / name
            with path.open('rb') as stream:
                checksum = hashlib.file_digest(stream, 'sha256').hexdigest()
            if path.with_suffix(path.suffix + '.sha256').read_text().strip() != f'{checksum}  {name}':
                raise ValueError(f'Artifact checksum mismatch: {name}')
            if variant == 'speech':
                assets.append({'file': name, 'sha256': checksum, 'bytes': path.stat().st_size, 'platform': os_name, 'arch': arch, 'version': 1})
    changelog = (ROOT / 'CHANGELOG.md').read_text(encoding='utf-8')
    match = re.search(rf'^## [^\n]*{re.escape(version)}[^\n]*\n(.*?)(?=^## |\Z)', changelog, re.M | re.S)
    if not match:
        raise ValueError('Matching version release notes are missing')
    (directory / 'release-notes.md').write_text(match.group(1).strip() + '\n', encoding='utf-8')
    (directory / 'speech-assets-manifest.json').write_text(json.dumps({'version': 1, 'assets': assets}, indent=2) + '\n')
    return assets


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--tag', required=True)
    args = parser.parse_args()
    validate(args.directory, args.tag)
