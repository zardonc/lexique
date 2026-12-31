"""Tests for deterministic core content batches and review task dependencies."""
import json
from pathlib import Path
import tempfile
import unittest
import unicodedata

import core_batches

from core_batches import build_manifest, export_batches


def sense(sense_id, row):
    return {
        "frozen_row": row,
        "sense_index": 1,
        "core": {"sense_id": sense_id, "headword": "placeholder"},
        "content": None,
    }


def entry(entry_id, row=1, pending_pos=None):
    item = sense(f"sense-{row}", row)
    item["core"]["headword"] = entry_id
    return {
        "entry_id": entry_id,
        "headword": entry_id,
        "status": "admitted",
        "senses": [item],
        "pending_pos": list(pending_pos or []),
        "level": None,
        "origins": [],
        "lexical_sources": [],
    }


def source(entries, version="v1"):
    return {"source_version": version, "entries": entries}


class CoreBatchManifestTests(unittest.TestCase):
    def test_content_completion_requires_an_example_for_every_sense(self):
        item = entry("abeille")
        second = sense("abeille-second", 1)
        second["sense_index"] = 2
        item["senses"].append(second)
        item["senses"][0]["content"] = {"examples": [
            {"fr": "Une abeille butine une fleur.", "en": "A bee visits a flower.", "zh": "蜜蜂正在采花。"}
        ]}
        with self.assertRaisesRegex(ValueError, "abeille-second.*example"):
            core_batches.validate_content_batch(source([item]), "content-304-0001")
        second["content"] = {"examples": [
            {"fr": "Les abeilles vivent dans une ruche.", "en": "Bees live in a hive.", "zh": "蜜蜂生活在蜂巢里。"}
        ]}
        result = core_batches.validate_content_batch(source([item]), "content-304-0001")
        self.assertEqual((result["senses"], result["examples"]), (2, 2))

    def test_content_completion_rejects_missing_translation_and_pending_pos(self):
        item = entry("abeille")
        example = {"fr": "Une abeille vole.", "en": "A bee is flying.", "zh": "蜜蜂正在飞。"}
        item["senses"][0]["content"] = {"examples": [example]}
        for language in ("fr", "en", "zh"):
            with self.subTest(language=language):
                original = example[language]
                example[language] = " "
                with self.assertRaisesRegex(ValueError, language):
                    core_batches.validate_content_batch(source([item]), "content-304-0001")
                example[language] = original
        item["pending_pos"] = ["VER"]
        with self.assertRaisesRegex(ValueError, "pending"):
            core_batches.validate_content_batch(source([item]), "content-304-0001")

    def test_nfc_equivalent_duplicate_is_rejected(self):
        composed = "côte"
        decomposed = unicodedata.normalize("NFD", composed)
        with self.assertRaisesRegex(ValueError, "NFC|duplicate"):
            build_manifest(source([entry(composed), entry(decomposed, 2)]))

    def test_accent_and_case_are_distinct_and_sorted_by_codepoint(self):
        manifest = build_manifest(source([entry("Côte", 3), entry("côte", 2),
                                          entry("cote", 1)]))
        self.assertEqual(manifest["batches"][0]["entry_ids"], ["Côte", "cote", "côte"])

    def test_scope_is_covered_once_and_entries_never_split(self):
        entries = [entry(f"word-{index:03}", index + 1) for index in range(130)]
        manifest = build_manifest(source(entries))
        grouped = [entry_id for batch in manifest["batches"] for entry_id in batch["entry_ids"]]
        self.assertEqual(grouped, sorted((item["entry_id"] for item in entries)))
        self.assertEqual(len(grouped), len(set(grouped)))
        for batch in manifest["batches"]:
            self.assertLessEqual(batch["work_units"], 64)
            self.assertLessEqual(batch["estimated_utf8_bytes"], 512 * 1024)
            self.assertEqual(batch["entry_count"], len(batch["entry_ids"]))

    def test_frozen_batch_plan_preserves_130_entry_automatic_boundaries(self):
        entries = [entry(f"word-{index:03}", index + 1) for index in range(130)]
        expected_plan = [
            {"batch_id": "content-304-0001",
             "entry_ids": [f"word-{index:03}" for index in range(0, 64)]},
            {"batch_id": "content-304-0002",
             "entry_ids": [f"word-{index:03}" for index in range(64, 128)]},
            {"batch_id": "content-304-0003",
             "entry_ids": ["word-128", "word-129"]},
        ]

        automatic = build_manifest(source(entries, "capture-7"))
        automatic_plan = [{"batch_id": batch["batch_id"], "entry_ids": batch["entry_ids"]}
                          for batch in automatic["batches"]]
        self.assertEqual(automatic_plan, expected_plan)

        frozen_source = source(entries, "capture-7")
        frozen_source["batch_plan"] = expected_plan
        for item in frozen_source["entries"]:
            item["senses"][0]["content"] = {"text": "x" * 6000}
        completed = build_manifest(frozen_source)
        completed_plan = [{"batch_id": batch["batch_id"], "entry_ids": batch["entry_ids"]}
                          for batch in completed["batches"]]
        self.assertEqual(completed_plan, expected_plan)

    def test_invalid_frozen_batch_plans_are_rejected(self):
        entries = [entry(f"word-{index:03}", index + 1) for index in range(3)]
        invalid_plans = (
            [{"batch_id": "content-304-0001", "entry_ids": ["word-000", "word-001"]}],
            [{"batch_id": "content-304-0001",
              "entry_ids": ["word-000", "word-001", "word-001", "word-002"]}],
            [{"batch_id": "content-304-0001",
              "entry_ids": ["word-000", "word-001", "unknown", "word-002"]}],
            [{"batch_id": "content-304-0001",
              "entry_ids": ["word-001", "word-000", "word-002"]}],
        )
        for batch_plan in invalid_plans:
            with self.subTest(batch_plan=batch_plan):
                with self.assertRaises(ValueError):
                    build_manifest({**source(entries), "batch_plan": batch_plan})

    def test_version_and_batch_boundaries_are_stable(self):
        entries = [entry(f"word-{index:03}", index + 1) for index in range(130)]
        first = build_manifest(source(entries, "capture-7"))
        second = build_manifest(source(list(reversed(entries)), "capture-7"))
        self.assertEqual(first, second)
        self.assertEqual([batch["batch_id"] for batch in first["batches"]],
                         [f"content-304-{index:04}" for index in range(1, len(first["batches"]) + 1)])
        self.assertEqual(first["source_version"], "capture-7")
        changed = build_manifest(source(entries, "capture-8"))
        self.assertEqual([batch["entry_ids"] for batch in first["batches"]],
                         [batch["entry_ids"] for batch in changed["batches"]])

    def test_invalid_version_empty_scope_and_duplicate_sense_id_are_rejected(self):
        with self.assertRaises(ValueError):
            build_manifest(source([entry("mot")], " "))
        with self.assertRaises(ValueError):
            build_manifest(source([]))
        duplicate = entry("autre", 2)
        duplicate["senses"][0]["core"]["sense_id"] = "sense-1"
        with self.assertRaisesRegex(ValueError, "sense_id"):
            build_manifest(source([entry("mot"), duplicate]))

    def test_single_entry_over_budget_is_rejected(self):
        huge = entry("mot")
        huge["origins"] = ["x" * (512 * 1024)]
        with self.assertRaisesRegex(ValueError, "budget|512"):
            build_manifest(source([huge]))

    def test_review_graph_blocks_r1_until_all_content_and_orders_rounds(self):
        manifest = build_manifest(source([entry("a"), entry("b", 2)]))
        tasks = {task["task_key"]: task for task in manifest["tasks"]}
        content_keys = [key for key in tasks if key.startswith("content:")]
        r1_keys = [key for key in tasks if key.startswith("r1:")]
        r2_keys = [key for key in tasks if key.startswith("r2:")]
        r3_keys = [key for key in tasks if key.startswith("r3:")]
        content_gate = tasks["content-complete"]
        r1_gate = tasks["round-1-complete"]
        r2_gate = tasks["round-2-complete"]
        r3_gate = tasks["round-3-complete"]
        self.assertEqual(content_gate["depends_on"], content_keys)
        self.assertTrue(all(tasks[key]["depends_on"] == ["content-complete"] for key in r1_keys))
        self.assertEqual(r1_gate["depends_on"], r1_keys)
        self.assertTrue(all(tasks[key]["depends_on"] == ["round-1-complete"] for key in r2_keys))
        self.assertEqual(r2_gate["depends_on"], r2_keys)
        self.assertTrue(all(tasks[key]["depends_on"] == ["round-2-complete"] for key in r3_keys))
        self.assertEqual(r3_gate["depends_on"], r3_keys)
        for task in tasks.values():
            for field in ("batch_id", "input", "version", "status", "acceptance"):
                self.assertIn(field, task)

    def test_export_writes_batch_inputs_and_actual_size_is_bounded(self):
        with tempfile.TemporaryDirectory() as temporary:
            destination = Path(temporary) / "out"
            manifest = export_batches(source([entry("côte"), entry("cote", 2)]), destination)
            disk_manifest = json.loads((destination / "manifest.json").read_text(encoding="utf-8"))
            self.assertEqual(disk_manifest, manifest)
            for batch in manifest["batches"]:
                path = destination / "inputs" / f"{batch['batch_id']}.json"
                payload = json.loads(path.read_text(encoding="utf-8"))
                actual_size = len(path.read_bytes())
                self.assertEqual(actual_size, batch["actual_utf8_bytes"])
                self.assertLessEqual(actual_size, 512 * 1024)
                self.assertEqual(payload["source_version"], "v1")
                self.assertEqual([item["entry_id"] for item in payload["entries"]], batch["entry_ids"])
            self.assertTrue((destination / "tasks.json").is_file())

    def test_invalid_export_preserves_existing_manifest(self):
        with tempfile.TemporaryDirectory() as temporary:
            destination = Path(temporary) / "out"
            destination.mkdir()
            old = destination / "manifest.json"
            old.write_text("previous", encoding="utf-8")
            huge = entry("mot")
            huge["origins"] = ["x" * (512 * 1024)]
            with self.assertRaises(ValueError):
                export_batches(source([huge]), destination)
            self.assertEqual(old.read_text(encoding="utf-8"), "previous")


if __name__ == "__main__":
    unittest.main()
