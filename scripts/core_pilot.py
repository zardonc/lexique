"""Prepare the independently reviewed D2 core content and its real notices."""

import argparse
import csv
import hashlib
import json
import io
import re
from pathlib import Path
import shutil
import sqlite3
import subprocess
import tempfile
import unicodedata
import zipfile
from urllib.parse import urlsplit


ROOT = Path(__file__).resolve().parents[1]
RESOURCE = ROOT / "resources/core-pilot-79"
ANNOTATIONS = (
    (87, "quoi", "ADJ", 82, "2026-11-18"), (305, "dont", "PRO:int", 87, "2026-11-18"),
    (816, "t", "PRO:per", 97, "2026-11-18"), (849, "c", "PRO:dem", 97, "2026-11-18"),
    (859, "l", "ART:def", 98, "2026-11-18"), (860, "l", "PRO:per", 98, "2026-11-18"),
    (934, "i", "ADJ:num", 99, "2026-11-18"),
    (1005, "m", "PRO:per", 101, "2026-11-19"), (1051, "s", "PRO:per", 102, "2026-11-19"),
    (1208, "quiconque", "PRO:int", 105, "2026-11-19"), (1218, "qu", "CON", 105, "2026-11-19"),
    (1219, "qu", "PRO:int", 105, "2026-11-19"), (1220, "qu", "PRO:rel", 105, "2026-11-19"),
    (1300, "d", "PRE", 106, "2026-11-19"), (1386, "nulle", "PRO:ind", 108, "2026-11-19"),
    (2560, "oublie", "NOM", 132, "2026-11-21"), (2626, "r", "ADV", 133, "2026-11-21"),
    (2792, "man", "NOM", 136, "2026-11-21"), (3098, "damoiseau", "NOM", 142, "2026-11-22"),
    (3783, "ya", "NOM", 156, "2026-11-23"), (3885, "cm", "NOM", 158, "2026-11-23"),
    (3922, "haver", "VER", 159, "2026-11-23"), (3944, "da", "ONO", 159, "2026-11-23"),
    (3953, "rex", "NOM", 160, "2026-11-26"), (4057, "ais", "NOM", 162, "2026-11-26"),
)
ANNOTATION_ROWS = tuple(entry[0] for entry in ANNOTATIONS)
ROWS = tuple(row for row in range(1, 4088) if row not in ANNOTATION_ROWS)
FIELDS = {"french_definition": "definition_fr", "ipa": "ipa", "english": "meaning_en", "chinese": "meaning_zh"}
LANGUAGES = {"french_definition": "fr", "ipa": "und", "english": "en", "chinese": "zh"}
MATERIALS = (
    "COPYING", "curated-inputs.json", "field-review.json", "MEMBERSHIP-NOTICES.txt",
    "scope-manifest.csv", "selected-source-context.json", "selected-source-excerpts.json",
    "LEXIQUE-UPSTREAM-README.txt", "lexique-provenance.json", "README.md", "NOTICES.md",
    "LICENSE-FranceTerme.pdf", "noun-genders.json",
)
ARCHIVED_MATERIALS = (
    "curated-inputs.json", "field-review.json", "selected-source-context.json",
    "selected-source-excerpts.json", "noun-genders.json", "scope-manifest.csv",
    "lexique-provenance.json", "input-checksums.json",
)
RUNTIME_MATERIALS = tuple(name for name in MATERIALS if name not in ARCHIVED_MATERIALS)
RUNTIME_INPUTS = {*RUNTIME_MATERIALS, "LICENSE-MIT", "SOURCE-ARCHIVE.json", "builtin-cefr.json"}


def read_material(path):
    path = Path(path)
    if path.is_file() or path.name not in ARCHIVED_MATERIALS:
        return path.read_bytes()
    with zipfile.ZipFile(path.parent / "source-evidence.zip") as archive:
        return archive.read(path.name)


def apply_human_review(rows, review):
    if review is None:
        return
    if review.get("policy") != "lexique_then_candidate_else_omit" or not review.get("reviewer") or not review.get("reviewed_on"):
        raise ValueError("Invalid noun-gender human review")
    by_id = {row["sense_id"]: row for row in rows}
    seen = set()
    for decision in review["decisions"]:
        identity = decision["sense_id"]
        if identity in seen or identity not in by_id:
            raise ValueError("Duplicate or unbound noun-gender review decision")
        seen.add(identity)
        row = by_id[identity]
        if row["review_status"] not in ("pending_independent_human_review", "human_reviewed"):
            raise ValueError("Human review must apply only to residual noun decisions")
        if any(row[key] != decision[key] for key in ("lexique_gender", "candidate_gender")):
            raise ValueError("Noun-gender reviewed columns changed; a new decision is required")
        value = row["lexique_gender"] if row["lexique_gender"] is not None else row["candidate_gender"]
        if value not in (None, "m", "f", "mf"):
            raise ValueError("Invalid reviewed noun gender")
        row["gender"] = value
        row["review_status"] = "human_reviewed"
        selected = "Lexique" if row["lexique_gender"] is not None else "Candidate" if value is not None else "neither column"
        row["rationale"] = f"{review['reviewer']} approved the column policy; selected {selected}."


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"Duplicate JSON field: {key}")
        result[key] = value
    return result


