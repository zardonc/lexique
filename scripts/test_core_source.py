import copy
from contextlib import closing
import json
import shutil
from pathlib import Path
import sqlite3
import tempfile
import unittest

from core_source import SOURCE, compose_source, validate_core, validate_source, runtime_inputs, source_counts, load_source


def inputs():
    source = {"title": "Wiktionnaire", "version": "fixed", "attribution": "Contributors",
              "source_url": "https://fr.wiktionary.org/wiki/coeur", "license": "CC BY-SA 4.0",
              "license_url": "https://creativecommons.org/licenses/by-sa/4.0/legalcode.en",
              "span": "Sens 1", "modification": "Selected and translated"}
    core = {"sense_id": "coeur-noun", "frozen_row": 1, "headword": "coeur", "source_headword": "cœur",
            "pos": "NOM", "usage": "Courant", "definition_fr": "Organe.", "ipa": "kœʁ",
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
    def test_generic_article_core_preserves_the_existing_shape(self):
        entry = next(entry for entry in inputs()["entries"] if entry["senses"])
        core = copy.deepcopy(entry["senses"][0]["core"])
        core.update(sense_id="core-304-5243-sense-1", frozen_row=5243,
                    headword="de", source_headword="de", pos="DET:ART")
        validate_core(core)
        core["pos"] = "UNKNOWN"
        with self.assertRaisesRegex(ValueError, "Invalid core POS"):
            validate_core(core)

    def test_continue_nom_scope_appends_row_8606_and_preserves_admitted_adjective(self):
        source = json.loads(SOURCE.read_text(encoding="utf-8"))
        entry = next(entry for entry in source["entries"] if entry["headword"] == "continue")
        adjective = next(record for record in entry["senses"] if record["core"]["pos"] == "ADJ")
        self.assertEqual((adjective["frozen_row"], adjective["core"]["sense_id"]),
                         (1908, "b119-1908-continue-adj-selected"))
        self.assertEqual(entry["planned_bindings"][-1], {"pos": "NOM", "frozen_row": 8606})
        self.assertNotIn("NOM", entry["pending_pos"])
        nouns = [record for record in entry["senses"] if record["core"]["pos"] == "NOM"]
        self.assertEqual([record["core"]["sense_id"] for record in nouns],
                         ["core-304-8606-sense-1", "core-304-8606-sense-2"])
        for record in nouns:
            self.assertEqual((record["frozen_row"], record["core"]["frozen_row"]), (8606, 8606))
            self.assertTrue(record["content"]["examples"])
        self.assertEqual(entry["level"], None)
        self.assertEqual(source["summary"]["planned_groups"], 4522)

    def test_batch0030_scope_additions_append_only_and_preserve_prior_bindings(self):
        source = json.loads(SOURCE.read_text(encoding="utf-8"))
        expected = (("contre", "ADV", 8607, [{"pos": "NOM", "frozen_row": 5098}], "A2",
                     [("b88-contre-pre-selected", 378, "PRE")], 1),
                    ("contradictoire", "NOM", 8608, [{"pos": "ADJ", "frozen_row": 5091}], "B2", [], 3),
                    ("cool", "NOM", 8609, [], None, [("b106-1285-cool-adj-selected", 1285, "ADJ")], 1))
        for headword, pos, row, previous, level, preserved, added_count in expected:
            with self.subTest(headword=headword):
                entry = next(item for item in source["entries"] if item["headword"] == headword)
                self.assertEqual(entry["planned_bindings"][:-1], previous)
                self.assertEqual(entry["planned_bindings"][-1], {"pos": pos, "frozen_row": row})
                self.assertNotIn(pos, entry["pending_pos"])
                self.assertEqual(entry["level"]["value"] if entry["level"] else None, level)
                for sense_id, original_row, original_pos in preserved:
                    record = next(item for item in entry["senses"] if item["core"]["sense_id"] == sense_id)
                    self.assertEqual((record["frozen_row"], record["core"]["frozen_row"], record["core"]["pos"]),
                                     (original_row, original_row, original_pos))
                added = [record for record in entry["senses"] if record["frozen_row"] == row]
                self.assertEqual([record["core"]["sense_id"] for record in added],
                                 [f"core-304-{row}-sense-{index}" for index in range(1, added_count + 1)])
                for record in added:
                    self.assertEqual((record["core"]["pos"], record["core"]["frozen_row"]), (pos, row))
                    self.assertTrue(record["content"]["examples"])
        continue_entry = next(item for item in source["entries"] if item["headword"] == "continue")
        continue_sense = next(item for item in continue_entry["senses"]
                              if item["core"]["sense_id"] == "b119-1908-continue-adj-selected")
        self.assertEqual((continue_sense["frozen_row"], continue_sense["core"]["pos"]), (1908, "ADJ"))
        self.assertEqual(continue_entry["planned_bindings"][-1], {"pos": "NOM", "frozen_row": 8606})
        additions = source["decisions"]["scope_additions"][-3:]
        self.assertEqual([(item["entry_id"], item["pos"], item["frozen_row"], item["approved_on"])
                          for item in additions],
                         [("contre", "ADV", 8607, "2027-01-01"),
                          ("contradictoire", "NOM", 8608, "2027-01-01"),
                          ("cool", "NOM", 8609, "2027-01-01")])

    def test_frozen_int_and_pro_bindings_are_accepted_and_unknown_pos_is_rejected(self):
        from core_source import validate_core

        source = json.loads(SOURCE.read_text(encoding="utf-8"))
        for headword, pos, row in (("bonsoir", "INT", 4590), ("certain", "PRO", 4790)):
            with self.subTest(headword=headword, pos=pos):
                entry = next(entry for entry in source["entries"] if entry["headword"] == headword)
                binding = next(item for item in entry["planned_bindings"] if item["pos"] == pos)
                self.assertEqual((binding["pos"], binding["frozen_row"]), (pos, row))
                core = copy.deepcopy(source["entries"][0]["senses"][0]["core"])
                core.pop("gender", None)
                core["field_sources"].pop("gender", None)
                core.update(sense_id=f"core-304-{row}-sense-1", frozen_row=row,
                            headword=headword, source_headword=headword, pos=pos)
                validate_core(core)
                with self.assertRaises(ValueError):
                    validate_core({**core, "pos": "UNKNOWN"})

    def test_authority_build_requires_valid_archived_evidence_and_preserves_output_on_failure(self):
        from core_pilot import RESOURCE, prepare
        for change in ("corrupt_archive", "changed_notice"):
            with self.subTest(change=change), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                source = root / "inputs"
                shutil.copytree(RESOURCE, source)
                if change == "corrupt_archive":
                    (source / "source-evidence.zip").write_bytes(b"invalid archive")
                else:
                    (source / "README.md").write_text("changed notice", encoding="utf-8")
                output = root / "prepared"
                output.mkdir()
                old = output / "core.sqlite3"
                old.write_bytes(b"existing resource")
                with self.assertRaisesRegex(ValueError, "curated material|changed after review"):
                    prepare(output, source_dir=source, authority_path=SOURCE)
                self.assertEqual(old.read_bytes(), b"existing resource")

    def assert_rejected_before_staging(self, value):
        from core_pilot import prepare
        with self.assertRaises(ValueError):
            validate_source(value)
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            authority = root / "source.json"
            authority.write_text(json.dumps(value), encoding="utf-8")
            output = root / "prepared"
            output.mkdir()
            old = output / "core.sqlite3"
            old.write_bytes(b"existing core")
            with self.assertRaises(ValueError):
                prepare(output, authority_path=authority)
            self.assertEqual(old.read_bytes(), b"existing core")

    def test_required_core_and_provenance_fields_cannot_be_missing(self):
        original = inputs()
        core = original["entries"][1]["senses"][0]["core"]
        for path, fields in (((), core.keys()), (("field_sources",), core["field_sources"].keys()),
                             (("field_sources", "definition_fr"), core["field_sources"]["definition_fr"].keys())):
            for field in fields:
                with self.subTest(path=path, field=field):
                    value = copy.deepcopy(original)
                    target = value["entries"][1]["senses"][0]["core"]
                    for key in path:
                        target = target[key]
                    target.pop(field)
                    self.assert_rejected_before_staging(value)

    def test_core_and_provenance_reject_unknown_fields_and_invalid_text(self):
        for path, field, replacement in (
                ((), "unknown", "extra"), (("field_sources",), "unknown", {}),
                (("field_sources", "definition_fr"), "unknown", "extra"),
                ((), "usage", None), ((), "usage", 1), ((), "usage", " "),
                ((), "usage", "a\n"), ((), "usage", "a" * 20001),
                ((), "sense_id", "a" * 129), ((), "headword", "a" * 201),
                ((), "source_headword", "a" * 201), ((), "ipa", "a" * 201),
                ((), "pos", "INVALID"), ((), "frozen_row", True),
                ((), "field_sources", []), (("field_sources",), "definition_fr", None),
                (("field_sources", "definition_fr"), "span", None),
                (("field_sources", "definition_fr"), "span", "a" * 20001),
                (("field_sources", "definition_fr"), "modification", "a\n"),
                (("field_sources", "definition_fr"), "source_url", "file:///source"),
                (("field_sources", "definition_fr"), "license_url", "https://")):
            with self.subTest(path=path, field=field, replacement=str(replacement)[:30]):
                value = inputs()
                target = value["entries"][1]["senses"][0]["core"]
                for key in path:
                    target = target[key]
                target[field] = replacement
                self.assert_rejected_before_staging(value)

    def test_gender_requires_a_noun_and_matching_valid_provenance(self):
        for gender in (None, "m", "f", "mf"):
            value = inputs()
            core = value["entries"][1]["senses"][0]["core"]
            core["gender"] = gender
            core["field_sources"]["gender"] = copy.deepcopy(core["field_sources"]["definition_fr"]) if gender else None
            validate_source(value)
        for change in ("missing_source", "missing_gender", "invalid_gender", "non_noun", "invalid_source"):
            with self.subTest(change=change):
                value = inputs()
                core = value["entries"][1]["senses"][0]["core"]
                core["gender"] = "m"
                core["field_sources"]["gender"] = copy.deepcopy(core["field_sources"]["definition_fr"])
                if change == "missing_source":
                    core["field_sources"].pop("gender")
                elif change == "missing_gender":
                    core.pop("gender")
                elif change == "invalid_gender":
                    core["gender"] = "masculine"
                elif change == "non_noun":
                    core["pos"] = "VER"
                else:
                    core["field_sources"]["gender"].pop("span")
                self.assert_rejected_before_staging(value)

    def test_provenance_scheme_matches_the_rust_reader(self):
        from core_source import validate_core
        for field in ("source_url", "license_url"):
            for scheme in ("http", "https"):
                value = inputs()
                core = value["entries"][1]["senses"][0]["core"]
                source = core["field_sources"]["definition_fr"]
                source[field] = f"{scheme}://fr.wiktionary.org/wiki/coeur"
                validate_core(core)
                validate_source(value)
                source[field] = f"{scheme.upper()}://fr.wiktionary.org/wiki/coeur"
                with self.subTest(field=field, scheme=scheme):
                    with self.assertRaises(ValueError):
                        validate_core(core)
                    self.assert_rejected_before_staging(value)

    def test_valid_text_limits_match_the_core_reader(self):
        value = inputs()
        core = value["entries"][1]["senses"][0]["core"]
        for field, maximum in (("source_headword", 200), ("ipa", 200), ("usage", 20000),
                               ("definition_fr", 20000), ("meaning_en", 20000), ("meaning_zh", 20000)):
            core[field] = "a" * maximum
        core["field_sources"]["definition_fr"]["span"] = "a" * 20000
        validate_source(value)

    def test_planned_completed_rows_are_accepted_by_the_expanded_reader(self):
        value = load_source(SOURCE)
        entry = next(entry for entry in value["entries"]
                     if entry["pending_pos"])
        binding = next(binding for binding in entry["planned_bindings"] if binding["pos"] in entry["pending_pos"])
        core = copy.deepcopy(next(entry for entry in value["entries"] if entry["senses"])["senses"][0]["core"])
        core.pop("gender", None)
        core["field_sources"].pop("gender", None)
        core.update(sense_id=f"core-304-{binding['frozen_row']}-sense-1", frozen_row=binding["frozen_row"],
                    headword=entry["headword"], source_headword=entry["headword"], pos=binding["pos"])
        entry["senses"].append({"frozen_row": binding["frozen_row"], "sense_index": 1, "core": core, "content": None})
        entry["pending_pos"].remove(binding["pos"])
        value["summary"] = source_counts(value)
        validate_source(value)
        runtime, _ = runtime_inputs(value)
        self.assertTrue(any(row == binding["frozen_row"] and payload["sense_id"] == core["sense_id"]
                            for row, _, _, payload in runtime[2]))

    def test_authority_build_preserves_all_admitted_core_and_pilot_content(self):
        from core_pilot import RESOURCE, load_inputs, prepare, compact
        source = load_source(SOURCE)
        baseline = load_inputs(RESOURCE)
        runtime, content = runtime_inputs(source)
        by_identity = {(row, index): (row, index, word, core) for row, index, word, core in runtime[2]}
        expected_originals = copy.deepcopy(baseline[2])
        correspondence = next(core for _, _, _, core in expected_originals
                              if core["sense_id"] == "b130-2470-correspondre-ver-selected")
        self.assertEqual(correspondence["meaning_en"],
                         "Correspond with someone, communicate by exchanging messages; correspondre avec quelqu’un.")
        # Batch 0031 approved this English clarification; all other original fields stay frozen.
        correspondence["meaning_en"] = "To correspond with someone by exchanging messages."
        for row, index, word, core in expected_originals:
            with self.subTest(row=row, sense_index=index, sense_id=core["sense_id"]):
                self.assertEqual(by_identity[(row, index)], (row, index, word, core))
        self.assertEqual(runtime[3], baseline[3])
        self.assertEqual(len(runtime[2]), source["summary"]["admitted_senses"])
        self.assertEqual(len(content["senses"]), sum(record["content"] is not None
                         for entry in source["entries"] for record in entry["senses"]))
        self.assertEqual(sum(sense["level"] is not None for sense in content["senses"]), 25)
        self.assertGreaterEqual(sum(len(sense["examples"]) for sense in content["senses"]), 18)
        self.assertEqual(source["summary"]["target_entries"], 7081)
        self.assertEqual(source["summary"]["pending_pos"], sum(len(entry["pending_pos"]) for entry in source["entries"]))
        with tempfile.TemporaryDirectory() as temporary:
            output = Path(temporary) / "prepared"
            report = prepare(output, authority_path=SOURCE)
            self.assertEqual(report["authoritative_scope"]["runtime_headwords"], len({word for _, _, word, _ in runtime[2]}))
            self.assertEqual(report["authoritative_scope"]["full_content_construction"], "pending")
            with closing(sqlite3.connect(output / "core.sqlite3")) as database:
                self.assertEqual(list(database.execute("SELECT frozen_row,sense_index,headword,payload FROM senses ORDER BY frozen_row,sense_index")),
                                 [(row, index, word, compact(core)) for row, index, word, core in runtime[2]])
                self.assertEqual(dict(database.execute("SELECT key,value FROM metadata"))["scope_denominator_groups"], "8609")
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

    def test_source_error_exclusion_preserves_binding_and_runtime_coverage(self):
        value = inputs()
        entry = next(item for item in value["entries"] if item["entry_id"] == "cote")
        binding = copy.deepcopy(entry["planned_bindings"][0])
        frozen_scope = copy.deepcopy(value["batch_plan"])
        entry["pending_pos"].remove(binding["pos"])
        value["decisions"]["pos_exclusions"] = [{
            "entry_id": "cote", "pos": binding["pos"], "frozen_row": binding["frozen_row"],
            "decision": "approved_source_error_exclusion", "reason": "Source POS is a confirmed annotation error.",
            "evidence_urls": ["https://www.cnrtl.fr/definition/cote"]}]
        value["summary"] = source_counts(value)
        validate_source(value)
        legacy, _ = runtime_inputs(value)
        self.assertEqual(entry["planned_bindings"], [binding])
        self.assertEqual(value["batch_plan"], frozen_scope)
        self.assertEqual(legacy[1][binding["frozen_row"] - 1], {"word": "cote", "lexique_cgram": binding["pos"]})
        self.assertFalse(any(record[0] == binding["frozen_row"] for record in legacy[2]))
        self.assertEqual(legacy[4][binding["frozen_row"]]["everyday_sense_status"], "source_error_excluded")
        self.assertEqual(legacy[0]["accepted_groups"], 2)
        for change in ("missing_decision", "wrong_row", "duplicate", "missing_reason", "missing_evidence", "pending", "admitted"):
            with self.subTest(change=change):
                broken = copy.deepcopy(value)
                decision = broken["decisions"]["pos_exclusions"][0]
                target = next(item for item in broken["entries"] if item["entry_id"] == "cote")
                if change == "missing_decision":
                    broken["decisions"].pop("pos_exclusions")
                elif change == "wrong_row":
                    decision["frozen_row"] = 1
                elif change == "duplicate":
                    broken["decisions"]["pos_exclusions"].append(copy.deepcopy(decision))
                elif change == "missing_reason":
                    decision["reason"] = ""
                elif change == "missing_evidence":
                    decision["evidence_urls"] = []
                elif change == "pending":
                    target["pending_pos"].append(binding["pos"])
                else:
                    core = copy.deepcopy(broken["entries"][1]["senses"][0]["core"])
                    core.update(sense_id=f'core-304-{binding["frozen_row"]}-sense-1',
                                frozen_row=binding["frozen_row"], headword="cote", source_headword="cote")
                    target["senses"].append({"frozen_row": binding["frozen_row"], "sense_index": 1, "core": core, "content": None})
                broken["summary"] = source_counts(broken)
                with self.assertRaises(ValueError):
                    validate_source(broken)


if __name__ == "__main__":
    unittest.main()
