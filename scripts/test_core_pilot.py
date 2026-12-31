import csv
import json
import io
import os
from contextlib import closing
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import unittest
import zipfile

import re
from core_pilot import ANNOTATIONS, ANNOTATION_ROWS, MATERIALS, prepare, read_json, read_material


RESOURCE = Path(__file__).resolve().parents[1] / "resources/core-pilot-79"
FIELD_NAMES = {"french_definition": "definition_fr", "ipa": "ipa", "english": "meaning_en", "chinese": "meaning_zh"}


def copy_inputs(source, destination):
    shutil.copytree(source, destination)
    with zipfile.ZipFile(destination / "source-evidence.zip") as archive:
        archive.extractall(destination)
    (destination / "source-evidence.zip").unlink()
    return destination


class CorePilotPreparationTests(unittest.TestCase):
    def test_runtime_materials_exclude_source_and_review_evidence(self):
        with tempfile.TemporaryDirectory() as temporary:
            output = Path(temporary) / "prepared"
            output.mkdir()
            (output / "field-review.json").write_text("obsolete evidence", encoding="utf-8")
            report = prepare(output)
            for name in ("curated-inputs.json", "field-review.json", "selected-source-context.json",
                         "selected-source-excerpts.json", "noun-genders.json", "scope-manifest.csv",
                         "lexique-provenance.json", "input-checksums.json", "coverage.json", "core_pilot.py",
                         "source-evidence.zip"):
                self.assertFalse((output / name).exists(), name)
            self.assertIn("NOTICES.md", report["inputs"])
            self.assertIn("COPYING", report["inputs"])
            archive = json.loads((output / "SOURCE-ARCHIVE.json").read_text(encoding="utf-8"))
            self.assertRegex(archive["url"], r"/blob/[a-f0-9]{40}/resources/core-pilot-79/source-evidence.zip$")
            notices = (output / "NOTICES.md").read_text(encoding="utf-8")
            self.assertIn(archive["url"], notices)
            self.assertNotIn("](source-evidence.zip)", notices)
            runtime_report = read_json(output / "report.json")
            self.assertNotIn("content_batches", runtime_report)
            self.assertNotIn("coverage", runtime_report)

    def test_gender_evidence_applies_lmy_policy_with_correct_sources_and_omission(self):
        with tempfile.TemporaryDirectory() as temporary:
            output = Path(temporary) / "prepared"
            report = prepare(output)
            self.assertEqual(report["format_version"], 2)
            with closing(sqlite3.connect(output / "core.sqlite3")) as connection:
                senses = [json.loads(row[0]) for row in connection.execute("SELECT payload FROM senses")]
            self.assertEqual(sum("gender" in sense for sense in senses), 2133)
            self.assertTrue(all(sense["pos"] == "NOM" and "gender" in sense["field_sources"] for sense in senses if "gender" in sense))
            self.assertTrue(all("cefr" not in sense for sense in senses))
            child = next(sense for sense in senses if sense["headword"] == "enfant")
            self.assertEqual(child["gender"], "m")
            self.assertEqual(child["field_sources"]["gender"]["title"], "Lexique 3.83")
            self.assertIn("LMY", child["field_sources"]["gender"]["modification"])
            self.assertNotIn("gender", next(sense for sense in senses if sense["headword"] == "gens"))
            evidence = read_json(RESOURCE / "noun-genders.json")
            self.assertEqual(len(evidence["rows"]), 2134)
            self.assertEqual(sum(row["queue"] != "auto_accepted" for row in evidence["rows"]), 187)
            self.assertEqual(sum(row["review_status"] == "human_reviewed" for row in evidence["rows"]), 194)
            subprocess.run([sys.executable, "-I", "-B", str(RESOURCE.parents[1] / "scripts/core_pilot.py"), "--help"], check=True, capture_output=True)
            fallback = next(row for row in evidence["rows"] if row["lexique_gender"] is None and row["gender"] == "mf")
            sense = next(sense for sense in senses if sense["sense_id"] == fallback["sense_id"])
            self.assertEqual(sense["gender"], "mf")
            self.assertEqual(sense["field_sources"]["gender"]["source_url"], fallback["fixed_url"])

    def test_gender_admission_rejects_missing_or_changed_human_decisions(self):
        for mutation in ("missing_review", "changed_gender", "changed_column"):
            with self.subTest(mutation=mutation), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                source = root / "inputs"
                copy_inputs(RESOURCE, source)
                path = source / "noun-genders.json"
                evidence = json.loads(path.read_text(encoding="utf-8"))
                row = next(row for row in evidence["rows"] if row["headword"] == "enfant")
                if mutation == "missing_review":
                    evidence.pop("human_review")
                elif mutation == "changed_gender":
                    row["gender"] = "mf"
                else:
                    row["lexique_gender"] = "f"
                path.write_text(json.dumps(evidence, ensure_ascii=False), encoding="utf-8")
                import hashlib
                checksums = read_json(source / "input-checksums.json")
                checksums["noun-genders.json"] = hashlib.sha256(path.read_bytes()).hexdigest()
                (source / "input-checksums.json").write_text(json.dumps(checksums), encoding="utf-8")
                with self.assertRaisesRegex(ValueError, "human review|reviewed columns"):
                    prepare(root / "output", source_dir=source)

    def test_batches_120_through_162_match_the_frozen_membership_in_the_produced_core(self):
        with io.StringIO(read_material(RESOURCE / "scope-manifest.csv").decode("utf-8-sig"), newline="") as handle:
            scope = list(csv.DictReader(handle))
        with tempfile.TemporaryDirectory() as temporary:
            output = Path(temporary) / "prepared"
            report = prepare(output)
            self.assertEqual(report["admission"]["accepted_groups"], 4062)
            self.assertEqual(report["admission"]["complete_fields"], 16248)
            with closing(sqlite3.connect(output / "core.sqlite3")) as connection:
                for issue in range(120, 163):
                    first = 1951 + (issue - 120) * 50
                    batch = next(item for item in report["content_batches"] if item["issue"] == issue)
                    annotations = [row for row, _, _, approved_issue, _ in ANNOTATIONS if approved_issue == issue]
                    target = min(50, len(scope) - first + 1)
                    self.assertEqual((batch["accepted_groups"], batch["complete_fields"],
                                      batch["reused_pilot_groups"], batch["annotation_exception_groups"]),
                                     (target - len(annotations), (target - len(annotations)) * 4, 0, len(annotations)))
                    senses = [json.loads(row[0]) for row in connection.execute(
                        "SELECT payload FROM senses WHERE frozen_row BETWEEN ? AND ? ORDER BY frozen_row,sense_index",
                        (first, first + 49))]
                    self.assertEqual([(sense["headword"], sense["pos"]) for sense in senses],
                                     [(row["word"], row["lexique_cgram"])
                                      for index, row in enumerate(scope[first - 1:first + 49], first)
                                      if index not in annotations])
                    self.assertTrue(all(sense[field].strip() for sense in senses for field in FIELD_NAMES.values()))
                    if issue == 143:
                        self.assertEqual((batch["complete_groups"], batch["approved_specialist_exception_groups"]), (49, 1))
                        plural = next(sense for sense in senses if sense["frozen_row"] == 3128)
                        self.assertEqual((plural["headword"], plural["pos"], plural["ipa"]), ("pars", "NOM", "/paʁ/"))
                        self.assertEqual(plural["meaning_en"],
                                         "Pars: the standard numbers of strokes assigned to golf holes; plural masculine noun.")
                sword = json.loads(connection.execute(
                    "SELECT payload FROM senses WHERE frozen_row = 1995").fetchone()[0])
                for field, restriction in (("definition_fr", "triangulaire"),
                                           ("meaning_en", "triangular"), ("meaning_zh", "三角")):
                    with self.subTest(field=field):
                        self.assertNotIn(restriction, sword[field])

    def test_reviewed_published_edition_preserves_its_identity_and_rejects_missing_rights(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            output = root / "prepared"
            prepare(output, source_dir=RESOURCE)
            with closing(sqlite3.connect(output / "core.sqlite3")) as connection:
                payloads = [json.loads(row[0]) for row in connection.execute("SELECT payload FROM senses")]
            source = next(sense["field_sources"]["definition_fr"] for sense in payloads
                          if sense["sense_id"].startswith("b115-") and sense["headword"] == "tien")
            self.assertIn("Académie", source["title"])
            self.assertIn("A8T0594-1935-tome2-page659", source["version"])
            self.assertNotIn("revision", source["version"])
            self.assertIn("capture line", source["span"])
        for change in ("unreviewed_publication", "incompatible_adaptation", "missing_edition"):
            with self.subTest(change=change), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                inputs = root / "inputs"
                copy_inputs(RESOURCE, inputs)
                curated = read_json(inputs / "curated-inputs.json")
                source = next(item for item in curated["sources"] if item["id"] == "b115_daf8_tien")
                if change == "unreviewed_publication":
                    source["selected_rights_review"]["selected_text_rights_status"] = "pending"
                elif change == "incompatible_adaptation":
                    source["adaptation_license"] = "CC-BY-NC-SA-4.0"
                else:
                    source["edition"] = ""
                (inputs / "curated-inputs.json").write_text(json.dumps(curated, ensure_ascii=False), encoding="utf-8")
                with self.assertRaisesRegex(ValueError, "published|publication"):
                    prepare(root / "output", source_dir=inputs)
                self.assertFalse((root / "output/core.sqlite3").exists())

    def test_reviewed_lexique_phrase_ipa_preserves_the_fixed_dataset_identity(self):
        with tempfile.TemporaryDirectory() as temporary:
            output = Path(temporary) / "prepared"
            prepare(output)
            with closing(sqlite3.connect(output / "core.sqlite3")) as connection:
                payloads = [json.loads(row[0]) for row in connection.execute("SELECT payload FROM senses")]
            phrase = next(sense for sense in payloads if sense["headword"] == "la plupart des")
            source = phrase["field_sources"]["ipa"]
            self.assertIn("Lexique 3.83", source["title"])
            self.assertIn("3.83 (edition Lexique 3.83", source["version"])
            self.assertNotIn("revision", source["version"])
            self.assertIn("capture line", source["span"])
            self.assertIn("github.com/chrplr/openlexicon/tree/298010e765c49673317aa5b5c3b068df0351725a", source["attribution"])
        for key, value in (("edition", "Lexique 3.84"), ("revid", "3.84"), ("revid", 383),
                           ("entry_language", "en")):
            with self.subTest(key=key, value=value), tempfile.TemporaryDirectory() as temporary:
                inputs = Path(temporary) / "inputs"
                copy_inputs(RESOURCE, inputs)
                curated = read_json(inputs / "curated-inputs.json")
                source = next(item for item in curated["sources"] if item["id"] == "b130_lexique383_phrase")
                source[key] = value
                (inputs / "curated-inputs.json").write_text(json.dumps(curated, ensure_ascii=False), encoding="utf-8")
                with self.assertRaisesRegex(ValueError, "(?i)dataset"):
                    prepare(Path(temporary) / "output", source_dir=inputs)
                self.assertFalse((Path(temporary) / "output/core.sqlite3").exists())

    def test_batches_90_to_119_retain_exact_frozen_membership_and_complete_fields(self):
        with io.StringIO(read_material(RESOURCE / "scope-manifest.csv").decode("utf-8-sig"), newline="") as handle:
            scope = list(csv.DictReader(handle))
        with tempfile.TemporaryDirectory() as temporary:
            report = prepare(Path(temporary) / "prepared")
            batches = {batch["issue"]: batch for batch in report["content_batches"]}
            for issue in range(90, 120):
                with self.subTest(issue=issue):
                    self.assertIn(issue, set(batches))
                    batch = batches[issue]
                    first = 451 + (issue - 90) * 50
                    expected = [(row, scope[row - 1]["word"], scope[row - 1]["lexique_cgram"])
                                for row in range(first, first + 50)]
                    self.assertEqual([(group["frozen_row"], group["headword"], group["pos"])
                                      for group in batch["groups"]], expected)
                    annotations = {97: 2, 98: 2, 99: 1, 101: 1, 102: 1, 105: 4, 106: 1, 108: 1}.get(issue, 0)
                    self.assertEqual((batch["target_groups"], batch["accepted_groups"],
                                      batch["complete_fields"], batch["annotation_exception_groups"],
                                      batch["scope_acceptance"]),
                                     (50, 50 - annotations, (50 - annotations) * 4, annotations, "passed"))
                    self.assertEqual(batch["reused_pilot_groups"], 1 if issue in (90, 119) else 0)

    def test_annotations_preserve_frozen_counts_and_batch_87_acceptance(self):
        with tempfile.TemporaryDirectory() as temporary:
            output = Path(temporary) / "prepared"
            report = prepare(output)
            admission = report["admission"]
            self.assertEqual((admission["accepted_groups"], admission["complete_fields"],
                              admission["annotation_exception_groups"]), (4062, 16248, 25))
            batch = next(row for row in report["content_batches"] if row["issue"] == 87)
            self.assertEqual((batch["target_groups"], batch["accepted_groups"], batch["complete_fields"],
                              batch["annotation_exception_groups"], batch["scope_acceptance"]),
                             (50, 49, 196, 1, "passed"))
            coverage = read_json(output.parent / f"{output.name}-report.json")["coverage"]
            annotations = [row for row in coverage["incomplete_groups"]
                           if row.get("annotation_exception_decision")]
            self.assertEqual([(row["frozen_row"], row["word"], row["lexique_cgram"])
                              for row in annotations], [annotation[:3] for annotation in ANNOTATIONS])
            self.assertTrue(all(set(row["incomplete_fields"]) == set(FIELD_NAMES) for row in annotations))
            self.assertEqual(annotations[1]["annotation_exception_decision"]["issue"],
                             "https://github.com/zardonc/lexique/issues/87")
            self.assertEqual((coverage["denominator_groups"], coverage["denominator_headwords"],
                              coverage["complete_groups"], coverage["remaining_unaccepted_groups"],
                              coverage["remaining_groups"]), (4087, 3773, 4059, 25, 28))

    def test_annotations_reject_wrong_binding_approval_or_field_count(self):
        for change in ("missing", "duplicate", "row", "headword", "pos", "owner", "issue", "fields"):
            with self.subTest(change=change), tempfile.TemporaryDirectory() as temporary:
                source = Path(temporary) / "inputs"
                copy_inputs(RESOURCE, source)
                review = read_json(source / "field-review.json")
                annotations = review["annotation_exceptions"]
                annotation = annotations[1]
                if change == "missing":
                    annotations.pop()
                elif change == "duplicate":
                    annotations[1] = annotations[0]
                elif change in ("row", "headword", "pos", "fields"):
                    key, value = {"row": ("frozen_row", 306), "headword": ("headword", "quoi"),
                                  "pos": ("pos", "PRO:rel"), "fields": ("admitted_fields", 4)}[change]
                    annotation[key] = value
                else:
                    key, value = {"owner": ("approved_by", "reviewer"),
                                  "issue": ("issue", "https://github.com/zardonc/lexique/issues/78")}[change]
                    annotation["decision"][key] = value
                (source / "field-review.json").write_text(json.dumps(review, ensure_ascii=False), encoding="utf-8")
                with self.assertRaisesRegex(ValueError, "(?i)annotation"):
                    prepare(Path(temporary) / "output", source_dir=source)
                self.assertFalse((Path(temporary) / "output/core.sqlite3").exists())

    def test_annotation_approval_dates_match_the_owner_decision_cohort(self):
        self.assertEqual(len(ANNOTATIONS), 25)
        for entry in ANNOTATIONS:
            self.assertEqual(len(entry), 5)
            self.assertRegex(entry[4], r"^\d{4}-\d{2}-\d{2}$")
        for index, wrong_date in ((0, "2026-11-19"), (14, "2026-11-18"),
                                  (15, "2026-11-19"), (16, "2026-11-19"), (17, "2026-11-19"),
                                  (18, "2026-11-21"), (19, "2026-11-21"), (20, "2026-11-21"),
                                  (21, "2026-11-21"), (22, "2026-11-21"),
                                  (23, "2026-11-23"), (24, "2026-11-23")):
            with self.subTest(index=index), tempfile.TemporaryDirectory() as temporary:
                source = Path(temporary) / "inputs"
                copy_inputs(RESOURCE, source)
                review = read_json(source / "field-review.json")
                review["annotation_exceptions"][index]["decision"]["approved_on"] = wrong_date
                (source / "field-review.json").write_text(json.dumps(review, ensure_ascii=False), encoding="utf-8")
                with self.assertRaisesRegex(ValueError, "(?i)annotation"):
                    prepare(Path(temporary) / "output", source_dir=source)
                self.assertFalse((Path(temporary) / "output/core.sqlite3").exists())

    def test_third_content_batch_keeps_all_frozen_groups_and_four_fields(self):
        expected = [
            ("sur", "PRE"), ("toi", "PRO:per"), ("ici", "ADV"),
            ("rien", "PRO:ind"), ("ma", "ADJ:pos"), ("lui", "PRO:per"),
            ("bon", "ADJ"), ("bon", "ADV"), ("bon", "NOM"), ("bon", "ONO"),
            ("là", "ADV"), ("là", "ONO"), ("suivre", "VER"),
            ("pourquoi", "ADV"), ("pourquoi", "CON"), ("parler", "NOM"),
            ("parler", "VER"), ("prendre", "VER"), ("cette", "ADJ:dem"),
            ("votre", "ADJ:pos"), ("quand", "CON"), ("son", "ADJ:pos"),
            ("son", "NOM"), ("alors", "ADV"), ("ton", "ADJ:pos"), ("ton", "NOM"),
            ("chose", "NOM"), ("par", "NOM"), ("par", "PRE"), ("croire", "VER"),
            ("aimer", "VER"), ("falloir", "VER"), ("comment", "ADV"),
            ("comment", "CON"), ("comment", "ONO"), ("très", "ADV"),
            ("ou", "CON"), ("passer", "VER"), ("penser", "VER"), ("aussi", "ADV"),
            ("jamais", "ADV"), ("même", "ADJ"), ("même", "ADV"),
            ("même", "PRO:ind"), ("attendre", "VER"), ("petit", "ADJ"),
            ("petit", "ADV"), ("petit", "NOM"), ("trouver", "VER"), ("laisser", "VER"),
        ]
        with tempfile.TemporaryDirectory() as temporary:
            output = Path(temporary) / "prepared"
            report = prepare(output)
            batch = next(item for item in report["content_batches"] if item["issue"] == 83)
            self.assertEqual((batch["target_groups"], batch["new_groups"], batch["reused_pilot_groups"],
                              batch["complete_groups"], batch["accepted_groups"]),
                             (50, 50, 0, 49, 50))
            self.assertEqual(batch["approved_specialist_exception_groups"], 1)
            self.assertEqual(batch["complete_fields"], 200)
            self.assertEqual(batch["scope_acceptance"], "passed")
            golf = next(group for group in batch["groups"] if group["frozen_row"] == 128)
            self.assertEqual(golf["everyday_sense_status"], "approved_specialist_exception")
            self.assertEqual(golf["specialist_exception_decision"]["issue"],
                             "https://github.com/zardonc/lexique/issues/83")
            with closing(sqlite3.connect(output / "core.sqlite3")) as connection:
                senses = [json.loads(row[0]) for row in connection.execute(
                    "SELECT payload FROM senses WHERE frozen_row BETWEEN 101 AND 150 ORDER BY frozen_row,sense_index")]
            self.assertEqual([(sense["headword"], sense["pos"]) for sense in senses], expected)
            self.assertEqual([sense["frozen_row"] for sense in senses], list(range(101, 151)))
            self.assertTrue(all(sense[field].strip() for sense in senses for field in FIELD_NAMES.values()))

    def test_second_content_batch_keeps_frozen_targets_and_exposes_unresolved_adjective(self):
        expected = [
            ("pour", "NOM"), ("pour", "PRE"), ("des", "ART:ind"),
            ("dire", "NOM"), ("dire", "VER"), ("pouvoir", "NOM"),
            ("pouvoir", "VER"), ("vouloir", "VER"), ("mais", "CON"),
            ("me", "PRO:per"), ("nous", "PRO:per"), ("dans", "PRE"),
            ("savoir", "NOM"), ("savoir", "VER"), ("elle", "PRO:per"),
            ("du", "ART:def"), ("y", "NOM"), ("y", "PRO:per"),
            ("bien", "ADJ"), ("bien", "ADV"), ("bien", "NOM"),
            ("où", "PRO:int"), ("où", "PRO:rel"), ("t'", "PRO:per"),
            ("voir", "VER"), ("plus", "ADV"), ("plus", "NOM"),
            ("non", "ADV"), ("te", "PRO:per"), ("mon", "ADJ:pos"),
            ("au", "ART:def"), ("avec", "PRE"), ("moi", "NOM"),
            ("moi", "PRO:per"), ("si", "ADV"), ("si", "CON"),
            ("quoi", "ADJ"), ("quoi", "PRO:int"), ("quoi", "PRO:rel"),
            ("devoir", "NOM"), ("devoir", "VER"), ("s'", "CON"),
            ("s'", "PRO:per"), ("oui", "ADV"), ("ils", "PRO:per"),
            ("comme", "ADV"), ("comme", "CON"), ("se", "PRO:per"),
            ("venir", "VER"), ("sur", "ADJ"),
        ]
        with tempfile.TemporaryDirectory() as temporary:
            output = Path(temporary) / "prepared"
            report = prepare(output)
            with closing(sqlite3.connect(output / "core.sqlite3")) as connection:
                batch = [json.loads(row[0]) for row in connection.execute(
                    "SELECT payload FROM senses WHERE frozen_row BETWEEN 51 AND 100 ORDER BY frozen_row,sense_index")]
            self.assertEqual([(sense["headword"], sense["pos"]) for sense in batch],
                             [group for group in expected if group != ("quoi", "ADJ")])
            self.assertTrue(all(sense[field].strip() for sense in batch for field in FIELD_NAMES.values()))
            content_batch = next(batch for batch in report["content_batches"] if batch["issue"] == 82)
            self.assertEqual((content_batch["target_groups"], content_batch["complete_groups"],
                              content_batch["complete_fields"], content_batch["reused_pilot_groups"], content_batch["new_groups"]),
                             (50, 49, 196, 2, 47))
            self.assertEqual([(group["headword"], group["pos"]) for group in content_batch["groups"]], expected)
            self.assertEqual(content_batch["scope_acceptance"], "passed")
            unresolved = next(group for group in content_batch["groups"] if group["frozen_row"] == 87)
            self.assertEqual(unresolved["complete_fields"], 0)
            self.assertEqual(unresolved["incomplete_fields"], list(FIELD_NAMES))
            self.assertEqual(unresolved["everyday_sense_status"], "unresolved")
            self.assertEqual(report["admission"]["accepted_groups"], 4062)
            self.assertEqual(report["admission"]["complete_fields"], 16248)
            self.assertEqual(report["admission"]["remaining_unaccepted_groups"], 25)

    def test_first_content_batch_keeps_all_fifty_frozen_word_pos_pairs(self):
        expected = [
            ("être", "AUX"), ("être", "NOM"), ("être", "VER"),
            ("avoir", "AUX"), ("avoir", "VER"), ("je", "PRO:per"),
            ("de", "PRE"), ("ne", "ADV"), ("pas", "ADV"), ("pas", "NOM"),
            ("le", "ART:def"), ("le", "PRO:per"), ("la", "ART:def"),
            ("la", "PRO:per"), ("tu", "PRO:per"), ("vous", "PRO:per"),
            ("il", "PRO:per"), ("et", "CON"), ("un", "ADJ:num"),
            ("un", "ART:ind"), ("un", "PRO:ind"), ("à", "PRE"),
            ("l'", "ART:def"), ("l'", "PRO:per"), ("qui", "PRO:int"),
            ("qui", "PRO:rel"), ("aller", "NOM"), ("aller", "VER"),
            ("les", "ART:def"), ("les", "PRO:per"), ("en", "ADV"),
            ("en", "PRE"), ("en", "PRO:per"), ("ça", "NOM"),
            ("ça", "PRO:dem"), ("faire", "VER"), ("tout", "ADJ"),
            ("tout", "ADJ:ind"), ("tout", "ADV"), ("tout", "NOM"),
            ("tout", "PRO:ind"), ("on", "PRO:per"), ("que", "PRO:int"),
            ("que", "PRO:rel"), ("une", "ADJ:num"), ("une", "ART:ind"),
            ("une", "PRO:ind"), ("ce", "ADJ:dem"), ("ce", "PRO:dem"),
            ("d'", "PRE"),
        ]
        with tempfile.TemporaryDirectory() as temporary:
            output = Path(temporary) / "prepared"
            report = prepare(output)
            with closing(sqlite3.connect(output / "core.sqlite3")) as connection:
                batch = [json.loads(row[0]) for row in connection.execute(
                    "SELECT payload FROM senses WHERE frozen_row BETWEEN 1 AND 50 ORDER BY frozen_row,sense_index")]
            self.assertEqual([(sense["headword"], sense["pos"]) for sense in batch], expected)
            self.assertTrue(all(sense[field].strip() for sense in batch for field in FIELD_NAMES.values()))
            content_batch = report["content_batches"][0]
            self.assertEqual((content_batch["issue"], content_batch["target_groups"], content_batch["complete_groups"],
                              content_batch["complete_fields"], content_batch["reused_pilot_groups"], content_batch["new_groups"]),
                             (81, 50, 49, 200, 5, 45))
            self.assertEqual([(group["headword"], group["pos"]) for group in content_batch["groups"]], expected)

    def test_missing_duplicated_or_wrongly_bound_unresolved_fields_fail_preparation(self):
        for change in ("missing", "duplicated", "wrong_group", "wrong_field", "unexplained"):
            with self.subTest(change=change), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                source = root / "inputs"
                copy_inputs(RESOURCE, source)
                review = read_json(source / "field-review.json")
                unresolved = review["unresolved_fields"]
                if change == "missing":
                    unresolved.pop()
                elif change == "duplicated":
                    unresolved[1] = unresolved[0]
                elif change == "wrong_group":
                    unresolved[0]["frozen_row"] = 88
                elif change == "wrong_field":
                    unresolved[0]["field"] = "cefr"
                else:
                    unresolved[0]["reason"] = ""
                (source / "field-review.json").write_text(json.dumps(review, ensure_ascii=False), encoding="utf-8")
                with self.assertRaisesRegex(ValueError, "(?i)unresolved"):
                    prepare(root / "output", source_dir=source)
                self.assertFalse((root / "output/core.sqlite3").exists())

    def test_approved_ca_noun_exception_completes_acceptance_without_everyday_coverage(self):
        inputs = read_json(RESOURCE / "curated-inputs.json")
        noun = next(group for group in inputs["groups"]
                    if (group["headword"], group["lexique_cgram"]) == ("ça", "NOM"))
        self.assertEqual(noun["senses"][0]["sense_id"], "ca-noun-psychoanalytic-id")
        with tempfile.TemporaryDirectory() as temporary:
            report = prepare(Path(temporary) / "prepared")
            self.assertEqual(report["content_batches"][0].get("accepted_groups"), 50,
                             "The approved specialist exception completes batch acceptance")
            self.assertEqual(report["content_batches"][0]["approved_specialist_exception_groups"], 1)
            self.assertEqual(report["content_batches"][0]["scope_acceptance"], "passed")
            self.assertEqual(report["content_batches"][0]["complete_groups"], 49,
                             "Specialist ça/NOM does not satisfy the everyday-sense requirement")
            batch_noun = next(group for group in report["content_batches"][0]["groups"]
                              if group["frozen_row"] == 34)
            self.assertEqual(batch_noun["complete_fields"], 4)
            self.assertEqual(batch_noun["everyday_sense_status"], "approved_specialist_exception")
            self.assertEqual(batch_noun["specialist_exception_decision"]["issue"],
                             "https://github.com/zardonc/lexique/issues/81")
            self.assertEqual(batch_noun["incomplete_requirements"], ["modern_everyday_sense"])
            coverage = read_json(Path(temporary) / "prepared-report.json")["coverage"]
            gap = next(group for group in coverage["incomplete_groups"] if group["frozen_row"] == 34)
            self.assertEqual((gap["word"], gap["lexique_cgram"]), ("ça", "NOM"))
            self.assertEqual(gap["incomplete_fields"], [])
            self.assertEqual(gap["incomplete_requirements"], ["modern_everyday_sense"])
            self.assertIn("psychoanalytic", gap["reason"])
            self.assertEqual(coverage["accepted_groups"], 4062)
            self.assertEqual(coverage["remaining_unaccepted_groups"], 25)
            self.assertEqual(coverage["approved_specialist_exception_groups"], 3)
            self.assertEqual(report["admission"]["everyday_sense_review"], "incomplete")
            self.assertEqual(report["admission"]["selected_scope_acceptance"], "passed")
            self.assertEqual(report["admission"]["accepted_groups"], 4062)
            self.assertEqual(report["first_release"], "incomplete")

    def test_missing_unapproved_or_wrongly_bound_specialist_exception_fails_admission(self):
        for change in ("missing", "unapproved", "wrong_issue", "wrong_binding", "wrong_group", "wrong_plural_approval", "unexplained"):
            with self.subTest(change=change), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                source = root / "inputs"
                copy_inputs(RESOURCE, source)
                review = read_json(source / "field-review.json")
                usage = next(row for row in review["usage"] if row["sense_id"] == "ca-noun-psychoanalytic-id")
                if change == "missing":
                    del usage["specialist_exception_decision"]
                elif change == "unapproved":
                    usage["specialist_exception_decision"]["approved_by"] = "reviewer"
                elif change == "wrong_issue":
                    usage["specialist_exception_decision"]["issue"] = "https://github.com/zardonc/lexique/issues/78"
                elif change == "wrong_binding":
                    usage["frozen_row"] = 35
                elif change == "wrong_group":
                    pronoun = next(row for row in review["usage"] if row["frozen_row"] == 35)
                    pronoun["everyday_sense_status"] = "approved_specialist_exception"
                    pronoun["everyday_sense_reason"] = usage["everyday_sense_reason"]
                    pronoun["specialist_exception_decision"] = usage["specialist_exception_decision"]
                elif change == "wrong_plural_approval":
                    plural = next(row for row in review["usage"] if row["frozen_row"] == 3128)
                    plural["specialist_exception_decision"]["issue"] = "https://github.com/zardonc/lexique/issues/83"
                else:
                    del usage["specialist_exception_decision"]["decision"]
                (source / "field-review.json").write_text(json.dumps(review, ensure_ascii=False), encoding="utf-8")
                with self.assertRaisesRegex(ValueError, "specialist exception"):
                    prepare(root / "output", source_dir=source)
                self.assertFalse((root / "output/core.sqlite3").exists())

    def test_missing_invalid_or_unexplained_everyday_review_fails_admission(self):
        for change in ("missing", "invalid", "unexplained"):
            with self.subTest(change=change), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                source = root / "inputs"
                copy_inputs(RESOURCE, source)
                review = read_json(source / "field-review.json")
                usage = next(row for row in review["usage"] if row["sense_id"] == "ca-noun-psychoanalytic-id")
                if change == "missing":
                    del usage["everyday_sense_status"]
                elif change == "invalid":
                    usage["everyday_sense_status"] = "pending"
                else:
                    del usage["everyday_sense_reason"]
                (source / "field-review.json").write_text(json.dumps(review, ensure_ascii=False), encoding="utf-8")
                with self.assertRaisesRegex(ValueError, "everyday-sense"):
                    prepare(root / "output", source_dir=source)
                self.assertFalse((root / "output/core.sqlite3").exists())

    def test_repeat_preparation_preserves_verified_resource_timestamps(self):
        with tempfile.TemporaryDirectory() as temporary:
            output = Path(temporary) / "prepared"
            first = prepare(output)
            for path in output.iterdir():
                os.utime(path, ns=(1_700_000_000_000_000_000, 1_700_000_000_000_000_000))
            before = {path.name: (path.read_bytes(), path.stat().st_mtime_ns) for path in output.iterdir()}
            self.assertEqual(prepare(output), first)
            self.assertEqual({path.name: (path.read_bytes(), path.stat().st_mtime_ns)
                              for path in output.iterdir()}, before)
            (output / "core.sqlite3").write_bytes(b"damaged generated resource")
            self.assertEqual(prepare(output), first)
            self.assertEqual((output / "core.sqlite3").read_bytes(), before["core.sqlite3"][0])

    def test_preparation_is_reproducible_and_binds_all_reviewed_fields_to_frozen_groups(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            report = prepare(root / "first")
            second = prepare(root / "second")
            self.assertEqual(report["sqlite_sha256"], second["sqlite_sha256"])
            self.assertEqual((root / "first/core.sqlite3").read_bytes(), (root / "second/core.sqlite3").read_bytes())
            self.assertEqual(report["admission"]["complete_groups"], 4059)
            self.assertEqual(report["admission"]["complete_fields"], 16248)
            self.assertEqual(report["admission"]["remaining_groups"], 28)
            curated = read_json(RESOURCE / "curated-inputs.json")
            material_limits = " ".join(curated["material_limits"])
            admission = report["admission"]
            self.assertIn(f"{admission['complete_senses']} selected senses in {admission['accepted_groups']} frozen groups;",
                          material_limits)
            self.assertIn(f"{admission['complete_groups']} everyday groups", material_limits)
            self.assertIn(f"leaving {admission['remaining_unaccepted_groups']:,} of "
                          f"{admission['complete_groups'] + admission['remaining_groups']:,} groups unaccepted", material_limits)
            self.assertIn(f"{admission['complete_groups']} complete and {admission['remaining_groups']:,} incomplete groups",
                          material_limits)
            self.assertIn(f"All {admission['complete_fields']} fields", material_limits)
            self.assertFalse(report["learner_acceptance"]["accepted"])
            with closing(sqlite3.connect((root / "first/core.sqlite3").as_uri() + "?mode=ro", uri=True)) as connection:
                senses = [json.loads(row[0]) for row in connection.execute("SELECT payload FROM senses ORDER BY frozen_row,sense_index")]
                self.assertEqual([row["frozen_row"] for row in senses],
                                 [row for row in range(1, 4088) if row not in ANNOTATION_ROWS])
                self.assertEqual([row["pos"] for row in senses[:5]], ["AUX", "NOM", "VER", "AUX", "VER"])
                self.assertIn("all pronominal verbs", senses[0]["meaning_en"])
                self.assertIn("past participle", senses[3]["meaning_en"])
                self.assertIn("être", senses[3]["meaning_en"])
                self.assertEqual(dict(connection.execute("SELECT query,headword FROM aliases")),
                                 {"cœur": "coeur", "aujourd’hui": "aujourd'hui", "l’": "l'", "d’": "d'",
                                  "t’": "t'", "s’": "s'", "œil": "oeil", "OK": "ok", "d’autres": "d'autres",
                                  "d’abord": "d'abord", "l’un": "l'un"})
                reviewed = read_json(RESOURCE / "field-review.json")
                by_id = {sense["sense_id"]: sense for sense in senses}
                for field in reviewed["fields"]:
                    sense = by_id[field["sense_id"]]
                    self.assertEqual(sense[FIELD_NAMES[field["field"]]], field["accepted_text"])
                    source = sense["field_sources"][FIELD_NAMES[field["field"]]]
                    self.assertEqual(source["source_url"], field["exact_source"]["url"])
                    self.assertIn(str(field["exact_source"]["line_1_based"]), source["span"])
                with self.assertRaises(sqlite3.OperationalError):
                    connection.execute("DELETE FROM senses")
                meta_source = json.loads(
                    connection.execute("SELECT value FROM metadata WHERE key = 'source'").fetchone()[0]
                )
                self.assertIn("FranceTerme", meta_source["attribution"])
                self.assertIn("Licence Ouverte 1.0", meta_source["attribution"])
                batch_153 = [sense for sense in senses if 3601 <= sense["frozen_row"] <= 3650]
                self.assertEqual(len(batch_153), 50)
                for sense in batch_153:
                    ipa_mod = sense["field_sources"]["ipa"]["modification"]
                    if sense["frozen_row"] == 3613:
                        self.assertIn("for vôtres the component is isolated from les vôtres", ipa_mod)
                    else:
                        self.assertNotIn("vôtres", ipa_mod)
                        self.assertEqual(
                            ipa_mod,
                            "One recorded isolated-headword IPA variant selected; slashes added; no liaison, audio or media copied.",
                        )
            measurements = report["measurements"]
            self.assertLessEqual(report["sqlite_bytes"], report["limits"]["resource_bytes"])
            expected_raw = sum(len(read_material(RESOURCE / name)) for name in (*MATERIALS, "input-checksums.json"))
            expected_bundled = sum(
                path.stat().st_size for path in (root / "first").iterdir()
                if path.name not in ("core.sqlite3", "report.json")
            )
            self.assertEqual(measurements["raw_inputs_bytes"], expected_raw)
            self.assertEqual(measurements["bundled_materials_bytes"], expected_bundled)
            self.assertEqual(
                measurements["installed_core_bytes_excluding_report"],
                measurements["read_only_sqlite_bytes"] + expected_bundled,
            )
            coverage = read_json(root / "first-report.json")["coverage"]
            self.assertEqual(len(coverage["incomplete_groups"]), 28)
            self.assertTrue(all(set(group["incomplete_fields"]) == set(FIELD_NAMES)
                                for group in coverage["incomplete_groups"] if group["frozen_row"] not in {34, 128, 3128}))
            self.assertIn("COPYING", report["inputs"])
            self.assertIn("LICENSE-FranceTerme.pdf", report["inputs"])
            self.assertNotIn("core_pilot.py", report["inputs"])
            self.assertIn("LEXIQUE-UPSTREAM-README.txt", report["inputs"])

    def test_incomplete_unreviewed_or_wrongly_bound_fields_never_produce_a_resource(self):
        for change in ("missing", "unreviewed", "binding"):
            with self.subTest(change=change), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                source = root / "inputs"
                copy_inputs(RESOURCE, source)
                value = read_json(source / "curated-inputs.json")
                if change == "missing":
                    del value["groups"][0]["senses"][0]["fields"]["chinese"]
                elif change == "unreviewed":
                    value["groups"][0]["senses"][0]["fields"]["chinese"]["independent_review"] = "pending"
                else:
                    value["groups"][0]["lexique_cgram"] = "VER"
                (source / "curated-inputs.json").write_text(json.dumps(value, ensure_ascii=False), encoding="utf-8")
                with self.assertRaisesRegex(ValueError, "field|reviewed|scope"):
                    prepare(root / "output", source_dir=source)
                self.assertFalse((root / "output/core.sqlite3").exists())

    def test_missing_legal_material_or_changed_spelling_evidence_fails_admission(self):
        for change in ("license", "franceterme_license", "redirect"):
            with self.subTest(change=change), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                source = root / "inputs"
                copy_inputs(RESOURCE, source)
                if change == "license":
                    (source / "COPYING").unlink()
                elif change == "franceterme_license":
                    (source / "LICENSE-FranceTerme.pdf").unlink()
                else:
                    value = read_json(source / "curated-inputs.json")
                    value["spelling_relations"][1]["source_span"]["raw_source_excerpt"] = "#"
                    (source / "curated-inputs.json").write_text(json.dumps(value, ensure_ascii=False), encoding="utf-8")
                with self.assertRaises(ValueError):
                    prepare(root / "output", source_dir=source)
                self.assertFalse((root / "output/core.sqlite3").exists())


if __name__ == "__main__":
    unittest.main()