def read_json(path):
    try:
        return json.loads(read_material(path).decode("utf-8"), object_pairs_hook=unique_object,
                          parse_constant=lambda value: (_ for _ in ()).throw(ValueError(f"Invalid JSON number: {value}")))
    except (OSError, KeyError, zipfile.BadZipFile, UnicodeDecodeError, json.JSONDecodeError) as error:
        raise ValueError(f"Invalid or missing curated material {path.name}: {error}") from error


def text(value, context, maximum=20_000):
    if not isinstance(value, str) or not value.strip() or len(value) > maximum or any(unicodedata.category(char) == "Cc" for char in value):
        raise ValueError(f"Invalid {context}: require 1–{maximum} characters without controls")
    return value


def web_url(value, context):
    text(value, context)
    parsed = urlsplit(value)
    if parsed.scheme not in ("http", "https") or not parsed.hostname or any(char.isspace() for char in value):
        raise ValueError(f"Invalid HTTP/HTTPS {context}")
    return value


def compact(value):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"), allow_nan=False)


def digest(path):
    return hashlib.sha256(read_material(path)).hexdigest()


def load_inputs(source_dir):
    for name in (*MATERIALS, "input-checksums.json"):
        if not (source_dir / name).is_file() and not (name in ARCHIVED_MATERIALS and (source_dir / "source-evidence.zip").is_file()):
            raise ValueError(f"Missing curated material: {name}")
    curated = read_json(source_dir / "curated-inputs.json")
    reviewed = read_json(source_dir / "field-review.json")
    with io.StringIO(read_material(source_dir / "scope-manifest.csv").decode("utf-8-sig"), newline="") as handle:
        reader = csv.DictReader(handle)
        if reader.fieldnames != ["word", "lexique_cgram", "subtitle_lemma_per_million", "subtitle_pos_per_million"]:
            raise ValueError("Invalid frozen scope columns")
        scope = list(reader)
    if len(scope) != 4087 or len({row["word"] for row in scope}) != 3773 or len({(row["word"], row["lexique_cgram"]) for row in scope}) != 4087:
        raise ValueError("Invalid frozen scope denominator or identities")
    if curated.get("schema") != "lexique-core-pilot-curation-1" or curated.get("content_license") != "CC-BY-SA-4.0":
        raise ValueError("Invalid curated schema or content licence")
    if curated.get("scope_denominator_groups") != 4087 or curated.get("scope_denominator_headwords") != 3773:
        raise ValueError("Curated scope denominator changed")
    if reviewed.get("kind") != "separate_independent_field_review" or not reviewed.get("independence"):
        raise ValueError("A separate independent field review is required")
    annotations = reviewed.get("annotation_exceptions", [])
    if [(entry.get("frozen_row"), entry.get("headword"), entry.get("pos")) for entry in annotations] != [
        entry[:3] for entry in ANNOTATIONS
    ]:
        raise ValueError("Annotation exceptions must retain their exact approved frozen identities")
    for entry, (_, _, _, issue, approved_on) in zip(annotations, ANNOTATIONS, strict=True):
        decision = entry.get("decision", {})
        if entry.get("admitted_fields") != 0 or decision.get("issue") != f"https://github.com/zardonc/lexique/issues/{issue}" or decision.get("approved_by") != "project_owner" or decision.get("approved_on") != approved_on:
            raise ValueError("Annotation exception requires the owner's matching issue approval and zero fields")
        text(decision.get("decision"), "annotation exception decision")
    groups = curated.get("groups", [])
    genders = read_json(source_dir / "noun-genders.json")
    if genders.get("schema") != "lexique-core-noun-genders-1" or genders.get("content_license") != "CC-BY-SA-4.0":
        raise ValueError("Invalid noun-gender evidence schema or licence")
    gender_rows = {row["sense_id"]: row for row in genders["rows"]}
    if len(gender_rows) != 2134 or len(gender_rows) != len(genders["rows"]):
        raise ValueError("Noun-gender evidence must cover exactly 2,134 admitted noun senses")
    gender_review = genders.get("human_review")
    expected_genders = [dict(row) for row in genders["rows"]]
    apply_human_review(expected_genders, gender_review)
    reviewed_ids = {decision["sense_id"] for decision in gender_review["decisions"]} if gender_review else set()
    for row, expected in zip(genders["rows"], expected_genders, strict=True):
        if (row["gender"], row["review_status"]) != (expected["gender"], expected["review_status"]) or (row["review_status"] == "human_reviewed" and row["sense_id"] not in reviewed_ids):
            raise ValueError("Noun gender differs from its recorded human review")
    lexique_source = read_json(source_dir / "lexique-provenance.json")
    if [group.get("frozen_row") for group in groups] != list(ROWS):
        raise ValueError("Admitted frozen scope rows changed")
    sources = {source["id"]: source for source in curated["sources"]}
    if len(sources) != len(curated["sources"]):
        raise ValueError("Duplicate field source identity")
    for source in sources.values():
        publication = source.get("source_frame") == "fixed_publication_edition_capture"
        dataset = source.get("source_frame") == "fixed_licensed_dataset_capture"
        content_license = "Public-domain-original;CC-BY-SA-4.0-adaptation" if publication else "CC-BY-SA-4.0"
        if source.get("content_license") != content_license or source.get("selected_text_review") != "passed_for_selected_spans":
            raise ValueError("Unreviewed field source or incompatible licence")
        for name in ("fixed_url", "history_url", "license_url"):
            web_url(source[name], f"field source {name}")
        text(source["attribution"], "field source attribution")
        if publication:
            if source.get("adaptation_license") != "CC-BY-SA-4.0" or source.get("selected_rights_review", {}).get("selected_text_rights_status") != "passed_at_selected_text_boundary":
                raise ValueError("Unreviewed publication or incompatible published adaptation licence")
            text(source.get("edition"), "published field source edition", 200)
            text(source.get("revid"), "published field source version", 200)
        elif dataset:
            if (source.get("edition"), source.get("revid"), source.get("entry_language")) != ("Lexique 3.83", "3.83", "fr"):
                raise ValueError("Invalid fixed Lexique dataset edition, version or language")
        elif not isinstance(source["revid"], int) or isinstance(source["revid"], bool) or source["revid"] <= 0:
            raise ValueError("Invalid fixed field source version")
    field_reviews = {(field["sense_id"], field["field"]): field for field in reviewed["fields"]}
    usage_reviews = {usage["sense_id"]: usage for usage in reviewed["usage"]}
    if len(field_reviews) != len(ROWS) * 4 or len(usage_reviews) != len(ROWS):
        raise ValueError("Independent field review is incomplete or duplicated")
    selected = []
    scope_gaps = {}
    seen = set()
    for group in groups:
        original = scope[group["frozen_row"] - 1]
        if (group["headword"], group["lexique_cgram"], group["subtitle_lemma_per_million"], group["subtitle_pos_per_million"]) != tuple(original.values()):
            raise ValueError("A selected field is bound to the wrong frozen scope group")
        if unicodedata.normalize("NFC", group["headword"]) != group["headword"]:
            raise ValueError("Frozen scope spelling must remain NFC")
        if not group.get("senses"):
            raise ValueError("An admitted group is missing its complete four-field sense")
        for index, sense in enumerate(group["senses"], 1):
            identity = sense["sense_id"]
            if identity in seen:
                raise ValueError("Duplicate selected sense identity")
            seen.add(identity)
            usage = usage_reviews[identity]
            if sense.get("independent_review") != "passed_after_exact_accepted_replacements" or usage["accepted_usage_quality_status"] != "passed":
                raise ValueError("A selected sense is not independently reviewed")
            if (sense["use"], sense["use_language"], sense["source_headword"]) != (usage["accepted_usage"], usage["language"], usage["source_headword"]):
                raise ValueError("Selected usage differs from the independently reviewed wording")
            status = usage.get("everyday_sense_status")
            if status not in ("passed", "unresolved", "approved_specialist_exception"):
                raise ValueError("An explicit everyday-sense review is required")
            if status != "passed":
                scope_gaps[group["frozen_row"]] = {
                    "everyday_sense_status": status,
                    "incomplete_requirements": ["modern_everyday_sense"],
                    "reason": text(usage.get("everyday_sense_reason"), "non-everyday-sense reason"),
                }
            if status == "approved_specialist_exception":
                approved_issue = {
                    (34, "ça", "NOM", "ca-noun-psychoanalytic-id"): 81,
                    (128, "par", "NOM", "par-noun-golf-standard-strokes"): 83,
                    (3128, "pars", "NOM", "b143-3128-pars-nom-golf-standard-counts"): 143,
                }.get((group["frozen_row"], group["headword"], group["lexique_cgram"], identity))
                if approved_issue is None or (
                    usage.get("frozen_row"), usage.get("headword"), usage.get("pos")
                ) != (group["frozen_row"], group["headword"], group["lexique_cgram"]):
                    raise ValueError("The specialist exception applies only to the approved frozen noun and sense")
                decision = usage.get("specialist_exception_decision")
                if not isinstance(decision, dict) or decision.get("issue") != f"https://github.com/zardonc/lexique/issues/{approved_issue}" or decision.get("approved_by") != "project_owner":
                    raise ValueError("The specialist exception requires the project owner's matching issue approval")
                text(decision.get("approved_on"), "specialist exception approval date", 32)
                text(decision.get("decision"), "specialist exception decision")
                scope_gaps[group["frozen_row"]]["specialist_exception_decision"] = decision
            if sense.get("cefr") is not None or set(sense.get("fields", {})) != set(FIELDS):
                raise ValueError("A selected sense requires exactly four complete fields and no inferred CEFR")
            payload = {"sense_id": text(identity, "sense identity", 128), "frozen_row": group["frozen_row"],
                       "headword": text(group["headword"], "frozen headword", 200),
                       "source_headword": text(sense["source_headword"], "source headword", 200),
                       "pos": group["lexique_cgram"], "usage": text(sense["use"], "selected usage")}
            provenance = {}
            for name, target in FIELDS.items():
                field = sense["fields"][name]
                review = field_reviews[identity, name]
                source = sources[field["source_id"]]
                span = field["source_span"]
                if field.get("independent_review") != "passed" or review["accepted_text_quality_status"] != "passed" or review["rights_eligibility_status"] != "passed_at_selected_text_boundary":
                    raise ValueError("A selected field is not independently reviewed or rights-eligible")
                if field.get("content_license") != "CC-BY-SA-4.0" or field.get("language") != LANGUAGES[name]:
                    raise ValueError("Incorrect field language or licence")
                if (field["text"], group["frozen_row"], group["headword"], group["lexique_cgram"]) != (review["accepted_text"], review["frozen_row"], review["headword"], review["pos"]):
                    raise ValueError("Selected field differs from its independently reviewed text or frozen scope")
                exact = review["exact_source"]
                if (source["revid"], source["fixed_url"], field["source_id"], span["line_1_based"], span["raw_source_excerpt"]) != (exact["revid"], exact["url"], exact["source_id"], exact["line_1_based"], exact["reviewed_excerpt"]):
                    raise ValueError("Selected field source span differs from the independent review")
                payload[target] = text(field["text"], f"selected {name} field", 200 if name == "ipa" else 20_000)
                publication = source.get("source_frame") == "fixed_publication_edition_capture"
                captured = publication or source.get("source_frame") == "fixed_licensed_dataset_capture"
                edition = source.get("platform", source["edition"] if captured else "Wiktionnaire" if source["edition"] == "fr" else "Wiktionary")
                provenance[target] = {
                    "title": f"{edition} — {source['title']}",
                    "version": f"{source['revid']} (edition {source['edition']}; capture {source['timestamp']})" if captured else f"revision {source['revid']} ({source['timestamp']})",
                    "attribution": f"{source['attribution']}; edition source: {source['fixed_url']}; recorded adaptations by Lexique contributors" if captured else f"{source['attribution']}; author history: {source['history_url']}; recorded adaptations by Lexique contributors",
                    "source_url": source["fixed_url"], "license": "CC BY-SA 4.0", "license_url": source["license_url"],
                    "span": f"Fixed {'capture' if captured else 'wikitext'} line {span['line_1_based']}; exact selected excerpt in selected-source-excerpts.json",
                    "modification": text(field["modification"], "field modification notice"),
                }
                if source.get("source_frame") == "fixed_licensed_dataset_capture":
                    provenance[target]["attribution"] += f"; dataset credits: {source['history_url']}"
            payload["field_sources"] = provenance
            if group["lexique_cgram"] == "NOM":
                gender = gender_rows.pop(identity)
                gender_source = sources[gender["source_id"]]
                if (gender["frozen_row"], gender["headword"], gender["revid"], gender["fixed_url"]) != (
                    group["frozen_row"], group["headword"], gender_source["revid"], gender_source["fixed_url"]
                ) or gender["source_id"] not in {sense["fields"][name]["source_id"] for name in ("ipa", "french_definition")}:
                    raise ValueError("Noun gender differs from its frozen identity or fixed source")
                if gender["review_status"] not in ("deterministic_agreement", "pending_independent_human_review", "human_reviewed"):
                    raise ValueError("Invalid noun-gender review status")
                if gender["gender"] is not None:
                    markers = set(re.findall(r"\{\{\s*(m|f|mf)(?:\|[^}]*)?\}\}", gender["raw_header"]))
                    human_reviewed = gender["review_status"] == "human_reviewed"
                    if gender["gender"] not in ("m", "f", "mf") or (not human_reviewed and (gender["review_status"] != "deterministic_agreement" or markers != {gender["gender"]} or gender["gender"] == "mf")):
                        raise ValueError("Unreviewed or unsupported noun gender cannot enter the core resource")
                    payload["gender"] = gender["gender"]
                    provenance["gender"] = {**provenance["ipa"], "source_url": gender["fixed_url"],
                        "span": f"Fixed wikitext line {gender['line_1_based']}; exact header in noun-genders.json",
                        "modification": "Extracted explicit grammatical gender for the selected noun sense; Lexique 3.83 cross-check."}
                    if human_reviewed:
                        if gender["lexique_gender"] is not None:
                            provenance["gender"] = {key: lexique_source[key] for key in ("title", "version", "attribution", "source_url", "license", "license_url")}
                            provenance["gender"]["span"] = "Lexique383.tsv NOM genre; lemma, same-stem plural or surface-form mapping recorded in noun-genders.json"
                        provenance["gender"]["modification"] = f"{gender_review['reviewer']} reviewed on {gender_review['reviewed_on']}: Lexique when nonnull, otherwise the selected fixed-header Candidate; omit when both are null."
            selected.append((group["frozen_row"], index, group["headword"], payload))
    if gender_rows:
        raise ValueError("Noun-gender evidence includes unbound senses")
    if len(selected) != len(ROWS) or len(seen) != len(ROWS):
        raise ValueError("Admitted selected-sense scope changed")
    unresolved = reviewed.get("unresolved_fields", [])
    if len(unresolved) != len(ANNOTATIONS) * 4:
        raise ValueError("Approved annotation rows require four explicit unresolved fields each")
    for field in unresolved:
        row = field["frozen_row"]
        if not isinstance(row, int) or isinstance(row, bool) or row not in ANNOTATION_ROWS or (field["headword"], field["pos"]) != (scope[row - 1]["word"], scope[row - 1]["lexique_cgram"]) or field["field"] not in FIELDS:
            raise ValueError("Unresolved field is bound to an admitted or incorrect frozen group")
        gap = scope_gaps.setdefault(row, {
            "everyday_sense_status": "unresolved", "incomplete_fields": [],
            "incomplete_requirements": ["same_pos_source_binding", "modern_everyday_sense"],
            "reason": text(field["reason"], "unresolved field reason"),
        })
        if field["field"] in gap["incomplete_fields"]:
            raise ValueError("Duplicate unresolved field")
        gap["incomplete_fields"].append(field["field"])
    for entry in annotations:
        gap = scope_gaps[entry["frozen_row"]]
        if set(gap["incomplete_fields"]) != set(FIELDS):
            raise ValueError("Annotation exception must retain all four missing fields")
        gap["annotation_exception_decision"] = entry["decision"]
    relations = curated["spelling_relations"]
    expected_relations = reviewed["spelling_relations"]
    if len(relations) != 15 or any(
        {key: row[key] for key in expected} != expected
        for row, expected in zip(relations, expected_relations, strict=True)
    ):
        raise ValueError("Spelling relation differs from the independently reviewed evidence")
    aliases = {row["source_headword"]: row["frozen_headword"] for row in relations}
    if aliases != {"cœur": "coeur", "aujourd’hui": "aujourd'hui", "l’": "l'", "d’": "d'",
                   "t’": "t'", "s’": "s'", "œil": "oeil", "OK": "ok", "d’autres": "d'autres",
                   "d’abord": "d'abord", "l’un": "l'un"} or any(
        relation["source_span"]["raw_source_excerpt"] != f"#REDIRECT [[{relation['source_headword']}]]"
        for relation in relations if relation["relationship"] == "explicit hard redirect"
    ):
        raise ValueError("Unsupported spelling relation or incomplete redirect evidence")
    checksums = read_json(source_dir / "input-checksums.json")
    if set(checksums) != set(MATERIALS):
        raise ValueError("Incomplete curated-input checksum manifest")
    for name, expected in checksums.items():
        if digest(source_dir / name) != expected:
            raise ValueError(f"Curated material changed after review: {name}")
    return curated, scope, selected, aliases, scope_gaps


