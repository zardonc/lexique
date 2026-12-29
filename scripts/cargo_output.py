"""Resolve desktop final artifacts through the shared Cargo metadata entrypoint."""

import json
from pathlib import Path
import subprocess


def cargo_output(root: Path, target: str | None, profile: str, target_directory: Path | None = None):
    command = ['node', str(Path(__file__).with_name('cargo-output.mjs')), '--profile', profile]
    if target:
        command += ['--target', target]
    if target_directory is not None:
        command += ['--target-dir', str(target_directory)]
    result = subprocess.run(command, cwd=root, capture_output=True, text=True, encoding='utf-8')
    if result.returncode:
        raise ValueError(f'Cannot resolve Cargo final artifacts: {result.stderr.strip()}')
    return Path(json.loads(result.stdout)['directory'])
