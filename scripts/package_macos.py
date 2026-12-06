"""Build an unsigned Tauri app and a Lite or Full DMG on a native Mac runner."""
import argparse
import json
from pathlib import Path
import platform
import shutil
import subprocess
from package_speech_pack import digest

ROOT = Path(__file__).resolve().parent.parent


def package(output, arch, variant, speech):
    if platform.system() != 'Darwin':
        raise ValueError('DMG creation requires macOS')
    if (variant == 'full') != (speech is not None):
        raise ValueError('Full requires a verified speech directory; Lite excludes speech')
    if output.exists():
        raise FileExistsError(f'Preserving existing DMG output: {output}')
    output.mkdir(parents=True)
    config = json.loads((ROOT / 'apps/desktop/src-tauri/tauri.conf.json').read_text())
    resources = config['bundle']['resources']
    resources.update({'../../../resources/tesseract-fra/licenses/': 'ocr-notices/licenses/',
                      '../../../resources/tesseract-fra/README.md': 'ocr-notices/README.md',
                      '../../../resources/mdictlib-0.2.8/': 'mdx-notices/', '../../../LICENSE': 'LICENSE',
                      '../../../scripts/freedict_mdx.py': 'dictionary/freedict-fra-eng-mdx/freedict_mdx.py'})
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
    target = {'arm64': 'aarch64-apple-darwin', 'x64': 'x86_64-apple-darwin'}[arch]
    subprocess.run(['pnpm', 'desktop:build', '--target', target, '--bundles', 'app', '--config', str(override.resolve())], cwd=ROOT, check=True)
    application = ROOT / f'target/{target}/release/bundle/macos/Lexique.app'
    content = application / 'Contents/Resources'
    if (content / 'speech').exists() != (variant == 'full'):
        raise ValueError('App speech resources do not match the selected variant')
    for name in ['dictionary', 'conjugation', 'frequency', 'ocr-notices', 'mdx-notices', 'backup-notices', 'LICENSE']:
        if not (content / name).exists():
            raise ValueError(f'App is missing required resources: {name}')
    if not (content / 'dictionary/core-pilot-79/core.sqlite3').is_file():
        raise ValueError('App is missing the reviewed core dictionary')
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
    args = parser.parse_args()
    package(args.output.resolve(), args.arch, args.variant, args.speech)
