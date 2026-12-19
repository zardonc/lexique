"""Validate, reuse and publish pre-release artifacts while preserving existing archives."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parent.parent
REPOSITORY = 'zardonc/lexique'


def release_assets(tag):
    result = subprocess.run(['gh', 'release', 'view', tag, '--repo', REPOSITORY, '--json', 'assets'],
                            capture_output=True, text=True)
    if result.returncode:
        if 'HTTP 404' in result.stderr or 'release not found' in result.stderr.lower():
            return None
        raise RuntimeError(f'Release lookup failed: {result.stderr}')
    return json.loads(result.stdout)['assets']


def reuse(directory, tag):
    directory.mkdir(parents=True, exist_ok=True)
    for artifact in sorted(directory.rglob('Lexique-*')):
        if artifact.is_file() and artifact.parent != directory:
            destination = directory / artifact.name
            if destination.exists():
                raise FileExistsError(f'Preserving existing release artifact: {destination}')
            artifact.rename(destination)
    for release_tag in [tag, 'speech-assets-v1']:
        for asset in release_assets(release_tag) or []:
            name = asset['name']
            if name.startswith('Lexique-') and name.endswith(('.zip', '.dmg', '.sha256')):
                subprocess.check_call(['gh', 'release', 'download', release_tag, '--repo', REPOSITORY,
                                       '--pattern', name, '--dir', str(directory), '--clobber'])


def publish(directory, tag, notes, draft, prerelease=True):
    speech = tag == 'speech-assets-v1'
    files = sorted(path for path in directory.glob('Lexique-*')
                   if path.is_file() and path.name.endswith(('.zip', '.dmg', '.sha256'))
                   and path.name.startswith('Lexique-speech-') == speech)
    assets = release_assets(tag)
    names = {asset['name'] for asset in assets or []}
    manifest = directory / 'speech-assets-manifest.json'
    update_manifest = False
    if speech:
        current = json.loads(manifest.read_text())
        if manifest.name in names:
            previous = json.loads(subprocess.check_output(['gh', 'release', 'download', tag, '--repo', REPOSITORY,
                                                          '--pattern', manifest.name, '--output', '-'], text=True))
            entries = {item['file']: item for item in current['assets']}
            for item in previous['assets']:
                if entries.get(item['file']) != item:
                    raise ValueError(f'Published speech assets are immutable: {item["file"]}')
            update_manifest = previous != current
        else:
            files.append(manifest)
    if assets is None:
        command = ['gh', 'release', 'create', tag, '--repo', REPOSITORY, '--target', os.environ['GITHUB_SHA'],
                   '--title', f'Lexique {tag}', '--notes-file', str(notes)]
        if prerelease:
            command.append('--prerelease')
        elif not draft:
            command.append('--latest')
        if draft:
            command.append('--draft')
        subprocess.check_call(command + list(map(str, files)))
    else:
        missing = [str(path) for path in files if path.name not in names]
        if missing:
            subprocess.check_call(['gh', 'release', 'upload', tag, '--repo', REPOSITORY, *missing])
        if update_manifest:
            subprocess.check_call(['gh', 'release', 'upload', tag, '--repo', REPOSITORY, str(manifest), '--clobber'])
        edit_command = ['gh', 'release', 'edit', tag, '--repo', REPOSITORY, '--notes-file', str(notes)]
        if not speech and not draft and not prerelease:
            edit_command.extend(['--draft=false', '--prerelease=false', '--latest'])
        subprocess.check_call(edit_command)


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
    parser.add_argument('--action', choices=['validate', 'reuse', 'publish'], default='validate')
    parser.add_argument('--notes', type=Path)
    parser.add_argument('--draft', action='store_true')
    parser.add_argument('--prerelease', action=argparse.BooleanOptionalAction, default=True)
    args = parser.parse_args()
    if args.action == 'reuse':
        reuse(args.directory, args.tag)
    elif args.action == 'publish':
        if args.notes is None:
            parser.error('--notes is required for publication')
        publish(args.directory, args.tag, args.notes, args.draft, prerelease=args.prerelease)
    else:
        validate(args.directory, args.tag)
