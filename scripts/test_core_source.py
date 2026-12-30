import copy
from contextlib import closing
import json
from pathlib import Path
import sqlite3
import tempfile
import unittest

from core_source import SOURCE, compose_source, validate_source, runtime_inputs, source_counts, load_source


def inputs():
    source = {"title": "Wiktionnaire", "version": "fixed", "attribution": "Contributors",
              "source_url": "https://fr.wiktionary.org/wiki/coeur", "license": "CC BY-SA 4.0",
              "license_url": "https://creativecommons.org/licenses/by-sa/4.0/legalcode.en"}
    core = {"sense_id": "coeur-noun", "frozen_row": 1, "headword": "coeur", "source_headword": "cœur",
            "pos": "NOM", "usage": None, "definition_fr": "Organe.", "ipa": "kœʁ",
            "meaning_en": "heart", "meaning_zh": "心脏", "field_sources": {
                key: dict(source) for key in ("definition_fr", "ipa", "meaning_en", "meaning_zh")}}
    metadata = {"content_version": "fixture", "complete_groups": 1, "remaining_groups": 0,
                "accepted_groups": 1, "approved_specialist_exception_groups": 0,
                "remaining_unaccepted_groups": 0, "annotation_exception_groups": 0, "content_batches": []}
    legacy = (metadata, [{"word": "coeur", "lexique_cgram": "NOM"}], [(1, 1, "coeur", core)], {"cœur": "coeur"}, {})
    candidates = [(1, "cœur", "A1"), (2, "cote", "A2"), (3, "côte", "B1"), (4, "Côte", "B2"),
                  (5, "non-sourced", "C1")]
    official = [{"row": index + 2, "word": word, "pos": "NOM", "level": level}
                for index, word, level in candidates[:-1]]
    return compose_source(legacy, None, candidates, official, [], [{"row": 4088, "word": "cote", "pos": "NOM"}])


