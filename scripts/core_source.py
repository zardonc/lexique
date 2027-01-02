"""Freeze and validate the maintained core source and its admitted runtime subset."""

import argparse
from collections import Counter, defaultdict
import csv
import gzip
import json
from pathlib import Path
import re
import unicodedata


ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "resources/core-source-304/source.json"
LEVELS = {"A1", "A2", "B1", "B2", "C1", "C2"}
CORE_POS = {"AUX", "NOM", "VER", "ADV", "ADJ", "ONO", "INT", "PRO", "PRO:per", "PRE", "ART:def", "CON",
            "ADJ:num", "ADJ:pos", "ADJ:int", "ART:ind", "DET:ART", "PRO:ind", "PRO:int", "PRO:rel",
            "PRO:dem", "PRO:pos", "ADJ:ind", "ADJ:dem"}
RUNTIME_GROUP_MAX = 8609
QUALITY = {"query_utf8_bytes": 512, "field_unicode_scalars": 20000,
           "example_fr_unicode_scalars": 200, "example_translation_unicode_scalars": 1000,
           "examples_per_sense": 3, "runtime_resource_bytes": 128 * 1024 * 1024,
           "runtime_response_bytes": 4 * 1024 * 1024}
FLELEX_URL = "https://cental.uclouvain.be/cefrlex/flelex/download/"
FLELEX_LICENSE = "https://creativecommons.org/licenses/by-nc-sa/4.0/legalcode.en"
LEXIQUE_URL = "https://www.lexique.org/databases/Lexique383/Lexique383.tsv"
METADATA = ("content_version", "complete_groups", "remaining_groups", "accepted_groups",
            "approved_specialist_exception_groups", "remaining_unaccepted_groups",
            "annotation_exception_groups", "content_batches")
IDENTITY = {"normalization": "NFC", "case_sensitive": True, "approximate_key_for_identity": False,
            "new_sense_id": "core-304-{frozen_row}-sense-{sense_index}"}


def nfc(value):
    return unicodedata.normalize("NFC", value)


def read_candidates(path):
    values = []
    with Path(path).open(encoding="utf-8-sig", newline="") as handle:
        for row in csv.reader(handle, delimiter="\t"):
            if not row or row[0].startswith("#"):
                continue
            levels = re.findall(r"(?:^|\s)CECR::([ABC][12])(?:\s|$)", row[-1])
            if len(row) != 8 or len(levels) != 1 or not row[0].strip():
                raise ValueError("Expected the verified eight-column candidate export with one CECR tag")
            values.append((len(values) + 1, nfc(row[0].strip()), levels[0]))
    if len({word for _, word, _ in values}) != len(values):
        raise ValueError("Candidate identities must be unique after NFC normalization")
    return values


def read_official(path):
    values = []
    with Path(path).open(encoding="utf-8-sig", newline="") as handle:
        reader = csv.DictReader(handle, delimiter="\t")
        if reader.fieldnames != ["word", "tag", "freq_A1", "freq_A2", "freq_B1", "freq_B2",
                                 "freq_C1", "freq_C2", "freq_total", "level"]:
            raise ValueError("Expected the official FLELex TT-Beacco header")
        for row, value in enumerate(reader, 2):
            values.append({"row": row, "word": nfc(value["word"]), "pos": value["tag"],
                           "level": value["level"] if value["level"] in LEVELS else None})
    return values


def read_lexique(path):
    values = {}
    with gzip.open(path, "rt", encoding="utf-8-sig", newline="") as handle:
        for row, value in enumerate(csv.DictReader(handle, delimiter="\t"), 2):
            word, pos = nfc(value["lemme"]), value["cgram"]
            if word and pos:
                values.setdefault((word, pos), {"row": row, "word": word, "pos": pos})
    return list(values.values())


def lexical_source(value, kind):
    return {**value, "kind": kind, "version": "FLELex TT-Beacco snapshot 2026-12-29" if kind == "flelex" else "Lexique 3.83",
            "source_url": FLELEX_URL if kind == "flelex" else LEXIQUE_URL,
            "license": "CC BY-NC-SA 4.0" if kind == "flelex" else "CC BY-SA 4.0",
            "license_url": FLELEX_LICENSE if kind == "flelex" else "https://creativecommons.org/licenses/by-sa/4.0/legalcode.en"}


