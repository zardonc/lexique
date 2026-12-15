import unittest

import bench_onnx_ocr


class BenchOnnxOcrTests(unittest.TestCase):
    def test_character_accuracy_handles_french_accents_and_cjk(self) -> None:
        self.assertEqual(
            bench_onnx_ocr.character_accuracy('Où est le café ?', 'Où est le café ?'),
            1.0,
        )
        self.assertEqual(
            bench_onnx_ocr.character_accuracy('你好，世界', '你好，世界'),
            1.0,
        )
        partial = bench_onnx_ocr.character_accuracy('Où est le café ?', 'Ou est le cafe ?')
        self.assertGreater(partial, 0.8)
        self.assertLess(partial, 1.0)

    def test_parse_and_summarize_benchmark_json(self) -> None:
        stdout = (
            'running 1 test\n'
            'LEXIQUE_ONNX_BENCH_JSON={"pack_dir":"packs/latin","image_path":"ocr-french.png",'
            '"threads":4,"cold_ms":320,"warm_ms":[120,115,125],"text":"Où est le café ?",'
            '"confidence":98.5}\n'
            'test result: ok.\n'
        )
        raw = bench_onnx_ocr.parse_bench_output(stdout)
        summary = bench_onnx_ocr.summarize_result(raw, expected='Où est le café ?')
        self.assertEqual(summary['cold_ms'], 320)
        self.assertEqual(summary['warm_min_ms'], 115)
        self.assertEqual(summary['warm_avg_ms'], 120.0)
        self.assertEqual(summary['warm_max_ms'], 125)
        self.assertEqual(summary['char_accuracy'], 100.0)


if __name__ == '__main__':
    unittest.main()
