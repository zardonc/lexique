CREATE TABLE sync_operation_records (
    op_id TEXT PRIMARY KEY,
    record_json TEXT,
    baseline_json TEXT,
    history_json TEXT,
    CHECK(record_json IS NOT NULL OR baseline_json IS NOT NULL)
);
CREATE TABLE sync_verified_commits (
    commit_id TEXT PRIMARY KEY,
    manifest_json TEXT NOT NULL
);
ALTER TABLE sync_batches ADD COLUMN manifest_json TEXT;
ALTER TABLE sync_batches ADD COLUMN snapshot_jsonl BLOB;
CREATE TRIGGER sync_note_lock BEFORE UPDATE ON vocabulary
WHEN (SELECT write_group_id FROM sync_state WHERE id=1) IS NOT NULL AND EXISTS(
 SELECT 1 FROM sync_conflicts c JOIN sync_entity_identities i ON i.entity_kind=c.entity_kind AND i.sync_id=c.entity_sync_id
 WHERE c.status='open' AND i.entity_kind=OLD.record_kind AND i.local_id=OLD.id)
BEGIN SELECT RAISE(ABORT,'Resolve the sync conflict before editing this record'); END;
CREATE TRIGGER sync_note_delete_lock BEFORE DELETE ON vocabulary
WHEN (SELECT write_group_id FROM sync_state WHERE id=1) IS NOT NULL AND EXISTS(
 SELECT 1 FROM sync_conflicts c JOIN sync_entity_identities i ON i.entity_kind=c.entity_kind AND i.sync_id=c.entity_sync_id
 WHERE c.status='open' AND i.entity_kind=OLD.record_kind AND i.local_id=OLD.id)
BEGIN SELECT RAISE(ABORT,'Resolve the sync conflict before deleting this record'); END;
CREATE VIEW sync_locked_cards AS
 SELECT r.id AS card_id FROM review_cards r JOIN sync_entity_identities i ON
 (i.entity_kind='card' AND i.local_id=r.id) OR (i.entity_kind IN ('grammar','vocabulary') AND i.local_id=r.vocabulary_id)
 JOIN sync_conflicts c ON c.entity_kind=i.entity_kind AND c.entity_sync_id=i.sync_id WHERE c.status='open';
CREATE TRIGGER sync_grammar_card_lock BEFORE UPDATE ON grammar_cards
WHEN (SELECT write_group_id FROM sync_state WHERE id=1) IS NOT NULL AND EXISTS(SELECT 1 FROM sync_locked_cards WHERE card_id=OLD.card_id)
BEGIN SELECT RAISE(ABORT,'Resolve the sync conflict before editing this card'); END;
CREATE TRIGGER sync_progress_lock BEFORE UPDATE ON review_progress
WHEN (SELECT write_group_id FROM sync_state WHERE id=1) IS NOT NULL AND EXISTS(SELECT 1 FROM sync_locked_cards WHERE card_id=OLD.card_id)
BEGIN SELECT RAISE(ABORT,'Resolve the sync conflict before reviewing this card'); END;
CREATE TRIGGER sync_progress_insert_lock BEFORE INSERT ON review_progress
WHEN (SELECT write_group_id FROM sync_state WHERE id=1) IS NOT NULL AND EXISTS(SELECT 1 FROM sync_locked_cards WHERE card_id=NEW.card_id)
BEGIN SELECT RAISE(ABORT,'Resolve the sync conflict before reviewing this card'); END;
CREATE TRIGGER sync_category_lock BEFORE UPDATE ON learning_categories
WHEN (SELECT write_group_id FROM sync_state WHERE id=1) IS NOT NULL AND EXISTS(
 SELECT 1 FROM sync_conflicts c JOIN sync_entity_identities i ON i.entity_kind='category' AND i.sync_id=c.entity_sync_id
 WHERE c.status='open' AND c.entity_kind='category' AND i.local_id=OLD.id)
BEGIN SELECT RAISE(ABORT,'Resolve the sync conflict before renaming this category'); END;
CREATE TRIGGER sync_conflict_queue_insert AFTER INSERT ON sync_conflicts
BEGIN INSERT INTO review_queue_changes(kind) VALUES('context'); END;
CREATE TRIGGER sync_conflict_queue_update AFTER UPDATE ON sync_conflicts
BEGIN INSERT INTO review_queue_changes(kind) VALUES('context'); END;
PRAGMA user_version = 23;