def load_content(path, selected):
    if path is None:
        return None
    value = path if isinstance(path, dict) else read_json(Path(path))
    if set(value) != {"format_version", "content_version", "senses"} or value["format_version"] != 1:
        raise ValueError("Unsupported core content format")
    text(value["content_version"], "core content version", 200)
    if not isinstance(value["senses"], list) or not value["senses"]:
        raise ValueError("Core content requires a non-empty sense list")
    accepted = {payload["sense_id"]: payload for _, _, _, payload in selected}
    seen = set()
    source_fields = {"title", "version", "attribution", "source_url", "license", "license_url", "span", "modification"}
    flelex_sources = {
        "https://cental.uclouvain.be/cefrlex/flelex",
        "https://cental.uclouvain.be/cefrlex/flelex/download",
    }
    license_urls = {
        "CC BY-SA 4.0": {
            "https://creativecommons.org/licenses/by-sa/4.0",
            "https://creativecommons.org/licenses/by-sa/4.0/legalcode.en",
        },
        "CC BY-NC-SA 4.0": {
            "https://creativecommons.org/licenses/by-nc-sa/4.0",
            "https://creativecommons.org/licenses/by-nc-sa/4.0/legalcode.en",
        },
    }

    def canonical_url(value):
        return value[:-1] if value.endswith("/") else value

    def admitted_license_url(record):
        return canonical_url(record["license_url"]) in license_urls.get(record["license"], set())

    def source(record):
        if not isinstance(record, dict) or set(record) != source_fields:
            raise ValueError("Core content requires complete field provenance")
        for key, item in record.items():
            web_url(item, key) if key in {"source_url", "license_url"} else text(item, key)
        if not admitted_license_url(record):
            raise ValueError("Core content source has an unadmitted licence URL")

    for sense in value["senses"]:
        if not isinstance(sense, dict) or set(sense) != {"sense_id", "level", "examples", "review_status"}:
            raise ValueError("Invalid core content sense fields")
        identity = text(sense["sense_id"], "content sense identity", 128)
        if identity not in accepted or identity in seen:
            raise ValueError("Core content must bind once to an admitted sense")
        seen.add(identity)
        if sense["review_status"] != "checked":
            raise ValueError("Core content must be checked before building")
        level = sense["level"]
        if level is not None:
            if not isinstance(level, dict) or set(level) != {"value", "source"} or level["value"] not in {"A1", "A2", "B1", "B2", "C1", "C2"}:
                raise ValueError("Invalid core CEFR level")
            source(level["source"])
            level_source = level["source"]
            if (canonical_url(level_source["source_url"]) not in flelex_sources
                    or level_source["license"] != "CC BY-NC-SA 4.0"
                    or canonical_url(level_source["license_url"]) not in license_urls["CC BY-NC-SA 4.0"]):
                raise ValueError("Core CEFR level requires the admitted FLELex source and licence")
        examples = sense["examples"]
        if not isinstance(examples, list) or len(examples) > 3:
            raise ValueError("Core content permits at most three examples per sense")
        for example in examples:
            if not isinstance(example, dict) or set(example) != {"fr", "zh", "en", "source"}:
                raise ValueError("Invalid core example fields")
            text(example["fr"], "French example", 200)
            for key in ("zh", "en"):
                if example[key] is not None:
                    text(example[key], f"{key} example", 1000)
            example_source = example["source"]
            source(example_source)
            admitted_sources = accepted[identity]["field_sources"].values()
            if not any(
                example_source["source_url"] == field_source["source_url"]
                and example_source["license"] == field_source["license"]
                and canonical_url(example_source["license_url"]) in license_urls[field_source["license"]]
                and canonical_url(field_source["license_url"]) in license_urls[field_source["license"]]
                for field_source in admitted_sources
            ):
                raise ValueError("Core example source and licence must match an admitted selected field source")
    return value


