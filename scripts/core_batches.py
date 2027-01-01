"""Build and export deterministic issue 304 core content batches."""
import argparse
import json
from pathlib import Path
import unicodedata


MAX_WORK_UNITS = 64
MAX_INPUT_BYTES = 512 * 1024
ESTIMATED_UNIT_BYTES = 6754
EXAMPLE_ACCEPTANCE = "每个义项至少一条法语例句，附非空英语和中文译文及完整来源与改写说明"


def _compact_bytes(value):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"), allow_nan=False).encode("utf-8")


def _validate_source(source):
    if not isinstance(source, dict):
        raise ValueError("Source must be an object")
    version = source.get("source_version")
    if not isinstance(version, str) or not version.strip():
        raise ValueError("source_version must be a non-empty string")
    entries = source.get("entries")
    if not isinstance(entries, list) or not entries:
        raise ValueError("entries must be a non-empty list")

    seen_entries = set()
    seen_senses = set()
    accepted = []
    for item in entries:
        if not isinstance(item, dict):
            raise ValueError("Each entry must be an object")
        entry_id = item.get("entry_id")
        if not isinstance(entry_id, str) or not entry_id.strip():
            raise ValueError("entry_id must be a non-empty string")
        if unicodedata.normalize("NFC", entry_id) != entry_id:
            raise ValueError(f"entry_id must be NFC: {entry_id!r}")
        if entry_id in seen_entries:
            raise ValueError(f"Duplicate entry_id: {entry_id!r}")
        seen_entries.add(entry_id)
        if item.get("headword") != entry_id:
            raise ValueError(f"headword must equal entry_id: {entry_id!r}")
        if item.get("status") not in ("admitted", "content_pending"):
            raise ValueError(f"Invalid status for entry {entry_id!r}")
        senses = item.get("senses")
        pending_pos = item.get("pending_pos")
        if not isinstance(senses, list) or not isinstance(pending_pos, list):
            raise ValueError(f"senses and pending_pos must be lists for {entry_id!r}")
        if not all(isinstance(pos, str) and pos.strip() for pos in pending_pos):
            raise ValueError(f"pending_pos must contain non-empty strings for {entry_id!r}")
        for sense in senses:
            if not isinstance(sense, dict) or not isinstance(sense.get("core"), dict):
                raise ValueError(f"Each sense needs a core object for {entry_id!r}")
            row, index = sense.get("frozen_row"), sense.get("sense_index")
            if (not isinstance(row, int) or isinstance(row, bool) or row < 1
                    or not isinstance(index, int) or isinstance(index, bool) or index < 1):
                raise ValueError(f"Invalid frozen_row or sense_index for {entry_id!r}")
            if "content" not in sense or (sense["content"] is not None and not isinstance(sense["content"], dict)):
                raise ValueError(f"content must be an object or null for {entry_id!r}")
            sense_id = sense["core"].get("sense_id")
            if not isinstance(sense_id, str) or not sense_id:
                raise ValueError(f"Missing core sense_id for {entry_id!r}")
            if sense_id in seen_senses:
                raise ValueError(f"Duplicate sense_id: {sense_id!r}")
            seen_senses.add(sense_id)
        if "level" not in item or not isinstance(item.get("origins"), list) or not isinstance(item.get("lexical_sources"), list):
            raise ValueError(f"Missing entry metadata for {entry_id!r}")
        accepted.append(item)
    return version, sorted(accepted, key=lambda item: item["entry_id"])


def _batch_sizes(version, entries):
    payload = {"source_version": version, "entries": entries}
    actual = len(_compact_bytes(payload))
    estimate = actual
    units = 0
    for item in entries:
        entry_units = len(item["senses"]) + len(item["pending_pos"])
        units += max(1, entry_units)
        for sense in item["senses"]:
            estimate += max(0, ESTIMATED_UNIT_BYTES - len(_compact_bytes(sense)))
        estimate += len(item["pending_pos"]) * ESTIMATED_UNIT_BYTES
        if entry_units == 0:
            estimate += ESTIMATED_UNIT_BYTES
    return units, estimate, actual


def _task(key, title, batch_id, input_path, version, status, acceptance, depends_on=None):
    return {
        "task_key": key,
        "title": title,
        "batch_id": batch_id,
        "input": input_path,
        "version": version,
        "source_version": version,
        "status": status,
        "acceptance": acceptance,
        "depends_on": list(depends_on or []),
    }


