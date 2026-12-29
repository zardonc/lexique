"""Exercise Cargo's public cache through independent temporary workspaces."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time


ROOT = Path(__file__).resolve().parent.parent


def command(args, cwd, environment):
    result = subprocess.run(args, cwd=cwd, env=environment, capture_output=True, text=True)
    if result.returncode:
        raise RuntimeError(f'{args} failed ({result.returncode}):\n{result.stderr}')
    return result.stdout


def workspace(parent, name, version='0.2.16', features=('arch',), package=None):
    directory = parent / name
    (directory / 'src').mkdir(parents=True)
    (directory / 'Cargo.toml').write_text(
        f'[workspace]\n[package]\nname = "{package or name}"\nversion = "0.1.0"\n'
        'edition = "2024"\n[[bin]]\nname = "cache-probe"\npath = "src/main.rs"\n[dependencies]\n'
        f'libm = {{ version = "={version}", default-features = false, '
        f'features = {json.dumps(features)} }}\n', encoding='utf-8')
    (directory / 'src/main.rs').write_text(
        'use libm as _;\nfn main() {\n'
        f'    println!("{name}");\n}}\n', encoding='utf-8')
    (directory / 'build.rs').write_text(
        'fn main() {\n'
        '    println!("cargo:rerun-if-env-changed=CACHE_PROBE_DELAY_MS");\n'
        '    if let Ok(delay) = std::env::var("CACHE_PROBE_DELAY_MS") {\n'
        '        println!("cargo:warning=cache-probe-lock-held");\n'
        '        std::thread::sleep(std::time::Duration::from_millis(delay.parse().unwrap()));\n'
        '    }\n}\n', encoding='utf-8')
    return directory


def build(cargo, directory, output, environment, name, options=()):
    if not (directory / 'Cargo.lock').is_file():
        command([cargo, 'generate-lockfile'], directory, environment)
    args = [cargo, 'build', '--locked', '--message-format=json', *options]
    started = time.perf_counter()
    result = subprocess.run(args, cwd=directory, env=environment, capture_output=True, text=True)
    seconds = time.perf_counter() - started
    (output / f'{name}.jsonl').write_text(result.stdout, encoding='utf-8')
    (output / f'{name}.log').write_text(result.stderr, encoding='utf-8')
    if result.returncode:
        raise RuntimeError(f'{name} failed ({result.returncode}); see {output / f"{name}.log"}')
    artifacts = [event for line in result.stdout.splitlines()
                 if (event := json.loads(line)).get('reason') == 'compiler-artifact']
    dependencies = [event for event in artifacts
                    if event['target']['name'] == 'libm'
                    and 'lib' in event['target']['kind']]
    executable = next(event['executable'] for event in artifacts
                      if event['target']['name'] == 'cache-probe' and event['executable'])
    record = {
        'name': name, 'command': args, 'workspace': str(directory), 'seconds': seconds,
        'dependencies': [{'package': event['package_id'], 'fresh': event['fresh'],
                          'filenames': event['filenames']} for event in dependencies],
        'executable': executable,
        'waited': 'Blocking waiting for file lock on build directory' in result.stderr,
        'environment': {key: environment.get(key) for key in
                        ('CARGO_BUILD_BUILD_DIR', 'CARGO_TARGET_DIR', 'RUSTFLAGS', 'RUSTC')},
    }
    if not dependencies:
        raise AssertionError(f'{name}: no shared dependency artifacts reported')
    if '--target' not in options:
        actual = command([executable], directory, environment).strip()
        record['program_output'] = actual
    return record


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output-dir', type=Path, default=ROOT / 'target/cache-probes')
    parser.add_argument('--alternate-toolchain', help='Installed stable toolchain for the miss comparison')
    args = parser.parse_args()
    environment = os.environ.copy()
    cargo = command(['rustup', 'which', 'cargo'], ROOT, environment).strip()
    environment['PATH'] = str(Path(cargo).parent) + os.pathsep + environment['PATH']
    metadata = json.loads(command([cargo, 'metadata', '--no-deps', '--format-version', '1'], ROOT, environment))
    cache = Path(metadata['build_directory']).resolve()
    if cache == Path(metadata['target_directory']).resolve() or cache.is_relative_to(ROOT):
        raise AssertionError('Enable a project-external build.build-dir before running the cache probe')
    args.output_dir.mkdir(parents=True, exist_ok=True)
    output = Path(tempfile.mkdtemp(prefix='run-', dir=args.output_dir.resolve()))
    probe_cache = cache / 'probes' / output.name
    report = {
        'cargo': command([cargo, '--version'], ROOT, environment).strip(),
        'rustc': command([environment.get('RUSTC', 'rustc'), '-vV'], ROOT, environment).strip(),
        'source_commit': command(['git', 'rev-parse', 'HEAD'], ROOT, environment).strip(),
        'build_directory': str(cache), 'target_directory': metadata['target_directory'],
        'probe_build_directory': str(probe_cache),
        'records': [], 'status': 'failed',
    }
    environment['CARGO_BUILD_BUILD_DIR'] = str(probe_cache)
    environment.pop('CARGO_TARGET_DIR', None)
    environment.pop('CARGO_BUILD_TARGET', None)
    environment.pop('RUSTFLAGS', None)
    environment.pop('CARGO_ENCODED_RUSTFLAGS', None)
    workspaces = output / 'workspaces'

    def run(name, directory, options=(), env=environment, executable=cargo):
        record = build(executable, directory, output, env, name, options)
        report['records'].append(record)
        if 'program_output' in record and record['program_output'] != directory.name:
            raise AssertionError(f'{name}: expected {directory.name}, got {record["program_output"]}')
        return record

    def require_fresh(record, fresh):
        if any(dependency['fresh'] != fresh for dependency in record['dependencies']):
            raise AssertionError(f'{record["name"]}: expected dependency fresh={fresh}')

    try:
        first = workspace(workspaces, 'project-a')
        second = workspace(workspaces, 'project-b')
        require_fresh(run('first', first), False)
        require_fresh(run('second-workspace', second), True)
        require_fresh(run('warm', second), True)
        for directory in (first, second):
            executable = directory / 'target/debug' / ('cache-probe.exe' if os.name == 'nt' else 'cache-probe')
            if command([str(executable)], directory, environment).strip() != directory.name:
                raise AssertionError('Same-name final artifacts were overwritten')
        require_fresh(run('features', workspace(workspaces, 'features', features=('arch', 'force-soft-floats'))), False)
        require_fresh(run('dependency-version', workspace(workspaces, 'version', version='0.2.15')), False)
        require_fresh(run('profile', workspace(workspaces, 'release'), ('--release',)), False)
        require_fresh(run('target', workspace(workspaces, 'wasm'), ('--target', 'wasm32-unknown-unknown')), False)
        flags = {**environment, 'RUSTFLAGS': '-Cdebuginfo=1'}
        require_fresh(run('rustflags', workspace(workspaces, 'flags'), env=flags), False)
        if args.alternate_toolchain:
            alternate = command(['rustup', 'which', '--toolchain', args.alternate_toolchain, 'cargo'], ROOT, environment).strip()
            rustc = command(['rustup', 'which', '--toolchain', args.alternate_toolchain, 'rustc'], ROOT, environment).strip()
            alternate_env = {**environment, 'RUSTC': rustc,
                             'PATH': str(Path(alternate).parent) + os.pathsep + environment['PATH']}
            report['alternate_cargo'] = command([alternate, '--version'], ROOT, alternate_env).strip()
            report['alternate_rustc'] = command([rustc, '-vV'], ROOT, alternate_env).strip()
            require_fresh(run('toolchain', workspace(workspaces, 'toolchain'), env=alternate_env, executable=alternate), False)
        else:
            report['toolchain_comparison'] = 'not run; pass --alternate-toolchain with an installed stable toolchain'
        matching = build(cargo, first, output, environment, 'matching-conditions-before-parallel')
        report['records'].append(matching)
        report['same_name_warm_artifacts_correct'] = matching['program_output'] == first.name
        parallel = [workspace(workspaces, name) for name in ('parallel-a', 'parallel-b')]
        parallel_env = {**environment, 'CACHE_PROBE_DELAY_MS': '4000'}
        for directory in parallel:
            command([cargo, 'generate-lockfile'], directory, parallel_env)
        with ThreadPoolExecutor(max_workers=2) as pool:
            futures = [pool.submit(build, cargo, directory, output, parallel_env, directory.name)
                       for directory in parallel]
            records = [future.result() for future in futures]
        report['records'].extend(records)
        if not any(record['waited'] for record in records):
            raise AssertionError('Parallel samples did not observe Cargo build-directory lock contention')
        for record in records:
            require_fresh(record, True)
        report['parallel_artifacts_correct'] = all(record['program_output'] == Path(record['workspace']).name
                                                   for record in records)
        identical = [workspace(workspaces, name, package='identical-package')
                     for name in ('identical-a', 'identical-b')]
        identity_records = [build(cargo, directory, output, environment, directory.name)
                            for directory in identical]
        report['records'].extend(identity_records)
        report['identical_package_identity'] = {
            'correct': all(record['program_output'] == Path(record['workspace']).name
                           for record in identity_records),
            'fallback': 'Use a separate build directory when independent workspaces share package identities.',
        }
        isolated = [workspace(workspaces, name, package='isolated-identical-package')
                    for name in ('isolated-a', 'isolated-b')]
        for directory in isolated:
            isolated_env = {**environment, 'CARGO_BUILD_BUILD_DIR': str(probe_cache / directory.name)}
            require_fresh(run(directory.name, directory, env=isolated_env), False)
        for directory in isolated:
            isolated_env = {**environment, 'CARGO_BUILD_BUILD_DIR': str(probe_cache / directory.name)}
            require_fresh(run(directory.name + '-warm', directory, env=isolated_env), True)
        report['isolated_fallback_correct'] = True
        report['shared_mode'] = ('supported' if report['same_name_warm_artifacts_correct']
                                 and report['parallel_artifacts_correct']
                                 and report['identical_package_identity']['correct'] else 'limited')
        report['status'] = 'passed'
    finally:
        (output / 'report.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
        print(json.dumps({'status': report['status'], 'shared_mode': report.get('shared_mode'),
                          'report': str(output / 'report.json')}, indent=2))


if __name__ == '__main__':
    main()