def compose_source(legacy, content, candidates, official, lexique, extensions):
    curated, scope, selected, aliases, gaps = legacy
    excluded_pos = {(scope[row - 1]["word"], scope[row - 1]["lexique_cgram"])
                    for row, gap in gaps.items() if "annotation_exception_decision" in gap}
    alignment = json.loads((ROOT / "resources/cefr-alignment.json").read_text(encoding="utf-8"))["pos_map"]
    supplemental = {sense["sense_id"]: sense for sense in content["senses"]} if content else {}
    entries = {}
    for row, index, word, core in selected:
        word = nfc(word)
        entry = entries.setdefault(word, {"entry_id": word, "headword": word, "status": "admitted",
                                         "senses": [], "pending_pos": [], "level": None,
                                         "level_status": "unknown_not_supplied", "origins": [], "lexical_sources": []})
        entry["senses"].append({"frozen_row": row, "sense_index": index, "core": core,
                                "content": supplemental.get(core["sense_id"])})
        entry["origins"].append({"kind": "admitted_core", "row": row})
    official_by_word, lexical_by_word = defaultdict(list), defaultdict(list)
    for value in official:
        official_by_word[aliases.get(value["word"], value["word"])].append(value)
    for value in lexique:
        lexical_by_word[aliases.get(value["word"], value["word"])].append(value)
    candidate_decisions = []
    for row, word, level in candidates:
        key = aliases.get(word, word)
        records, lexical = official_by_word[key], lexical_by_word[key]
        if key not in entries and not records and not lexical:
            candidate_decisions.append({"row": row, "entry_id": None, "status": "pending_verification",
                                        "reason": "no_independent_admitted_lemma_source"})
            continue
        entry = entries.setdefault(key, {"entry_id": key, "headword": key, "status": "content_pending",
                                        "senses": [], "pending_pos": [], "level": None,
                                        "level_status": "unknown_not_supplied", "origins": [], "lexical_sources": []})
        entry["origins"].append({"kind": "verified_candidate", "row": row})
        candidate_decisions.append({"row": row, "entry_id": key, "status": "included",
                                    "reason": "independent_admitted_lemma_or_existing_sense"})
        supported = [value for value in records if value["level"] == level]
        if supported:
            tags = sorted({value["pos"] for value in supported})
            entry["level"] = {"value": level, "source": {
                "title": "FLELex TT-Beacco", "version": "Official snapshot retained 2026-12-29; 14,236 rows; 718,413 bytes",
                "attribution": "UCLouvain CENTAL; François, Gala, Watrin and Fairon (2014); Pintard and François (2020)",
                "source_url": FLELEX_URL, "license": "CC BY-NC-SA 4.0", "license_url": FLELEX_LICENSE,
                "span": f"word={word}; matching tags={','.join(tags)}; physical rows={','.join(str(value['row']) for value in supported)}",
                "modification": "Selected the unchanged official level matching the verified candidate; this headword-level value does not assign every sense a level."}}
            entry["level_status"] = "officially_supported_headword"
        else:
            entry["level_status"] = "unknown_no_matching_official_grade"
    for word, entry in entries.items():
        records, lexical = official_by_word[word], lexical_by_word[word]
        entry["lexical_sources"] = [lexical_source(value, "flelex") for value in records]
        entry["lexical_sources"] += [lexical_source(value, "lexique") for value in lexical]
        known = {sense["core"]["pos"] for sense in entry["senses"]}
        pending = {value["pos"] for value in lexical if value["pos"] not in known}
        for value in records:
            if not any(value["pos"] in alignment.get(pos, [pos]) for pos in known):
                preferred = [pos for pos in ("NOM", "VER", "ADJ", "ADV", "PRE", "CON")
                             if value["pos"] in alignment.get(pos, [pos])]
                pending.add(preferred[0] if preferred else value["pos"])
        entry["pending_pos"] = sorted(pos for pos in pending if (word, pos) not in excluded_pos)
    annotation_only = {word for word, entry in entries.items() if not entry["senses"] and not entry["pending_pos"]}
    for word in annotation_only:
        del entries[word]
    for decision in candidate_decisions:
        if decision["entry_id"] in annotation_only:
            decision.update(entry_id=None, status="excluded", reason="approved_legacy_annotation_only")
    next_row = len(scope) + 1
    for word in sorted(entries):
        entry = entries[word]
        entry["planned_bindings"] = []
        for pos in entry["pending_pos"]:
            entry["planned_bindings"].append({"pos": pos, "frozen_row": next_row})
            next_row += 1
    selected_rows = {row for row, _, _, _ in selected}
    legacy_decisions = [{"row": row, "status": "included" if row in selected_rows else
                         "excluded" if "annotation_exception_decision" in gaps.get(row, {}) else "pending_verification",
                         "reason": "admitted_selected_sense" if row in selected_rows else
                         gaps.get(row, {}).get("annotation_exception_decision", "unaccepted_legacy_group")}
                        for row in range(1, len(scope) + 1)]
    extension_decisions = [{"row": value["row"], "status": "pending_verification",
                            "reason": "no_admitted_extension_field_review"} for value in extensions]
    result = {"format_version": 1, "source_version": "core-source-304-v1",
              "input_versions": {"legacy": curated["content_version"] + "+gender-2",
                                 "supplement": content["content_version"] if content else None,
                                 "candidate_count": len(candidates), "candidate_levels": dict(sorted(Counter(level for _, _, level in candidates).items())),
                                 "candidate_reference": "User-verified eight-column export; headwords and levels compared with pinned author source a8b42d9433c7258950bfb00e02b8fe01a9587de2",
                                 "official_count": len(official), "official_version": "FLELex TT-Beacco direct snapshot 2026-12-29",
                                 "lexique_version": "3.83", "extension_count": len(extensions)},
              "identity": dict(IDENTITY),
              "quality": dict(QUALITY), "legacy": {"metadata": {key: curated[key] for key in METADATA},
                                                    "scope": scope, "aliases": aliases,
                                                    "sense_bindings": [{"frozen_row": row, "sense_index": index, "sense_id": core["sense_id"]}
                                                                       for row, index, _, core in selected],
                                                    "scope_gaps": {str(row): gap for row, gap in gaps.items()}},
              "entries": [entries[word] for word in sorted(entries)],
              "decisions": {"candidates": candidate_decisions, "legacy": legacy_decisions, "extensions": extension_decisions}}
    result["summary"] = source_counts(result)
    from core_batches import build_manifest
    result["batch_plan"] = [{"batch_id": batch["batch_id"], "entry_ids": batch["entry_ids"]}
                            for batch in build_manifest(result)["batches"]]
    validate_source(result)
    return result


