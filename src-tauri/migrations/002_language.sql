ALTER TABLE settings ADD COLUMN language TEXT NOT NULL DEFAULT 'ru' CHECK(language IN ('ru','en','uk','pl'));
PRAGMA user_version=2;
