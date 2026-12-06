"""Reuse an immutable speech asset, or report that it has not been published yet."""
import argparse
import json
from pathlib import Path
import urllib.error
import urllib.request
import zipfile
from build_macos_speech import fetch
from package_speech_pack import digest

ROOT = Path(__file__).resolve().parent.parent
WINDOWS_SHA256 = 'f9c73562d83d3c75164ee2ba3fee740931b2309aa2807da585f1d359276c2032'


def prepare(output, os_name, arch, url=None):
    output.mkdir(parents=True, exist_ok=True)
    name = f'Lexique-speech-{os_name}-{arch}-v1.zip'
    base = 'https://github.com/zardonc/lexique/releases/download/speech-assets-v1/'
    if os_name == 'windows':
        checksum = WINDOWS_SHA256
    else:
        try:
            with urllib.request.urlopen(base + 'speech-assets-manifest.json', timeout=30) as stream:
                manifest = json.load(stream)
            checksum = next((item['sha256'] for item in manifest['assets'] if item['file'] == name), None)
            if checksum is None:
                return None
        except urllib.error.HTTPError as error:
            if error.code == 404:
                return None
            raise
    try:
        archive = fetch({'name': name, 'url': url or base + name, 'sha256': checksum}, output)
    except urllib.error.HTTPError as error:
        if error.code == 404 and url is None:
            return None
        raise
    with zipfile.ZipFile(archive) as zipped:
        if zipped.testzip() is not None:
            raise ValueError('Invalid speech archive CRC')
        for entry in zipped.infolist():
            path = Path(entry.filename)
            if '\\' in entry.filename or ':' in entry.filename or path.is_absolute() or '..' in path.parts or path.parts[0] != 'speech' or entry.is_dir():
                raise ValueError(f'Invalid speech archive entry: {entry.filename}')
            if entry.file_size > 400 * 1024 * 1024:
                raise ValueError('Speech archive entry exceeds size limit')
            target = output / path
            target.parent.mkdir(parents=True, exist_ok=True)
            with zipped.open(entry) as source, target.open('xb') as destination:
                import shutil
                shutil.copyfileobj(source, destination)
            if entry.external_attr >> 16 & 0o111:
                target.chmod(0o755)
    archive.with_suffix('.zip.sha256').write_text(f'{checksum}  {name}\n')
    if os_name == 'windows':
        lock = json.loads((ROOT / 'scripts/macos-speech-lock.json').read_text())
        for asset in lock['sources']:
            fetch(asset, output)
    return checksum


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path)
    parser.add_argument('--os', required=True, choices=['windows', 'macos'])
    parser.add_argument('--arch', required=True, choices=['x64', 'arm64'])
    parser.add_argument('--url')
    args = parser.parse_args()
    checksum = prepare(args.output.resolve(), args.os, args.arch, args.url)
    (args.output / 'checksum.txt').write_text(checksum or '')
    print(checksum or 'Speech assets have not been published; build them before creating a Full release')
