CREATE TABLE sync_state (
    id INTEGER PRIMARY KEY CHECK(id = 1),
    dataset_id TEXT NOT NULL DEFAULT (lower(hex(randomblob(16)))),
    replica_id TEXT NOT NULL DEFAULT (lower(hex(randomblob(16)))),
    epoch INTEGER NOT NULL DEFAULT 1 CHECK(epoch > 0),
    drive_folder_id TEXT,
    drive_folder_name TEXT,
    drive_changes_page_token TEXT,
    auto_sync_interval_min INTEGER NOT NULL DEFAULT 5 CHECK(auto_sync_interval_min IN (0,5,15,30)),
    next_seq INTEGER NOT NULL DEFAULT 1 CHECK(next_seq > 0),
    last_checkpoint_id TEXT,
    ops_since_checkpoint INTEGER NOT NULL DEFAULT 0,
    segments_since_checkpoint INTEGER NOT NULL DEFAULT 0,
    last_sync_at TEXT,
    status TEXT NOT NULL DEFAULT 'disconnected',
    write_group_id TEXT,
    created_by_replica TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
INSERT INTO sync_state(id) VALUES(1);
UPDATE sync_state SET created_by_replica=replica_id WHERE id=1;

CREATE TABLE sync_entity_identities (
    entity_kind TEXT NOT NULL CHECK(entity_kind IN ('vocabulary','grammar','category','card')),
    local_id INTEGER NOT NULL,
    sync_id TEXT NOT NULL,
    generation INTEGER NOT NULL DEFAULT 1 CHECK(generation > 0),
    parent_op_id TEXT,
    PRIMARY KEY(entity_kind, local_id),
    UNIQUE(entity_kind, sync_id)
);
INSERT INTO sync_entity_identities(entity_kind, local_id, sync_id)
SELECT record_kind, id, CASE WHEN record_kind = 'grammar'
    THEN (SELECT exchange_id FROM grammar_exchange_identities WHERE record_id = vocabulary.id)
    ELSE lower(hex(randomblob(16))) END FROM vocabulary;
INSERT INTO sync_entity_identities(entity_kind, local_id, sync_id)
SELECT 'category', id, lower(hex(randomblob(16))) FROM learning_categories;
INSERT INTO sync_entity_identities(entity_kind, local_id, sync_id)
SELECT 'card', id, lower(hex(randomblob(16))) FROM review_cards;

CREATE TRIGGER sync_vocabulary_identity AFTER INSERT ON vocabulary
WHEN NEW.record_kind = 'vocabulary'
BEGIN
    INSERT INTO sync_entity_identities(entity_kind,local_id,sync_id)
    VALUES('vocabulary',NEW.id,lower(hex(randomblob(16))));
END;
CREATE TRIGGER sync_grammar_identity AFTER INSERT ON grammar_exchange_identities
BEGIN
    INSERT INTO sync_entity_identities(entity_kind,local_id,sync_id)
    VALUES('grammar',NEW.record_id,NEW.exchange_id);
END;
CREATE TRIGGER sync_grammar_exchange_update AFTER UPDATE OF exchange_id ON grammar_exchange_identities
BEGIN
    UPDATE sync_entity_identities SET sync_id=NEW.exchange_id
    WHERE entity_kind='grammar' AND local_id=NEW.record_id;
END;
CREATE TRIGGER sync_category_identity AFTER INSERT ON learning_categories
BEGIN
    INSERT INTO sync_entity_identities(entity_kind,local_id,sync_id)
    VALUES('category',NEW.id,lower(hex(randomblob(16))));
END;
CREATE TRIGGER sync_card_identity AFTER INSERT ON review_cards
BEGIN
    INSERT INTO sync_entity_identities(entity_kind,local_id,sync_id)
    VALUES('card',NEW.id,lower(hex(randomblob(16))));
END;
CREATE TRIGGER sync_record_identity_delete AFTER DELETE ON vocabulary
BEGIN
    DELETE FROM sync_entity_identities WHERE entity_kind=OLD.record_kind AND local_id=OLD.id;
END;
CREATE TRIGGER sync_category_identity_delete AFTER DELETE ON learning_categories
BEGIN
    DELETE FROM sync_entity_identities WHERE entity_kind='category' AND local_id=OLD.id;
END;
CREATE TRIGGER sync_card_identity_delete AFTER DELETE ON review_cards
BEGIN
    DELETE FROM sync_entity_identities WHERE entity_kind='card' AND local_id=OLD.id;
END;

CREATE TABLE sync_tombstones (
    entity_kind TEXT NOT NULL CHECK(entity_kind IN ('vocabulary','grammar','category','card')),
    sync_id TEXT NOT NULL,
    generation INTEGER NOT NULL CHECK(generation > 0),
    deleted_by_op TEXT NOT NULL,
    deleted_at INTEGER NOT NULL,
    context_json TEXT,
    PRIMARY KEY(entity_kind, sync_id, generation)
);
CREATE TABLE sync_outbox (
    seq INTEGER PRIMARY KEY CHECK(seq > 0),
    replica_id TEXT NOT NULL,
    op_id TEXT NOT NULL UNIQUE,
    tx_group_id TEXT NOT NULL,
    op_type TEXT NOT NULL,
    entity_kind TEXT,
    entity_sync_id TEXT,
    payload_json TEXT NOT NULL,
    created_at TEXT NOT NULL,
    batch_id TEXT,
    published_at TEXT
);
CREATE TABLE sync_batches (
    batch_id TEXT PRIMARY KEY,
    start_seq INTEGER NOT NULL,
    end_seq INTEGER NOT NULL,
    record_count INTEGER NOT NULL,
    byte_len INTEGER NOT NULL,
    sha256 TEXT NOT NULL,
    drive_file_id TEXT,
    commit_id TEXT,
    commit_drive_file_id TEXT,
    state TEXT NOT NULL CHECK(state IN ('frozen','uploading_object','uploading_commit','published','quarantined'))
);
CREATE TABLE sync_remote_frontiers (
    replica_id TEXT PRIMARY KEY,
    max_contiguous_seq INTEGER NOT NULL CHECK(max_contiguous_seq >= 0),
    commit_id TEXT
);
CREATE TABLE sync_applied_ops (
    op_id TEXT PRIMARY KEY,
    replica_id TEXT NOT NULL,
    seq INTEGER NOT NULL,
    content_sha256 TEXT NOT NULL,
    applied_at TEXT NOT NULL,
    UNIQUE(replica_id, seq)
);
CREATE TABLE sync_conflicts (
    conflict_id TEXT PRIMARY KEY,
    conflict_kind TEXT NOT NULL CHECK(conflict_kind IN ('note_content','headword_merge','card_progress','category_rename')),
    entity_kind TEXT NOT NULL,
    entity_sync_id TEXT NOT NULL,
    entity_json TEXT,
    base_json TEXT,
    branch_a_json TEXT NOT NULL,
    branch_b_json TEXT NOT NULL,
    status TEXT NOT NULL CHECK(status IN ('open','resolved')),
    resolved_by_op TEXT
);
CREATE TABLE sync_settings_clock (
    setting_key TEXT PRIMARY KEY CHECK(setting_key IN ('retention_percent','new_limit','review_limit','new_cards_ignore_review_limit','review_auto_enroll')),
    hlc_ms INTEGER NOT NULL,
    hlc_counter INTEGER NOT NULL,
    replica_id TEXT NOT NULL
);
INSERT INTO sync_settings_clock(setting_key,hlc_ms,hlc_counter,replica_id)
SELECT value, 0, 0, replica_id FROM sync_state,
json_each('["retention_percent","new_limit","review_limit","new_cards_ignore_review_limit","review_auto_enroll"]');

-- Keep historical rating and retained-usage provenance when business history is removed.
CREATE TABLE sync_review_history (
    op_id TEXT PRIMARY KEY,
    local_kind TEXT NOT NULL CHECK(local_kind IN ('rating','undo')),
    local_operation TEXT NOT NULL,
    record_json TEXT NOT NULL,
    UNIQUE(local_kind,local_operation)
);
CREATE TABLE sync_retained_usage (
    usage_id TEXT PRIMARY KEY,
    record_json TEXT NOT NULL
);
CREATE TABLE sync_identity_aliases (
    entity_kind TEXT NOT NULL,
    alias_sync_id TEXT NOT NULL,
    canonical_sync_id TEXT NOT NULL,
    generation INTEGER NOT NULL,
    PRIMARY KEY(entity_kind,alias_sync_id)
);
PRAGMA user_version = 22;