def source_counts(value):
    entries = value["entries"]
    return {"target_entries": len(entries), "admitted_senses": sum(len(entry["senses"]) for entry in entries),
            "pending_pos": sum(len(entry["pending_pos"]) for entry in entries),
            "planned_groups": sum(len(entry["planned_bindings"]) for entry in entries),
            "known_headword_levels": sum(entry["level"] is not None for entry in entries),
            "unknown_headword_levels": sum(entry["level"] is None for entry in entries),
            "levels": dict(sorted(Counter(entry["level"]["value"] for entry in entries if entry["level"]).items())),
            "candidate_statuses": dict(sorted(Counter(row["status"] for row in value["decisions"]["candidates"]).items())),
            "legacy_statuses": dict(sorted(Counter(row["status"] for row in value["decisions"]["legacy"]).items())),
            "extension_statuses": dict(sorted(Counter(row["status"] for row in value["decisions"]["extensions"]).items()))}


def validate_core(core):
    """Validate CoreSense fields and provenance against the Rust schema."""
    from core_pilot import text, web_url
    fields = {"sense_id": 128, "headword": 200, "source_headword": 200, "pos": 200,
              "usage": 20000, "definition_fr": 20000, "ipa": 200, "meaning_en": 20000, "meaning_zh": 20000}
    required = fields.keys() | {"frozen_row", "field_sources"}
    if not isinstance(core, dict) or not required <= core.keys() or core.keys() - required - {"gender"}:
        raise ValueError("CoreSense requires its complete schema without unknown fields")
    for name, maximum in fields.items():
        text(core[name], f"core {name}", maximum)
    if core["pos"] not in CORE_POS or type(core["frozen_row"]) is not int or not 1 <= core["frozen_row"] <= 0xFFFFFFFF:
        raise ValueError("Invalid core POS or frozen row")
    sources = core["field_sources"]
    required_sources = {"definition_fr", "ipa", "meaning_en", "meaning_zh"}
    if not isinstance(sources, dict) or not required_sources <= sources.keys() or sources.keys() - required_sources - {"gender"}:
        raise ValueError("Core FieldSources requires its complete schema without unknown fields")
    gender = core.get("gender")
    if (gender not in (None, "m", "f", "mf") or (gender is not None and core["pos"] != "NOM")
            or (gender is not None) != (sources.get("gender") is not None)):
        raise ValueError("Noun gender requires a NOM sense and matching provenance")
    source_fields = {"title", "version", "attribution", "source_url", "license", "license_url", "span", "modification"}
    for field, source in sources.items():
        if field == "gender" and source is None:
            continue
        if not isinstance(source, dict) or source.keys() != source_fields:
            raise ValueError(f"Core {field} provenance requires its complete schema without unknown fields")
        for name in source_fields:
            text(source[name], f"core {field} provenance {name}")
        for name in ("source_url", "license_url"):
            if not source[name].startswith(("http://", "https://")):
                raise ValueError(f"Core {field} provenance {name} requires a lowercase HTTP/HTTPS prefix")
            web_url(source[name], f"core {field} provenance {name}")


