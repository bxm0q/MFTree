CREATE TABLE settings(
  id INTEGER PRIMARY KEY CHECK (id = 1),
  theme TEXT NOT NULL DEFAULT 'dark',
  size_units TEXT NOT NULL DEFAULT 'binary',
  duplicate_min_bytes INTEGER NOT NULL DEFAULT 1048576,
  confirm_rescan INTEGER NOT NULL DEFAULT 1,
  confirm_history_clear INTEGER NOT NULL DEFAULT 1,
  updated_at INTEGER NOT NULL DEFAULT (unixepoch())
);
INSERT INTO settings(id) VALUES(1);
CREATE TABLE scan_exclusions(
  id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE, created_at INTEGER NOT NULL DEFAULT (unixepoch())
);
CREATE TABLE scan_history(
  id INTEGER PRIMARY KEY, root_path TEXT NOT NULL, serial INTEGER NOT NULL,
  started_at INTEGER NOT NULL, finished_at INTEGER NOT NULL, duration_ms INTEGER NOT NULL,
  file_count INTEGER NOT NULL, directory_count INTEGER NOT NULL, total_bytes INTEGER NOT NULL,
  skipped_count INTEGER NOT NULL, status TEXT NOT NULL
);
CREATE INDEX scans_by_time ON scan_history(finished_at DESC);
CREATE INDEX scans_by_path ON scan_history(root_path,serial,finished_at DESC);
CREATE TABLE cleanup_history(
  id INTEGER PRIMARY KEY, scan_id INTEGER REFERENCES scan_history(id) ON DELETE SET NULL,
  performed_at INTEGER NOT NULL, operation TEXT NOT NULL, root_path TEXT NOT NULL,
  file_count INTEGER NOT NULL, failed_count INTEGER NOT NULL,
  processed_bytes INTEGER NOT NULL, freed_bytes INTEGER, status TEXT NOT NULL, duration_ms INTEGER NOT NULL
);
CREATE INDEX cleanups_by_time ON cleanup_history(performed_at DESC);
PRAGMA user_version=1;
