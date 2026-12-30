ALTER TABLE sync_state RENAME COLUMN drive_folder_id TO remote_root_id;
ALTER TABLE sync_state RENAME COLUMN drive_folder_name TO remote_root_name;
ALTER TABLE sync_state RENAME COLUMN drive_changes_page_token TO remote_cursor;
ALTER TABLE sync_state ADD COLUMN provider TEXT NOT NULL DEFAULT 'google_drive'
    CHECK(provider IN ('google_drive','onedrive'));
ALTER TABLE sync_batches RENAME COLUMN drive_file_id TO remote_file_id;
ALTER TABLE sync_batches RENAME COLUMN commit_drive_file_id TO commit_remote_file_id;

CREATE TABLE sync_upload_sessions (
    provider TEXT NOT NULL CHECK(provider IN ('google_drive','onedrive')),
    root_id TEXT NOT NULL,
    path TEXT NOT NULL,
    remote_handle_json TEXT NOT NULL CHECK(json_valid(remote_handle_json)),
    PRIMARY KEY(provider, root_id, path)
);
INSERT INTO sync_upload_sessions(provider,root_id,path,remote_handle_json)
SELECT 'google_drive',folder_id,path,json_object('file_id',file_id) FROM sync_upload_ids;
DROP TABLE sync_upload_ids;

UPDATE app_metadata SET key='sync-inventory:google_drive:' || substr(key,22)
WHERE key LIKE 'sync-drive-inventory:%';
PRAGMA user_version = 25;