def validate_pos_exclusions(value):
    """Retain explicit source-error decisions against their frozen POS bindings."""
    from core_pilot import text, web_url
    entries = {entry["entry_id"]: entry for entry in value["entries"]}
    exclusions = {}
    for decision in value["decisions"].get("pos_exclusions", []):
        if not isinstance(decision, dict) or decision.keys() != {
                "entry_id", "pos", "frozen_row", "decision", "reason", "evidence_urls"}:
            raise ValueError("POS exclusion requires its complete source-error decision")
        row = decision["frozen_row"]
        entry = entries.get(decision["entry_id"])
        if (type(row) is not int or row in exclusions or entry is None
                or {"pos": decision["pos"], "frozen_row": row} not in entry["planned_bindings"]
                or decision["decision"] != "approved_source_error_exclusion"):
            raise ValueError("POS exclusion must retain a unique frozen planned binding")
        text(decision["reason"], "POS exclusion reason")
        urls = decision["evidence_urls"]
        if not isinstance(urls, list) or not urls:
            raise ValueError("POS exclusion requires source evidence URLs")
        for url in urls:
            web_url(url, "POS exclusion evidence URL")
        if not any(source["pos"] == decision["pos"] for source in entry["lexical_sources"]):
            raise ValueError("POS exclusion requires its original lexical source")
        if decision["pos"] in entry["pending_pos"] or any(
                record["core"]["pos"] == decision["pos"] for record in entry["senses"]):
            raise ValueError("Excluded source POS cannot remain pending or enter admitted content")
        exclusions[row] = decision
    return exclusions