class CoreSourceTests(unittest.TestCase):
    def test_authority_build_preserves_all_admitted_core_and_pilot_content(self):
        from core_pilot import RESOURCE, load_inputs, prepare, compact
        source = load_source(SOURCE)
        baseline = load_inputs(RESOURCE)
        runtime, content = runtime_inputs(source)
        self.assertEqual(runtime[2], baseline[2])
        self.assertEqual(runtime[3], baseline[3])
        self.assertEqual(len(runtime[2]), 4062)
        self.assertEqual(len(content["senses"]), 34)
        self.assertEqual(sum(sense["level"] is not None for sense in content["senses"]), 25)
        self.assertEqual(sum(len(sense["examples"]) for sense in content["senses"]), 18)
        self.assertEqual(source["summary"]["target_entries"], 7081)
        self.assertEqual(source["summary"]["pending_pos"], 4517)
        with tempfile.TemporaryDirectory() as temporary:
            output = Path(temporary) / "prepared"
            report = prepare(output, authority_path=SOURCE)
            self.assertEqual(report["authoritative_scope"]["runtime_headwords"], 3760)
            self.assertEqual(report["authoritative_scope"]["full_content_construction"], "pending")
            with closing(sqlite3.connect(output / "core.sqlite3")) as database:
                self.assertEqual(list(database.execute("SELECT frozen_row,sense_index,headword,payload FROM senses ORDER BY frozen_row,sense_index")),
                                 [(row, index, word, compact(core)) for row, index, word, core in baseline[2]])
                self.assertEqual(dict(database.execute("SELECT key,value FROM metadata"))["scope_denominator_groups"], "8604")
            self.assertEqual(sum(item["level"] is not None for item in json.loads((output / "builtin-cefr.json").read_text(encoding="utf-8"))["entries"]), 25)

    def test_invalid_authority_preserves_existing_runtime_resource(self):
        from core_pilot import prepare
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            source = inputs()
            source["entries"][0]["entry_id"] = "duplicate"
            authority = root / "source.json"
            authority.write_text(json.dumps(source), encoding="utf-8")
            output = root / "prepared"
            output.mkdir()
            old = output / "core.sqlite3"
            old.write_bytes(b"existing core")
            with self.assertRaises(ValueError):
                prepare(output, authority_path=authority)
            self.assertEqual(old.read_bytes(), b"existing core")

    def test_exact_identity_and_explicit_aliases_preserve_scope_and_existing_senses(self):
        value = inputs()
        self.assertEqual([entry["entry_id"] for entry in value["entries"]], ["Côte", "coeur", "cote", "côte"])
        self.assertEqual(value["entries"][1]["senses"][0]["core"]["sense_id"], "coeur-noun")
        self.assertEqual(value["decisions"]["candidates"][-1]["status"], "pending_verification")
        self.assertEqual(value["decisions"]["extensions"][0]["status"], "pending_verification")
        self.assertEqual(value["summary"]["target_entries"], 4)
        validate_source(value)

    def test_source_levels_are_not_replaced_by_a_different_official_level(self):
        value = inputs()
        entry = next(entry for entry in value["entries"] if entry["entry_id"] == "cote")
        self.assertEqual(entry["level"]["value"], "A2")
        legacy = runtime_inputs(value)[0]
        rebuilt = compose_source(legacy, None, [(1, "coeur", "A2")],
                                 [{"row": 2, "word": "cœur", "pos": "NOM", "level": "A1"}], [], [])
        self.assertIsNone(rebuilt["entries"][0]["level"])
        self.assertEqual(rebuilt["entries"][0]["level_status"], "unknown_no_matching_official_grade")

    def test_invalid_source_does_not_lose_entries_senses_or_candidate_decisions(self):
        for change in ("duplicate", "non_nfc", "sense", "binding", "missing_field", "candidate_gap", "threshold", "legacy_id", "batch_plan"):
            with self.subTest(change=change):
                value = copy.deepcopy(inputs())
                if change == "duplicate":
                    value["entries"].append(copy.deepcopy(value["entries"][0]))
                elif change == "non_nfc":
                    value["entries"][0]["entry_id"] = "Co\u0302te"
                elif change == "sense":
                    value["entries"][1]["senses"].append(copy.deepcopy(value["entries"][1]["senses"][0]))
                elif change == "binding":
                    value["entries"][1]["senses"][0]["core"]["headword"] = "cote"
                elif change == "missing_field":
                    value["entries"][1]["senses"][0]["core"]["definition_fr"] = ""
                elif change == "candidate_gap":
                    value["decisions"]["candidates"].pop()
                elif change == "threshold":
                    value["quality"]["field_unicode_scalars"] = 999999
                elif change == "legacy_id":
                    value["entries"][1]["senses"][0]["core"]["sense_id"] = "changed-original-id"
                else:
                    value.pop("batch_plan")
                with self.assertRaises(ValueError):
                    validate_source(value)

    def test_runtime_inputs_compile_only_completed_admitted_senses(self):
        legacy, content = runtime_inputs(inputs())
        self.assertEqual(len(legacy[2]), 1)
        self.assertEqual(legacy[2][0][3]["sense_id"], "coeur-noun")
        self.assertIsNone(content)
        self.assertEqual(legacy[3], {"cœur": "coeur"})

    def test_excluded_annotation_does_not_reappear_in_a_new_pos_group(self):
        legacy, _ = runtime_inputs(inputs())
        metadata, _, selected, aliases, _ = legacy
        frozen = [{"word": "coeur", "lexique_cgram": "NOM"}, {"word": "cote", "lexique_cgram": "NOM"}]
        gaps = {2: {"everyday_sense_status": "annotation_exception", "annotation_exception_decision": "approved_zero_field_annotation"}}
        value = compose_source((metadata, frozen, selected, aliases, gaps), None,
                               [(1, "cote", "A2")], [{"row": 2, "word": "cote", "pos": "NOM", "level": "A2"}], [], [])
        self.assertEqual([entry["entry_id"] for entry in value["entries"]], ["coeur"])
        self.assertEqual(value["decisions"]["candidates"][0]["status"], "excluded")
        self.assertEqual(value["decisions"]["legacy"][1]["status"], "excluded")

    def test_planned_rows_remain_bound_when_new_content_is_completed(self):
        value = inputs()
        entry = next(entry for entry in value["entries"] if entry["entry_id"] == "cote")
        row = entry["planned_bindings"][0]["frozen_row"]
        core = copy.deepcopy(value["entries"][1]["senses"][0]["core"])
        core.update(sense_id=f"core-304-{row}-sense-1", frozen_row=row, headword="cote", source_headword="cote")
        entry["senses"].append({"frozen_row": row, "sense_index": 1, "core": core, "content": None})
        entry["pending_pos"].remove("NOM")
        entry["status"] = "admitted"
        value["summary"] = source_counts(value)
        legacy, _ = runtime_inputs(value)
        self.assertEqual(len(legacy[1]), 4)
        self.assertEqual(legacy[2][1][:3], (row, 1, "cote"))
        self.assertNotIn(row, legacy[4])
        for change in ("missing_binding", "duplicate_row", "wrong_id", "lost_pending"):
            with self.subTest(change=change):
                broken = copy.deepcopy(value)
                target = next(item for item in broken["entries"] if item["entry_id"] == "cote")
                if change == "missing_binding":
                    target["planned_bindings"].clear()
                elif change == "duplicate_row":
                    target["planned_bindings"][0]["frozen_row"] = 1
                elif change == "wrong_id":
                    target["senses"][0]["core"]["sense_id"] = "new-unbound-sense"
                else:
                    broken["entries"][0]["pending_pos"].clear()
                broken["summary"] = source_counts(broken)
                with self.assertRaises(ValueError):
                    validate_source(broken)


if __name__ == "__main__":
    unittest.main()