def build_manifest(source):
    """Return a deterministic manifest after validating the admitted source."""
    version, entries = _validate_source(source)
    batches = []
    pending = []

    def finish_batch():
        if not pending:
            return
        number = len(batches) + 1
        batch_id = f"content-304-{number:04}"
        selected = list(pending)
        units, estimated, actual = _batch_sizes(version, selected)
        batches.append({
            "batch_id": batch_id,
            "source_version": version,
            "entry_ids": [item["entry_id"] for item in selected],
            "first_entry_id": selected[0]["entry_id"],
            "last_entry_id": selected[-1]["entry_id"],
            "entry_count": len(selected),
            "known_sense_count": sum(len(item["senses"]) for item in selected),
            "pending_pos_count": sum(len(item["pending_pos"]) for item in selected),
            "work_units": units,
            "estimated_utf8_bytes": estimated,
            "actual_utf8_bytes": actual,
            "state": "content_pending",
            "required_fields": [
                "entry_id", "headword", "status", "senses", "pending_pos", "planned_bindings", "level", "level_status", "origins", "lexical_sources",
                "sense.frozen_row", "sense.sense_index", "sense.core", "sense.content",
            ],
            "input_schema": "source_version plus this batch's complete entries; CoreSense and content shape preserved",
        })
        pending.clear()

    frozen = source.get("batch_plan")
    if frozen is not None:
        by_identity = {item["entry_id"]: item for item in entries}
        covered = []
        for number, batch in enumerate(frozen, 1):
            if batch["batch_id"] != f"content-304-{number:04}" or not batch["entry_ids"]:
                raise ValueError("Frozen batch identifiers must remain ordered and non-empty")
            covered.extend(batch["entry_ids"])
            if any(identity not in by_identity for identity in batch["entry_ids"]):
                raise ValueError("Frozen batch contains an unknown entry")
            pending.extend(by_identity[identity] for identity in batch["entry_ids"])
            units, estimated, _ = _batch_sizes(version, pending)
            parts = []
            if units > MAX_WORK_UNITS or estimated > MAX_INPUT_BYTES:
                selected = []
                for item in pending:
                    item_units, item_estimated, _ = _batch_sizes(version, [item])
                    if item_units > MAX_WORK_UNITS:
                        raise ValueError("A frozen headword exceeds the work budget")
                    if item_estimated > MAX_INPUT_BYTES:
                        raise ValueError("A frozen headword exceeds its context budget")
                    proposed = selected + [item]
                    part_units, part_estimated, _ = _batch_sizes(version, proposed)
                    if part_units > MAX_WORK_UNITS or part_estimated > MAX_INPUT_BYTES:
                        parts.append(selected)
                        selected = [item]
                    else:
                        selected = proposed
                if selected:
                    parts.append(selected)
            finish_batch()
            if parts:
                execution_parts = []
                for index, selected in enumerate(parts, 1):
                    part_units, part_estimated, part_actual = _batch_sizes(version, selected)
                    execution_parts.append({
                        "input": f"inputs/{batch['batch_id']}-part-{index:04}.json",
                        "entry_ids": [item["entry_id"] for item in selected],
                        "work_units": part_units,
                        "estimated_utf8_bytes": part_estimated,
                        "actual_utf8_bytes": part_actual,
                    })
                batches[-1]["execution_parts"] = execution_parts
        if covered != [item["entry_id"] for item in entries]:
            raise ValueError("Frozen batches must cover the ordered scope exactly once")
    else:
        for item in entries:
            proposed = pending + [item]
            units, estimated, _ = _batch_sizes(version, proposed)
            if units > MAX_WORK_UNITS or estimated > MAX_INPUT_BYTES:
                if not pending:
                    raise ValueError(f"Entry {item['entry_id']!r} exceeds batch budget")
                finish_batch()
                proposed = [item]
                units, estimated, _ = _batch_sizes(version, proposed)
                if units > MAX_WORK_UNITS or estimated > MAX_INPUT_BYTES:
                    raise ValueError(f"Entry {item['entry_id']!r} exceeds batch budget")
            pending.append(item)
        finish_batch()

    tasks = []
    content_keys = []
    for batch in batches:
        key = f"content:{batch['batch_id']}"
        content_keys.append(key)
        tasks.append(_task(key, f"C 内容：{batch['batch_id']}", batch["batch_id"],
                           f"inputs/{batch['batch_id']}.json", version, "pending",
                           ["完成该批全部已知义项及待建设词性", EXAMPLE_ACCEPTANCE,
                            "保留来源与 CoreSense 绑定", "提交后可构建全量核心"]))
        if "execution_parts" in batch:
            tasks[-1]["execution_parts"] = batch["execution_parts"]
    tasks.append(_task("content-complete", "全量内容完成门", "all", "manifest.json", version, "blocked",
                       ["所有内容批次完成", EXAMPLE_ACCEPTANCE, "通过结构和来源校验", "全量核心构建成功"], content_keys))

    for number, title in ((1, "R1 语法配合"), (2, "R2 语义译文"), (3, "R3 修改交叉复核")):
        keys = []
        predecessor = "content-complete" if number == 1 else f"round-{number - 1}-complete"
        for batch in batches:
            key = f"r{number}:{batch['batch_id']}"
            keys.append(key)
            criteria = {
                1: ["核对语法、词性和配合", "记录需修改项及依据"],
                2: ["核对语义和译文", "评估译文自然度", "记录需修改项及依据"],
                3: ["逐项复核修改内容", "确认前两轮问题已处理", "通过交叉复核"],
            }[number]
            tasks.append(_task(key, f"{title}：{batch['batch_id']}", batch["batch_id"],
                               f"inputs/{batch['batch_id']}.json", version, "blocked",
                               [*criteria, EXAMPLE_ACCEPTANCE], [predecessor]))
            if "execution_parts" in batch:
                tasks[-1]["execution_parts"] = batch["execution_parts"]
        gate = f"round-{number}-complete"
        tasks.append(_task(gate, f"第 {number} 轮复核完成门", "all", "manifest.json", version, "blocked",
                           [f"所有 R{number} 批次完成", EXAMPLE_ACCEPTANCE], keys))
    return {"source_version": version, "batches": batches, "tasks": tasks}