def validate_source(value):
    from core_pilot import text, web_url, load_content
    if value.get("format_version") != 1 or not value.get("entries") or value.get("quality") != QUALITY:
        raise ValueError("Invalid maintained core source format or field thresholds")
    text(value["source_version"], "source version", 200)
    if value["identity"] != IDENTITY:
        raise ValueError("Source identities require exact NFC spelling")
    if not value.get("batch_plan"):
        raise ValueError("Maintained source requires its frozen batch plan")
    identities, senses, slots = set(), set(), set()
    selected, supplemental = [], []
    legacy = value["legacy"]
    original_bindings = {(item["frozen_row"], item["sense_index"]): item["sense_id"] for item in legacy["sense_bindings"]}
    if len(original_bindings) != len(legacy["sense_bindings"]):
        raise ValueError("Duplicate original sense binding")
    scope = runtime_scope(value)
    pos_exclusions = validate_pos_exclusions(value)
    excluded_pos = {(legacy["scope"][row["row"] - 1]["word"], legacy["scope"][row["row"] - 1]["lexique_cgram"])
                    for row in value["decisions"]["legacy"] if row["status"] == "excluded"}
    for entry in value["entries"]:
        word = text(entry["entry_id"], "entry identity", 512)
        if word != nfc(word) or entry["headword"] != word or word in identities or len(word.encode()) > 512:
            raise ValueError("Duplicate or non-canonical source identity")
        identities.add(word)
        if entry["status"] not in {"admitted", "content_pending"}:
            raise ValueError("Only admitted scope entries may enter the source")
        if not entry["senses"] and not entry["lexical_sources"]:
            raise ValueError("New scope entries require an independently admitted lexical source")
        if len(set(entry["pending_pos"])) != len(entry["pending_pos"]):
            raise ValueError("Duplicate pending POS scope")
        planned_pos = [binding["pos"] for binding in entry["planned_bindings"]]
        if any((word, pos) in excluded_pos for pos in planned_pos):
            raise ValueError("Excluded legacy annotations cannot re-enter as new planned POS groups")
        for record in entry["senses"]:
            validate_core(record["core"])
        known_pos = {record["core"]["pos"] for record in entry["senses"]}
        excluded_entry_pos = {decision["pos"] for decision in pos_exclusions.values() if decision["entry_id"] == word}
        if (len(set(planned_pos)) != len(planned_pos)
                or set(entry["pending_pos"]) != set(planned_pos) - known_pos - excluded_entry_pos):
            raise ValueError("Pending POS must retain its frozen planned binding until completed")
        for source in entry["lexical_sources"]:
            text(source["word"], "lexical word", 512)
            text(source["pos"], "lexical POS", 200)
            text(source["version"], "lexical version", 200)
            if (source["kind"], source["source_url"], source["license"]) not in {
                ("flelex", FLELEX_URL, "CC BY-NC-SA 4.0"), ("lexique", LEXIQUE_URL, "CC BY-SA 4.0")}:
                raise ValueError("Unadmitted scope membership source")
            web_url(source["license_url"], "lexical licence URL")
            license_name = "by-nc-sa" if source["kind"] == "flelex" else "by-sa"
            license_root = f"https://creativecommons.org/licenses/{license_name}/4.0"
            if source["license_url"].rstrip("/") not in {license_root, license_root + "/legalcode.en"}:
                raise ValueError("Lexical source licence URL does not match its admitted licence")
            if not isinstance(source["row"], int) or isinstance(source["row"], bool) or source["row"] < 2:
                raise ValueError("Lexical sources require their physical source row")
            if legacy["aliases"].get(source["word"], source["word"]) != word:
                raise ValueError("Lexical source does not match the exact entry identity")
        if entry["level"] is not None:
            level = entry["level"]
            if level["value"] not in LEVELS or not any(source["kind"] == "flelex" and source["level"] == level["value"]
                                                     for source in entry["lexical_sources"]):
                raise ValueError("Headword level lacks an unchanged official source value")
            if level["source"]["source_url"] != FLELEX_URL or level["source"]["license"] != "CC BY-NC-SA 4.0" or level["source"]["license_url"] != FLELEX_LICENSE:
                raise ValueError("Headword level requires the admitted FLELex licence")
        for record in entry["senses"]:
            core, row, index = record["core"], record["frozen_row"], record["sense_index"]
            identity = core["sense_id"]
            if identity in senses or (row, index) in slots or not isinstance(row, int) or isinstance(row, bool) or not 1 <= row <= len(scope) or not isinstance(index, int) or isinstance(index, bool) or index < 1:
                raise ValueError("Duplicate or invalid frozen sense identity")
            group = scope[row - 1]
            if core["headword"] != word or core["frozen_row"] != row or group["word"] != word or group["lexique_cgram"] != core["pos"]:
                raise ValueError("Existing sense binding must retain its frozen identity")
            if (row, index) in original_bindings and identity != original_bindings[row, index]:
                raise ValueError("Existing sense identifiers must retain their frozen original binding")
            if (row, index) not in original_bindings and identity != f"core-304-{row}-sense-{index}":
                raise ValueError("New senses must use their frozen group and sense index")
            senses.add(identity)
            slots.add((row, index))
            selected.append((row, index, word, core))
            if record["content"] is not None:
                if record["content"]["sense_id"] != identity:
                    raise ValueError("Supplement must bind to the same admitted sense")
                supplemental.append(record["content"])
    if not original_bindings.keys() <= slots:
        raise ValueError("Original admitted senses are missing from the maintained source")
    decisions = value["decisions"]
    for name, expected in (("candidates", value["input_versions"]["candidate_count"]),
                           ("legacy", len(legacy["scope"]))):
        if [row["row"] for row in decisions[name]] != list(range(1, expected + 1)):
            raise ValueError("Frozen input scope has missing or overlapping decisions")
    if len(decisions["extensions"]) != value["input_versions"]["extension_count"] or len({row["row"] for row in decisions["extensions"]}) != len(decisions["extensions"]):
        raise ValueError("Extension scope has missing or overlapping decisions")
    for decision in decisions["candidates"]:
        if (decision["status"] == "included") != (decision["entry_id"] in identities):
            raise ValueError("Candidate decision does not match admitted scope")
    if source_counts(value) != value["summary"]:
        raise ValueError("Frozen source totals differ from the approved scope")
    if supplemental:
        load_content({"format_version": 1, "content_version": value["input_versions"]["supplement"], "senses": supplemental}, selected)
    from core_batches import build_manifest
    build_manifest(value)
    return value["summary"]


