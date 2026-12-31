"""Resource-boundary checks for the exact issue #89 content handoff."""


import csv
import io
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import unittest

import core_pilot
from core_pilot import prepare
from core_batch_test_helpers import copy_core_inputs

ROOT = Path(__file__).resolve().parents[1]
RESOURCE = ROOT / "resources/core-pilot-79"


class Batch89Tests(unittest.TestCase):
    def test_every_frozen_group_has_its_own_selected_use(self):
        with io.StringIO(core_pilot.read_material(RESOURCE / "scope-manifest.csv").decode("utf-8-sig"), newline="") as handle:
            scope = list(csv.DictReader(handle))
        curated = json.loads(core_pilot.read_material(RESOURCE / "curated-inputs.json").decode("utf-8"))
        groups = {group["frozen_row"]: group for group in curated["groups"]}
        for row in range(401, 451):
            with self.subTest(row=row):
                self.assertIn(row, groups)
                group = groups[row]
                self.assertEqual((group["headword"], group["lexique_cgram"]),
                                 (scope[row - 1]["word"], scope[row - 1]["lexique_cgram"]))
                self.assertTrue(group["senses"])
                for sense in group["senses"]:
                    self.assertEqual(set(sense["fields"]), {"french_definition", "ipa", "english", "chinese"})

    def test_pending_fields_cannot_be_prepared_as_admitted_content(self):
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Path(temporary) / "inputs"
            copy_core_inputs(RESOURCE, fixture)
            path = fixture / "curated-inputs.json"
            curated = json.loads(path.read_text(encoding="utf-8"))
            next(source for source in curated["sources"] if source["id"].startswith("b89_"))["selected_text_review"] = "pending"
            path.write_text(json.dumps(curated, ensure_ascii=False), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "Unreviewed field source"):
                prepare(Path(temporary) / "resource", source_dir=fixture)

    def test_reused_rows_are_preserved(self):
        base = "42c720556fd1195cca39ba704761877d1c0df48a"
        original_text = subprocess.check_output(
            ["git", "show", f"{base}:resources/core-pilot-79/curated-inputs.json"], cwd=ROOT).decode("utf-8")
        current_text = core_pilot.read_material(RESOURCE / "curated-inputs.json").decode("utf-8")
        for row in (422, 423):
            records = []
            for document in (original_text, current_text):
                start = re.search(r'(?m)^    \{\n      "frozen_row": ' + str(row) + ',', document).start() + 4
                _, end = json.JSONDecoder().raw_decode(document, start)
                records.append(document[start:end])
            self.assertEqual(*records, f"Reused row {row} was reformatted or changed")


if __name__ == "__main__":
    unittest.main()
