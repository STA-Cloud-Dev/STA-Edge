CREATE TABLE IF NOT EXISTS cloud_profiles (
 id TEXT PRIMARY KEY, name TEXT NOT NULL, engine TEXT NOT NULL,
 location TEXT NOT NULL, workspace_id TEXT NOT NULL, identity TEXT NOT NULL UNIQUE,
 connection BLOB NOT NULL
);
INSERT OR IGNORE INTO schema_version(version) VALUES(2);