def validate_content_batch(source, batch_id):
    """Require complete POS coverage and translated examples for every batch sense."""
    manifest = build_manifest(source)
    batch = next((item for item in manifest["batches"] if item["batch_id"] == batch_id), None)
    if batch is None:
        raise ValueError(f"Unknown content batch: {batch_id}")
    entries = {item["entry_id"]: item for item in source["entries"]}
    sense_count = example_count = 0
    for entry_id in batch["entry_ids"]:
        item = entries[entry_id]
        if item["pending_pos"] or item["status"] != "admitted":
            raise ValueError(f"{entry_id}: pending content or POS groups")
        if not item["senses"]:
            from core_source import validate_pos_exclusions
            exclusions = validate_pos_exclusions(source)
            bindings = item.get("planned_bindings", [])
            if not bindings or any(
                    exclusions.get(binding["frozen_row"], {}).get("entry_id") != entry_id
                    for binding in bindings):
                raise ValueError(f"{entry_id}: unresolved empty headword")
        for record in item["senses"]:
            identity = record["core"]["sense_id"]
            content = record.get("content")
            examples = content.get("examples") if isinstance(content, dict) else None
            if not isinstance(examples, list) or not 1 <= len(examples) <= 3:
                raise ValueError(f"{identity}: each sense requires one to three examples")
            for example in examples:
                for language in ("fr", "en", "zh"):
                    text = example.get(language) if isinstance(example, dict) else None
                    if not isinstance(text, str) or not text.strip():
                        raise ValueError(f"{identity}: example requires non-empty {language} text")
            sense_count += 1
            example_count += len(examples)
    return {"batch_id": batch_id, "entries": len(batch["entry_ids"]),
            "senses": sense_count, "examples": example_count}


def export_batches(source, destination):
    """Validate the full source, then write manifest, task graph, and batch inputs."""
    manifest = build_manifest(source)
    root = Path(destination)
    root.mkdir(parents=True, exist_ok=True)
    batch_entries = {item["entry_id"]: item for item in source["entries"]}
    for batch in manifest["batches"]:
        payload = {"source_version": manifest["source_version"],
                   "entries": [batch_entries[entry_id] for entry_id in batch["entry_ids"]]}
        raw = _compact_bytes(payload)
        if len(raw) > MAX_INPUT_BYTES and not batch.get("execution_parts"):
            raise ValueError(f"Actual input for {batch['batch_id']} exceeds batch budget")
        (root / "inputs").mkdir(exist_ok=True)
        (root / "inputs" / f"{batch['batch_id']}.json").write_bytes(raw)
        for part in batch.get("execution_parts", []):
            payload = {"source_version": manifest["source_version"],
                       "entries": [batch_entries[entry_id] for entry_id in part["entry_ids"]]}
            part_raw = _compact_bytes(payload)
            if len(part_raw) > MAX_INPUT_BYTES or part["work_units"] > MAX_WORK_UNITS:
                raise ValueError(f"Execution input for {batch['batch_id']} exceeds budget")
            (root / part["input"]).write_bytes(part_raw)
    (root / "tasks.json").write_text(json.dumps(manifest["tasks"], ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    (root / "manifest.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return manifest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--check", action="store_true", help="Check the two derived manifests without writing batch inputs")
    parser.add_argument("--validate-content-batch", help="Check complete content and translated examples for one frozen batch")
    args = parser.parse_args()
    from core_source import load_source
    source = load_source(args.source)
    if args.validate_content_batch:
        print(json.dumps(validate_content_batch(source, args.validate_content_batch), ensure_ascii=False))
    elif args.check:
        manifest = build_manifest(source)
        for name, value in (("manifest.json", manifest), ("tasks.json", manifest["tasks"])):
            expected = json.dumps(value, ensure_ascii=False, indent=2) + "\n"
            if (args.destination / name).read_text(encoding="utf-8") != expected:
                raise ValueError(f"Derived {name} differs from the authoritative source; rebuild the manifests")
        print(f"Checked {len(manifest['batches'])} batches and {len(manifest['tasks'])} tasks")
    else:
        manifest = export_batches(source, args.destination)
        print(f"Exported {len(manifest['batches'])} batches and {len(manifest['tasks'])} tasks")


if __name__ == "__main__":
    main()
