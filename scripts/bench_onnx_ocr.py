"""Optional offline benchmark runner for Lexique's pure-Rust ONNX PP-OCR engine.

Records cold/warm latency and character accuracy on local French / CN-EN fixtures
using locally installed ONNX Runtime and RapidOCR / PaddleOCR model packs.
"""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import statistics
import subprocess
import sys

BENCH_PREFIX = 'LEXIQUE_ONNX_BENCH_JSON='
REPO_ROOT = Path(__file__).resolve().parent.parent


def levenshtein_distance(a: str, b: str) -> int:
    if a == b:
        return 0
    if not a:
        return len(b)
    if not b:
        return len(a)
    prev = list(range(len(b) + 1))
    for i, ca in enumerate(a, start=1):
        curr = [i]
        for j, cb in enumerate(b, start=1):
            cost = 0 if ca == cb else 1
            curr.append(min(curr[j - 1] + 1, prev[j] + 1, prev[j - 1] + cost))
        prev = curr
    return prev[-1]


def character_accuracy(expected: str, actual: str) -> float:
    norm_exp = ' '.join(expected.split())
    norm_act = ' '.join(actual.split())
    if not norm_exp and not norm_act:
        return 1.0
    denom = max(len(norm_exp), len(norm_act), 1)
    dist = levenshtein_distance(norm_exp, norm_act)
    return max(0.0, 1.0 - dist / denom)


def parse_bench_output(stdout: str) -> dict:
    for line in stdout.splitlines():
        if line.startswith(BENCH_PREFIX):
            return json.loads(line[len(BENCH_PREFIX):])
    raise RuntimeError('Benchmark output did not contain LEXIQUE_ONNX_BENCH_JSON payload')


def summarize_result(raw: dict, expected: str | None = None) -> dict:
    warm = [int(v) for v in raw.get('warm_ms', [])]
    summary = {
        'pack_dir': str(raw['pack_dir']),
        'image_path': str(raw['image_path']),
        'threads': int(raw['threads']),
        'cold_ms': int(raw['cold_ms']),
        'warm_min_ms': min(warm) if warm else None,
        'warm_avg_ms': round(statistics.mean(warm), 1) if warm else None,
        'warm_max_ms': max(warm) if warm else None,
        'confidence': raw.get('confidence'),
        'text': raw.get('text', ''),
    }
    if expected is not None:
        summary['expected'] = expected
        summary['char_accuracy'] = round(character_accuracy(expected, summary['text']) * 100.0, 2)
    return summary


def run_benchmark(
    runtime_path: Path,
    pack_dir: Path,
    image_path: Path,
    *,
    expected: str | None = None,
    threads: int = 0,
    warm_runs: int = 3,
    cargo_bin: str = 'cargo',
) -> dict:
    env = os.environ.copy()
    env['LEXIQUE_BENCH_RUNTIME'] = str(runtime_path.resolve())
    env['LEXIQUE_BENCH_PACK'] = str(pack_dir.resolve())
    env['LEXIQUE_BENCH_IMAGE'] = str(image_path.resolve())
    env['LEXIQUE_BENCH_THREADS'] = str(threads)
    env['LEXIQUE_BENCH_RUNS'] = str(max(1, warm_runs))

    cmd = [
        cargo_bin,
        'test',
        '--locked',
        '--release',
        '-p',
        'lexique-desktop',
        '--lib',
        '--',
        'ocr::onnx_local::tests::offline_model_benchmark',
        '--ignored',
        '--exact',
        '--nocapture',
    ]
    proc = subprocess.run(
        cmd,
        cwd=REPO_ROOT,
        env=env,
        text=True,
        encoding='utf-8',
        capture_output=True,
        check=False,
    )
    if proc.returncode != 0:
        raise RuntimeError(
            f'ONNX OCR benchmark failed (exit {proc.returncode}):\n{proc.stdout}\n{proc.stderr}'
        )
    raw = parse_bench_output(proc.stdout)
    return summarize_result(raw, expected=expected)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description='Offline ONNX PP-OCR latency & accuracy benchmark')
    parser.add_argument('--runtime', required=True, type=Path, help='Path to onnxruntime.dll / libonnxruntime.dylib')
    parser.add_argument('--pack', required=True, type=Path, help='Path to installed ONNX model pack directory')
    parser.add_argument('--image', required=True, type=Path, help='Path to PNG/JPEG test image')
    parser.add_argument('--expected', type=str, default=None, help='Expected UTF-8 ground-truth text')
    parser.add_argument('--threads', type=int, default=0, help='CPU threads (0 = default half cores, max 4)')
    parser.add_argument('--runs', type=int, default=3, help='Warm benchmark iterations')
    parser.add_argument('--output', type=Path, default=None, help='Optional path to write JSON report')
    args = parser.parse_args(argv)

    result = run_benchmark(
        args.runtime,
        args.pack,
        args.image,
        expected=args.expected,
        threads=args.threads,
        warm_runs=args.runs,
    )
    formatted = json.dumps(result, ensure_ascii=False, indent=2)
    print(formatted)
    if args.output is not None:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(formatted + '\n', encoding='utf-8')
    return 0


if __name__ == '__main__':
    sys.exit(main())
