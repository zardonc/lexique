import json
import sqlite3
import tempfile
import unittest
from contextlib import closing
from pathlib import Path

from core_pilot import prepare


SOURCE = {
    "title": "FLELex / CEFR", "version": "2026-12-29",
    "attribution": "UCLouvain CENTAL", "source_url": "https://cental.uclouvain.be/cefrlex/flelex/",
    "license": "CC BY-NC-SA 4.0", "license_url": "https://creativecommons.org/licenses/by-nc-sa/4.0/",
    "span": "être / VER / A1", "modification": "Selected grade; Anki export checked against CEFR by the user.",
}
EXAMPLE_SOURCE = {**SOURCE, "title": "Lexique selected core definition",
                  "license": "CC BY-SA 4.0", "license_url": "https://creativecommons.org/licenses/by-sa/4.0/",
                  "modification": "New example illustrating the admitted compound-tense definition."}


def content():
    return {"format_version": 1, "content_version": "core-content-303-v1", "senses": [{
        "sense_id": "etre-aux-compound-tense", "level": {"value": "A1", "source": SOURCE},
        "examples": [{"fr": "Elle est arrivée ce matin.", "zh": "她今天早上到了。",
                      "en": "She arrived this morning.", "source": EXAMPLE_SOURCE}],
        "review_status": "checked",
    }]}


class CoreContentTests(unittest.TestCase):
    def test_prepared_resource_exposes_content_without_changing_saved_core_shape(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            source = root / "content.json"
            source.write_text(json.dumps(content(), ensure_ascii=False), encoding="utf-8")
            for name in ("README.md", "NOTICES.md"):
                (root / name).write_text("Core content source and license notice.\n", encoding="utf-8")
            report = prepare(root / "prepared", content_path=source)
            with closing(sqlite3.connect(root / "prepared/core.sqlite3")) as connection:
                payload = json.loads(connection.execute(
                    "SELECT payload FROM core_content WHERE sense_id=?", ("etre-aux-compound-tense",)
                ).fetchone()[0])
                self.assertEqual(payload["level"]["value"], "A1")
                self.assertEqual(payload["examples"][0]["fr"], "Elle est arrivée ce matin.")
                core = json.loads(connection.execute(
                    "SELECT payload FROM senses WHERE frozen_row=1 AND sense_index=1"
                ).fetchone()[0])
                self.assertEqual(core["sense_id"], "etre-aux-compound-tense")
                self.assertNotIn("level", core)
                self.assertNotIn("examples", core)
            self.assertEqual(report["content"]["sense_count"], 1)
            self.assertEqual(report["content"]["example_count"], 1)
            self.assertEqual((root / "prepared/CORE-CONTENT-NOTICES.md").read_text(encoding="utf-8"),
                             "Core content source and license notice.\n")

    def test_invalid_content_preserves_the_existing_resource(self):
        for change in ("binding", "grade", "provenance", "review"):
            with self.subTest(change=change), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                value = content()
                sense = value["senses"][0]
                if change == "binding":
                    sense["sense_id"] = "not-an-admitted-sense"
                elif change == "grade":
                    sense["level"]["value"] = "B3"
                elif change == "provenance":
                    sense["examples"][0]["source"] = {"title": "missing source"}
                else:
                    sense["review_status"] = "pending"
                source = root / "content.json"
                source.write_text(json.dumps(value, ensure_ascii=False), encoding="utf-8")
                target = root / "prepared"
                target.mkdir()
                old = target / "core.sqlite3"
                old.write_bytes(b"existing-resource")
                with self.assertRaises(ValueError):
                    prepare(target, content_path=source)
                self.assertEqual(old.read_bytes(), b"existing-resource")


if __name__ == "__main__":
    unittest.main()
