"""Build an unsigned Tauri app and a Lite or Full DMG on a native Mac runner."""
import argparse
import json
from pathlib import Path
import platform
import plistlib
import shutil
import subprocess
from package_speech_pack import digest
from cargo_output import cargo_output
from core_pilot import ARCHIVED_MATERIALS, RUNTIME_INPUTS

ROOT = Path(__file__).resolve().parent.parent


def package(output, arch, variant, speech, profile='release', target_directory=None):
    if platform.system() != 'Darwin':
        raise ValueError('DMG creation requires macOS')
    if (variant == 'full') != (speech is not None):
        raise ValueError('Full requires a verified speech directory; Lite excludes speech')
    if output.exists():
        raise FileExistsError(f'Preserving existing DMG output: {output}')
    target = {'arm64': 'aarch64-apple-darwin', 'x64': 'x86_64-apple-darwin'}[arch]
    final = cargo_output(ROOT, target, profile, target_directory)
    output.mkdir(parents=True)
    config = json.loads((ROOT / 'apps/desktop/src-tauri/tauri.conf.json').read_text())
    resources = config['bundle']['resources']
    resources.update({'../../../resources/tesseract-fra/licenses/': 'ocr-notices/licenses/',
                      '../../../resources/tesseract-fra/README.md': 'ocr-notices/README.md',
                      '../../../resources/mdictlib-0.2.8/': 'mdx-notices/', '../../../LICENSE': 'LICENSE'})
    if speech:
        inventory = json.loads((speech / 'inventory.json').read_text())
        for name, checksum in inventory.items():
            if digest(speech / name) != checksum:
                raise ValueError(f'Speech inventory mismatch: {name}')
        resources[str(speech.resolve()) + '/'] = 'speech/'
    resources = {str((ROOT / 'apps/desktop/src-tauri' / source).resolve()) + ('/' if source.endswith('/') else ''): destination
                 for source, destination in resources.items()}
    override = output / 'tauri-bundle.json'
    override.write_text(json.dumps({'bundle': {'active': True, 'resources': resources}}))
    subprocess.run(['pnpm', 'desktop:build', '--target', target, '--bundles', 'app', '--config', str(override.resolve()),
                    '--profile', profile, '--target-dir', str(final.parents[1])], cwd=ROOT, check=True)
    application = final / 'bundle/macos/Lexique.app'
    info = plistlib.loads((application / 'Contents/Info.plist').read_bytes())
    executable = application / 'Contents/MacOS' / info['CFBundleExecutable']
    if not executable.is_file():
        raise FileNotFoundError(f'App is missing its executable: {executable}')
    subprocess.run(['lipo', '-verify_arch', 'arm64' if arch == 'arm64' else 'x86_64', str(executable)], check=True)
    content = application / 'Contents/Resources'
    if (content / 'speech').exists() != (variant == 'full'):
        raise ValueError('App speech resources do not match the selected variant')
    for name in ['dictionary', 'conjugation', 'frequency', 'ocr-notices', 'mdx-notices', 'backup-notices', 'LICENSE']:
        if not (content / name).exists():
            raise ValueError(f'App is missing required resources: {name}')
    if not (content / 'dictionary/core-pilot-79/core.sqlite3').is_file():
        raise ValueError('App is missing the reviewed core dictionary')
    core = content / 'dictionary/core-pilot-79'
    for name in RUNTIME_INPUTS:
        if not (core / name).is_file():
            raise ValueError(f'App is missing core material: {name}')
    if any((core / name).exists() for name in (*ARCHIVED_MATERIALS, 'coverage.json', 'core_pilot.py', 'source-evidence.zip')):
        raise ValueError('App contains source or review evidence')
    dictionary = content / 'dictionary'
    if {path.name for path in dictionary.iterdir()} != {'core-pilot-79'}:
        raise ValueError('App dictionary resources must contain only the reviewed core dictionary')
    if (content / 'conjugation/freedict-fra-eng-0.4.1').exists():
        raise ValueError('App contains a retired FreeDict resource')
    image = output / 'image'
    image.mkdir()
    shutil.copytree(application, image / 'Lexique.app', symlinks=True)
    (image / 'Applications').symlink_to('/Applications', target_is_directory=True)
    archive = output / f'Lexique-{config["version"]}-macos-{arch}-{variant}.dmg'
    subprocess.run(['hdiutil', 'create', '-volname', 'Lexique', '-srcfolder', str(image), '-ov', '-format', 'UDZO', str(archive)], check=True)
    archive.with_suffix('.dmg.sha256').write_text(f'{digest(archive)}  {archive.name}\n')
    print(archive)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path)
    parser.add_argument('--arch', required=True, choices=['arm64', 'x64'])
    parser.add_argument('--variant', required=True, choices=['lite', 'full'])
    parser.add_argument('--speech', type=Path)
    parser.add_argument('--profile', default='release')
    parser.add_argument('--target-dir', type=Path)
    args = parser.parse_args()
    package(args.output.resolve(), args.arch, args.variant, args.speech, args.profile, args.target_dir)