def runtime_scope(value):
    scope = list(value["legacy"]["scope"])
    planned = sorted((binding["frozen_row"], entry["headword"], binding["pos"])
                     for entry in value["entries"] for binding in entry["planned_bindings"])
    if [row for row, _, _ in planned] != list(range(len(scope) + 1, len(scope) + len(planned) + 1)):
        raise ValueError("Planned POS groups must have unique frozen contiguous rows")
    scope.extend({"word": word, "lexique_cgram": pos} for _, word, pos in planned)
    return scope


def runtime_inputs(value):
    validate_source(value)
    legacy = value["legacy"]
    scope = runtime_scope(value)
    selected = sorted((record["frozen_row"], record["sense_index"], entry["headword"], record["core"])
                      for entry in value["entries"] for record in entry["senses"])
    if any(row > RUNTIME_GROUP_MAX for row, _, _, _ in selected):
        raise ValueError(f"Completed core rows exceed the current Rust reader limit of {RUNTIME_GROUP_MAX}; expand the reader before runtime preparation")
    supplemental = [record["content"] for entry in value["entries"] for record in entry["senses"] if record["content"] is not None]
    content = {"format_version": 1, "content_version": value["input_versions"]["supplement"], "senses": supplemental} if supplemental else None
    gaps = {int(row): gap for row, gap in legacy["scope_gaps"].items()}
    selected_rows = {row for row, _, _, _ in selected}
    for row in range(len(legacy["scope"]) + 1, len(scope) + 1):
        if row not in selected_rows:
            gaps[row] = {"everyday_sense_status": "content_pending", "reason": "Frozen source-supported POS group awaiting content"}
    pos_exclusions = validate_pos_exclusions(value)
    for row, decision in pos_exclusions.items():
        gaps[row] = {"everyday_sense_status": "source_error_excluded",
                     "pos_exclusion_decision": decision["decision"], "reason": decision["reason"],
                     "evidence_urls": decision["evidence_urls"]}
    complete = selected_rows - gaps.keys()
    accepted = complete | set(pos_exclusions) | {row for row, gap in gaps.items() if gap["everyday_sense_status"] == "approved_specialist_exception"}
    metadata = {**legacy["metadata"], "complete_groups": len(complete), "remaining_groups": len(scope) - len(complete),
                "accepted_groups": len(accepted), "remaining_unaccepted_groups": len(scope) - len(accepted)}
    return (metadata, scope, selected, legacy["aliases"], gaps), content


def load_source(path=SOURCE):
    from core_pilot import read_json
    value = read_json(Path(path))
    validate_source(value)
    return value


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=("validate",))
    parser.add_argument("source", type=Path, nargs="?", default=SOURCE)
    args = parser.parse_args()
    print(json.dumps(load_source(args.source)["summary"], ensure_ascii=False))


if __name__ == "__main__":
    main()
