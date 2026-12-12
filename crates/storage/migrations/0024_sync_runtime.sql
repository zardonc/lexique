ALTER TABLE sync_outbox RENAME TO sync_outbox_previous;
CREATE TABLE sync_outbox (
    seq INTEGER NOT NULL CHECK(seq > 0),
    replica_id TEXT NOT NULL,
    op_id TEXT NOT NULL UNIQUE,
    tx_group_id TEXT NOT NULL,
    op_type TEXT NOT NULL,
    entity_kind TEXT,
    entity_sync_id TEXT,
    payload_json TEXT NOT NULL,
    created_at TEXT NOT NULL,
    batch_id TEXT,
    published_at TEXT,
    PRIMARY KEY(replica_id, seq)
);
INSERT INTO sync_outbox SELECT * FROM sync_outbox_previous;
DROP TABLE sync_outbox_previous;
ALTER TABLE sync_state ADD COLUMN installation_id TEXT;
CREATE TABLE sync_upload_ids (
    folder_id TEXT NOT NULL,
    path TEXT NOT NULL,
    file_id TEXT NOT NULL,
    PRIMARY KEY(folder_id, path)
);
CREATE TABLE sync_cycle_history (
    id INTEGER PRIMARY KEY,
    started_at TEXT NOT NULL,
    finished_at TEXT NOT NULL,
    status TEXT NOT NULL,
    applied INTEGER NOT NULL,
    published INTEGER NOT NULL,
    pending INTEGER NOT NULL,
    error TEXT
);
CREATE TABLE sync_media_anomalies (
    path TEXT PRIMARY KEY,
    reason TEXT NOT NULL
);
PRAGMA user_version = 24;