def prepare(destination, source_dir=RESOURCE, project_license=ROOT / "LICENSE", content_path=None, authority_path=None):
    destination, source_dir = Path(destination), Path(source_dir)
    authority = None
    if authority_path:
        if content_path:
            raise ValueError("Authoritative source and separate supplemental content are mutually exclusive")
        from core_source import load_source, runtime_inputs
        authority = load_source(authority_path)
        load_inputs(source_dir)
        (curated, scope, selected, aliases, scope_gaps), content = runtime_inputs(authority)
        content_path = authority_path
    else:
        curated, scope, selected, aliases, scope_gaps = load_inputs(source_dir)
        content = load_content(content_path, selected)
    if source_dir.resolve() == destination.resolve() or source_dir.resolve().is_relative_to(destination.resolve()):
        raise ValueError("Prepared output must not overwrite curated inputs")
    if authority_path and Path(authority_path).resolve().is_relative_to(destination.resolve()):
        raise ValueError("Prepared output must not overwrite the authoritative source")
    project_license = Path(project_license)
    if not project_license.is_file():
        raise ValueError("Missing separate MIT project/converter licence")
    version = authority["source_version"] if authority else text(curated["content_version"], "content version", 200) + "+gender-2"
    denominator_groups = len(scope)
    denominator_headwords = len({group["word"] for group in scope})
    source = {"title": "Lexique FR–EN–ZH", "version": version,
              "attribution": "Wiktionnaire/Wiktionary and Wikisource contributors; Théodore Soulice (1836); Académie française (DAF8, 1935); Ministère de la Culture / FranceTerme (CULT430, 2005-01-18, Licence Ouverte 1.0); selected adaptations by Lexique contributors; Lexique 3.83 membership by Boris New and Christophe Pallier",
              "license": "CC BY-SA 4.0", "source_url": "https://github.com/zardonc/lexique/tree/main/resources/core-pilot-79",
              "license_url": "https://creativecommons.org/licenses/by-sa/4.0/legalcode.en"}
    metadata = {"format_version": "2", "content_version": version, "source": compact(source),
                "scope_denominator_groups": str(denominator_groups), "scope_denominator_headwords": str(denominator_headwords)}
    if authority:
        source["source_url"] = "https://github.com/zardonc/lexique/tree/main/resources/core-source-304"
        metadata["source"] = compact(source)
    if content:
        metadata["core_content_format"] = "1"
        metadata["core_content_version"] = content["content_version"]
    selected_rows = {row[0] for row in selected}
    complete_rows = selected_rows - scope_gaps.keys()
    specialist_rows = {row for row, gap in scope_gaps.items() if gap["everyday_sense_status"] == "approved_specialist_exception"}
    annotation_rows = {row for row, gap in scope_gaps.items() if "annotation_exception_decision" in gap}
    source_error_rows = {row for row, gap in scope_gaps.items() if gap["everyday_sense_status"] == "source_error_excluded"}
    accepted_rows = complete_rows | specialist_rows | source_error_rows
    acceptance = {"accepted_groups": len(accepted_rows), "approved_specialist_exception_groups": len(specialist_rows),
                  "remaining_unaccepted_groups": denominator_groups - len(accepted_rows),
                  "annotation_exception_groups": len(annotation_rows)}
    if (curated.get("complete_groups"), curated.get("remaining_groups")) != (len(complete_rows), denominator_groups - len(complete_rows)):
        raise ValueError("Curated everyday-sense coverage differs from its review")
    if any(curated.get(key) != value for key, value in acceptance.items()):
        raise ValueError("Curated scope acceptance differs from its reviewed specialist exception")
    coverage = {"denominator_groups": denominator_groups, "denominator_headwords": denominator_headwords, "complete_groups": len(complete_rows),
                "source_error_excluded_groups": len(source_error_rows),
                "complete_fields": len(selected) * 4, "remaining_groups": denominator_groups - len(complete_rows), **acceptance,
                "incomplete_groups": [{"frozen_row": index, **group,
                                       "incomplete_fields": [] if index in selected_rows else list(FIELDS),
                                       **scope_gaps.get(index, {})}
                                      for index, group in enumerate(scope, 1) if index not in complete_rows]}
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="lexique-core-", dir=destination.parent) as temporary:
        staged = Path(temporary)
        database = staged / "core.sqlite3"
        connection = sqlite3.connect(database)
        try:
            connection.executescript("""
                PRAGMA page_size=4096;
                CREATE TABLE metadata(key TEXT PRIMARY KEY,value TEXT NOT NULL) WITHOUT ROWID;
                CREATE TABLE senses(frozen_row INTEGER NOT NULL,sense_index INTEGER NOT NULL,headword TEXT NOT NULL,payload TEXT NOT NULL,PRIMARY KEY(frozen_row,sense_index)) WITHOUT ROWID;
                CREATE INDEX senses_by_headword ON senses(headword,frozen_row,sense_index);
                CREATE TABLE aliases(query TEXT PRIMARY KEY,headword TEXT NOT NULL) WITHOUT ROWID;
            """)
            connection.executemany("INSERT INTO metadata VALUES(?,?)", sorted(metadata.items()))
            connection.executemany("INSERT INTO senses VALUES(?,?,?,?)", [(row, index, word, compact(payload)) for row, index, word, payload in selected])
            connection.executemany("INSERT INTO aliases VALUES(?,?)", sorted(aliases.items()))
            if content:
                connection.execute("CREATE TABLE core_content(sense_id TEXT PRIMARY KEY,payload TEXT NOT NULL) WITHOUT ROWID")
                connection.executemany("INSERT INTO core_content VALUES(?,?)", sorted(
                    (sense["sense_id"], compact(sense)) for sense in content["senses"]))
            connection.commit()
            connection.execute("VACUUM")
        finally:
            connection.close()
        connection = sqlite3.connect(database.as_uri() + "?mode=ro", uri=True)
        try:
            if connection.execute("PRAGMA quick_check").fetchone()[0] != "ok":
                raise ValueError("Produced core failed SQLite integrity check")
            produced = list(connection.execute("SELECT frozen_row,sense_index,headword,payload FROM senses ORDER BY frozen_row,sense_index"))
            if produced != [(row, index, word, compact(payload)) for row, index, word, payload in selected] or dict(connection.execute("SELECT query,headword FROM aliases")) != aliases:
                raise ValueError("Produced core disagrees with reviewed field bindings")
            if dict(connection.execute("SELECT key,value FROM metadata")) != metadata:
                raise ValueError("Produced core metadata differs from its actual version/source")
            if content and list(connection.execute("SELECT sense_id,payload FROM core_content ORDER BY sense_id")) != sorted(
                    (sense["sense_id"], compact(sense)) for sense in content["senses"]):
                raise ValueError("Produced core content differs from its authority source")
        finally:
            connection.close()
        revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
        repository_url = f"https://github.com/zardonc/lexique/blob/{revision}/"
        archive_url = repository_url + "resources/core-pilot-79/source-evidence.zip"

        def copy_notice(path, target):
            def link(match):
                relative = match.group(1)
                if relative.startswith(("https://", "http://", "#")):
                    return match.group(0)
                source_path = (path.parent / relative.split("#", 1)[0]).resolve()
                if source_path.parent == source_dir.resolve() and source_path.name in RUNTIME_MATERIALS:
                    return f"]({source_path.name})"
                if source_path.is_relative_to(ROOT):
                    return f"]({repository_url}{source_path.relative_to(ROOT).as_posix()})"
                return match.group(0)
            value = re.sub(r"\]\(([^\s()]+)\)", link, path.read_text(encoding="utf-8"))
            target.write_text(value, encoding="utf-8", newline="\n")

        for name in RUNTIME_MATERIALS:
            if name.endswith(".md"):
                copy_notice(source_dir / name, staged / name)
            else:
                shutil.copyfile(source_dir / name, staged / name)
        shutil.copyfile(project_license, staged / "LICENSE-MIT")
        (staged / "SOURCE-ARCHIVE.json").write_text(json.dumps({
            "url": archive_url,
        }, indent=2) + "\n", encoding="utf-8", newline="\n")
        if content:
            for name in ("README.md", "NOTICES.md"):
                copy_notice(Path(content_path).parent / name, staged / f"CORE-CONTENT-{name}")
            (staged / "core-content.json").write_text(json.dumps(content, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")
        by_identity = {payload["sense_id"]: payload for _, _, _, payload in selected}
        grades = {"format_version": 1, "content_version": content["content_version"] if content else "none", "entries": [
            {"sense_id": sense["sense_id"], "key": by_identity[sense["sense_id"]]["headword"],
             "pos": by_identity[sense["sense_id"]]["pos"], "source_headword": by_identity[sense["sense_id"]]["source_headword"],
             "level": sense["level"]["value"] if sense["level"] else None}
            for sense in sorted(content["senses"], key=lambda sense: sense["sense_id"])] if content else []}
        (staged / "builtin-cefr.json").write_text(json.dumps(grades, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")
        inputs = {file.name: digest(file) for file in staged.iterdir() if file.name != "core.sqlite3"}
        content_batches = []
        for batch in curated["content_batches"]:
            if batch["issue"] == 79:
                continue
            first, last = batch["frozen_first_row"], batch["frozen_last_row"]
            batch_rows = set(range(first, last + 1))
            content_batches.append({
                "issue": batch["issue"], "target_groups": len(batch_rows),
                "reused_pilot_groups": batch["reused_groups"], "new_groups": batch["new_groups"],
                "complete_groups": len(complete_rows & batch_rows),
                "accepted_groups": len(accepted_rows & batch_rows),
                "approved_specialist_exception_groups": len(specialist_rows & batch_rows),
                "source_error_excluded_groups": len(source_error_rows & batch_rows),
                "annotation_exception_groups": len(annotation_rows & batch_rows),
                "scope_acceptance": "passed" if batch_rows <= (accepted_rows | annotation_rows) else "incomplete",
                "complete_fields": sum(4 for row in selected if row[0] in batch_rows),
                "groups": [{"frozen_row": row, "headword": scope[row - 1]["word"],
                            "pos": scope[row - 1]["lexique_cgram"], "complete_fields": 4 if row in selected_rows else 0,
                            **scope_gaps.get(row, {})}
                           for row in range(first, last + 1)],
            })
        raw_inputs_bytes = sum(len(read_material(source_dir / name)) for name in (*MATERIALS, "input-checksums.json"))
        bundled_materials_bytes = sum(file.stat().st_size for file in staged.iterdir() if file.name != "core.sqlite3")
        read_only_sqlite_bytes = database.stat().st_size
        report = {"format_version": 2, "content_version": version, "sqlite_sha256": digest(database),
                  "sqlite_bytes": read_only_sqlite_bytes, "inputs": inputs,
                  "admission": {"independent_field_review": "passed", "produced_resource_self_check": "passed",
                                "source_error_excluded_groups": len(source_error_rows),
                                "everyday_sense_review": "incomplete" if scope_gaps else "passed",
                                "selected_scope_acceptance": "passed" if not ((scope_gaps.keys() & selected_rows) - specialist_rows) else "incomplete",
                                **acceptance,
                                "selected_source_rights_and_materials": "passed", "complete_groups": len(complete_rows),
                                "complete_senses": len(selected), "complete_fields": len(selected) * 4, "remaining_groups": denominator_groups - len(complete_rows)},
                  "learner_acceptance": {"status": "not_run", "accepted": False}, "first_release": "incomplete",
                  "content_batches": content_batches,
                  "limits": {"query_utf8_bytes": 512, "matching_senses": 200, "response_bytes": 4 * 1024 * 1024,
                             "resource_bytes": 128 * 1024 * 1024, "field_unicode_scalars": 20_000},
                  "measurements": {"maximum_sense_json_bytes": max(len(compact(row[3]).encode()) for row in selected),
                                   "maximum_field_unicode_scalars": max(len(row[3][name]) for row in selected for name in ("definition_fr", "meaning_en", "meaning_zh")),
                                   "raw_inputs_bytes": raw_inputs_bytes,
                                   "read_only_sqlite_bytes": read_only_sqlite_bytes,
                                   "bundled_materials_bytes": bundled_materials_bytes,
                                   "installed_core_bytes_excluding_report": read_only_sqlite_bytes + bundled_materials_bytes}}
        if content:
            report["content"] = {"version": content["content_version"], "sense_count": len(content["senses"]),
                                 "graded_senses": sum(sense["level"] is not None for sense in content["senses"]),
                                 "example_count": sum(len(sense["examples"]) for sense in content["senses"])}
        if authority:
            report["authoritative_scope"] = {"source_version": authority["source_version"], **authority["summary"],
                                             "runtime_headwords": len({word for _, _, word, _ in selected}),
                                             "full_content_construction": "pending", "language_review_rounds": "not_started"}
        runtime_report = {key: report[key] for key in ("format_version", "content_version", "sqlite_sha256", "sqlite_bytes", "inputs", "admission")}
        if content:
            runtime_report["content"] = report["content"]
        (staged / "report.json").write_text(json.dumps(runtime_report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")
        (destination.parent / f"{destination.name}-report.json").write_text(json.dumps({**report, "coverage": coverage}, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")
        destination.mkdir(parents=True, exist_ok=True)
        for name in (*ARCHIVED_MATERIALS, "coverage.json", "core_pilot.py", "source-evidence.zip"):
            (destination / name).unlink(missing_ok=True)
        for file in staged.iterdir():
            existing = destination / file.name
            if not existing.is_file() or digest(file) != digest(existing):
                file.replace(existing)
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=("prepare",))
    parser.add_argument("destination", type=Path)
    parser.add_argument("--source-dir", type=Path, default=RESOURCE)
    parser.add_argument("--project-license", type=Path, default=ROOT / "LICENSE")
    parser.add_argument("--content", type=Path)
    parser.add_argument("--authority", type=Path)
    args = parser.parse_args()
    report = prepare(args.destination, args.source_dir, args.project_license, args.content, args.authority)
    print(json.dumps({"sqlite_sha256": report["sqlite_sha256"], "sqlite_bytes": report["sqlite_bytes"], "admission": report["admission"]}))


if __name__ == "__main__":
    main()
