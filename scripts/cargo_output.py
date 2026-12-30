"""Resolve Cargo final artifacts and the selected desktop target and profile."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import tomllib


def configured_target(root: Path):
    home = Path(os.environ.get('CARGO_HOME') or Path.home() / '.cargo').resolve()
    directories = [parent / '.cargo' for parent in reversed([root, *root.parents])]
    if home not in directories:
        directories.insert(0, home)
    target = None
    for directory in directories:
        config = directory / 'config'
        if not config.is_file():
            config = directory / 'config.toml'
        if not config.is_file():
            continue
        with config.open('rb') as source:
            value = tomllib.load(source).get('build', {}).get('target')
        if value is not None:
            target = target + value if isinstance(target, list) and isinstance(value, list) else value
    if isinstance(target, list):
        if len(target) != 1:
            raise ValueError('Desktop builds require one Cargo target; pass an explicit --target')
        target = target[0]
    return target


def resolve_output(root: Path, target: str | None, profile: str, target_directory: Path | None = None):
    if profile in ('test', 'bench'):
        raise ValueError(f'Tauri does not support desktop profile {profile}; use dev, release or a custom application profile')
    environment = os.environ.copy()
    if target_directory is not None:
        environment['CARGO_TARGET_DIR'] = str((root / target_directory).resolve())
    result = subprocess.run(['cargo', 'metadata', '--no-deps', '--format-version', '1', '--locked', '--offline'],
                            cwd=root, env=environment, capture_output=True, text=True, encoding='utf-8')
    if result.returncode:
        raise ValueError(f'Cargo metadata failed: {result.stderr.strip()}')
    final = json.loads(result.stdout).get('target_directory')
    if not isinstance(final, str) or not final:
        raise ValueError('Cargo metadata omitted target_directory')
    if target is None:
        target = environment.get('CARGO_BUILD_TARGET')
    if target is None:
        target = configured_target(root.resolve())
    directory = Path(final) / (target or '') / ('debug' if profile == 'dev' else profile)
    return {'targetDirectory': final, 'target': target, 'profile': profile, 'directory': str(directory)}


def cargo_output(root: Path, target: str | None, profile: str, target_directory: Path | None = None):
    return Path(resolve_output(root, target, profile, target_directory)['directory'])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--target')
    parser.add_argument('--profile', default='release')
    parser.add_argument('--target-dir', type=Path)
    args = parser.parse_args()
    try:
        print(json.dumps(resolve_output(Path.cwd(), args.target, args.profile, args.target_dir)))
    except (ValueError, OSError) as error:
        parser.exit(1, f'{error}\n')
