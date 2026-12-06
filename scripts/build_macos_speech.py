"""Build a pinned, relocatable macOS CPU speech runtime and synthesize French."""
import argparse
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import tarfile
import urllib.request
from package_speech_pack import digest, package

ROOT = Path(__file__).resolve().parent.parent


def fetch(asset, cache):
    path = cache / asset['name']
    if not path.exists():
        with urllib.request.urlopen(asset['url'], timeout=60) as response, path.open('xb') as target:
            shutil.copyfileobj(response, target)
    if digest(path) != asset['sha256']:
        raise ValueError(f'Download checksum mismatch: {asset["name"]}')
    return path


def unpack(path, target):
    target.mkdir()
    with tarfile.open(path) as archive:
        archive.extractall(target, filter='data')


def materialize_links(root):
    for path in sorted(root.rglob('*')):
        if not path.is_symlink():
            continue
        resolved = path.resolve(strict=True)
        if not resolved.is_relative_to(root.resolve()) or not resolved.is_file():
            raise ValueError(f'Unsafe runtime link: {path}')
        mode = resolved.stat().st_mode
        content = resolved.read_bytes()
        path.unlink()
        path.write_bytes(content)
        path.chmod(mode)


def build(output, arch):
    if platform.system() != 'Darwin' or platform.machine() != {'arm64': 'arm64', 'x64': 'x86_64'}[arch]:
        raise ValueError('Build on a native macOS runner matching the selected architecture')
    if output.exists():
        raise FileExistsError(f'Preserving existing speech build: {output}')
    output.mkdir(parents=True)
    cache = output / 'downloads'
    cache.mkdir()
    lock = json.loads((ROOT / 'scripts/macos-speech-lock.json').read_text())
    standalone = fetch(lock['python'][arch], cache)
    unpack(standalone, output / 'python-unpacked')
    speech = output / 'speech'
    speech.mkdir()
    shutil.move(output / 'python-unpacked/python', speech / 'runtime')
    python = (speech / 'runtime/bin/python3').resolve()
    wheels = [fetch(asset, cache) for asset in lock['wheels'][arch]]
    subprocess.run([str(python), '-I', '-m', 'pip', 'install', '--no-index', '--no-deps', *map(str, wheels)], check=True)
    prefix = (output / 'opus-prefix').resolve()
    environment = {**os.environ, 'CFLAGS': '-O2 -fPIC', 'PKG_CONFIG_PATH': str(prefix / 'lib/pkgconfig')}
    for asset in lock['sources']:
        source = fetch(asset, cache)
        shutil.copyfile(source, speech / asset['name'])
        unpack(source, output / asset['name'].removesuffix('.tar.gz'))
        directory = output / asset['name'].removesuffix('.tar.gz') / asset['name'].removesuffix('.tar.gz')
        flags = ['--disable-shared', '--enable-static', '--with-pic'] if asset['name'].startswith('opus-') else ['--enable-shared', '--disable-static', '--disable-examples']
        subprocess.run(['./configure', f'--prefix={prefix}', *flags], cwd=directory, env=environment, check=True)
        subprocess.run(['make', '-j2'], cwd=directory, env=environment, check=True)
        subprocess.run(['make', 'install'], cwd=directory, env=environment, check=True)
        shutil.copyfile(directory / 'COPYING', speech / (asset['name'] + '.LICENSE'))
    library = speech / 'libopusenc.dylib'
    shutil.copyfile((prefix / 'lib/libopusenc.dylib').resolve(), library)
    subprocess.run(['install_name_tool', '-id', '@rpath/libopusenc.dylib', str(library)], check=True)
    dependencies = subprocess.check_output(['otool', '-L', str(library)], text=True)
    for line in dependencies.splitlines()[2:]:
        if not line.strip().startswith(('/usr/lib/', '/System/Library/')):
            raise ValueError(f'Opus runtime depends on an external library: {line}')
    subprocess.run(['codesign', '--force', '--sign', '-', str(library)], check=True)
    model = fetch(lock['model'], cache)
    unpack(model, output / 'model')
    assets = speech / 'assets'
    assets.mkdir()
    # Read the same fixed model hashes as the application, without importing its runtime dependencies.
    import ast
    tree = ast.parse((ROOT / 'apps/desktop/src-tauri/speech_worker.py').read_text())
    hashes = ast.literal_eval(next(node.value for node in tree.body if isinstance(node, ast.Assign) and any(isinstance(t, ast.Name) and t.id == 'ASSETS' for t in node.targets)))
    for filename, checksum in hashes.values():
        matches = list((output / 'model').rglob(filename))
        if len(matches) != 1 or digest(matches[0]) != checksum:
            raise ValueError(f'Pinned model asset mismatch: {filename}')
        shutil.copyfile(matches[0], assets / filename)
    shutil.copytree(ROOT / 'docs/evidence/issue-14/supertonic-licenses', speech / 'notices')
    shutil.copyfile(ROOT / 'scripts/macos-speech-lock.json', speech / 'source-lock.json')
    materialize_links(speech / 'runtime')
    python = speech / 'runtime/bin/python3'
    worker = ROOT / 'apps/desktop/src-tauri/speech_worker.py'
    audio = subprocess.run([str(python), '-I', str(worker), str(assets), str(library)],
                           input=json.dumps({'text': 'Bonjour, nous apprenons le français ensemble.', 'voice': 'female'}).encode(),
                           stdout=subprocess.PIPE, check=True, timeout=180).stdout
    assert audio.startswith(b'OggS') and b'OpusHead' in audio, 'French smoke test did not produce Ogg Opus'
    (output / 'smoke.opus').write_bytes(audio)
    inventory = {p.relative_to(speech).as_posix(): digest(p) for p in sorted(speech.rglob('*')) if p.is_file()}
    (speech / 'inventory.json').write_text(json.dumps(inventory, indent=2)+'\n')
    report = package(speech, output / 'artifacts', 'macos', arch)
    report['smoke'] = 'French CPU synthesis: Ogg Opus verified'
    (output / 'report.json').write_text(json.dumps(report, indent=2)+'\n')
    print(json.dumps(report, indent=2))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path)
    parser.add_argument('--arch', required=True, choices=['arm64', 'x64'])
    args = parser.parse_args()
    build(args.output.resolve(), args.arch)
