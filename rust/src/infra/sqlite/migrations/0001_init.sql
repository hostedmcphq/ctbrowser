-- docs/02 §2.1. One transaction, run by infra::sqlite::migrate.

CREATE TABLE schema_meta (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
) WITHOUT ROWID;

-- History: one row per normalized URL
CREATE TABLE history (
  id               INTEGER PRIMARY KEY,
  url              TEXT    NOT NULL UNIQUE,
  host             TEXT    NOT NULL,            -- host without "www." for grouping and ranking
  title            TEXT    NOT NULL DEFAULT '',
  visit_count      INTEGER NOT NULL DEFAULT 1,
  typed_count      INTEGER NOT NULL DEFAULT 0,
  first_visit_at   INTEGER NOT NULL,            -- unix ms
  last_visit_at    INTEGER NOT NULL
);
CREATE INDEX idx_history_last_visit ON history(last_visit_at DESC);
CREATE INDEX idx_history_host       ON history(host);

CREATE TABLE visits (
  id          INTEGER PRIMARY KEY,
  history_id  INTEGER NOT NULL REFERENCES history(id) ON DELETE CASCADE,
  visited_at  INTEGER NOT NULL,
  transition  INTEGER NOT NULL                -- 0 link, 1 typed, 2 bookmark, 3 reload, 4 redirect
);
CREATE INDEX idx_visits_time ON visits(visited_at DESC);
CREATE INDEX idx_visits_history ON visits(history_id);

CREATE TABLE bookmarks (
  id          INTEGER PRIMARY KEY,
  parent_id   INTEGER REFERENCES bookmarks(id) ON DELETE CASCADE,
  kind        INTEGER NOT NULL,                -- 0 bookmark, 1 folder
  url         TEXT,
  title       TEXT    NOT NULL,
  position    INTEGER NOT NULL,                -- order inside the parent, gaps of 1024
  created_at  INTEGER NOT NULL,
  updated_at  INTEGER NOT NULL,
  CHECK ((kind = 0 AND url IS NOT NULL) OR (kind = 1 AND url IS NULL))
);
CREATE INDEX idx_bookmarks_parent ON bookmarks(parent_id, position);
CREATE UNIQUE INDEX idx_bookmarks_url ON bookmarks(url) WHERE kind = 0;

-- Omnibox text index. Contentless; rowid = history.id, or -bookmarks.id for bookmarks.
CREATE VIRTUAL TABLE omnibox_fts USING fts5(
  title, url,
  content = '',
  tokenize = 'unicode61 remove_diacritics 2',
  prefix = '2 3'
);

CREATE TRIGGER history_fts_ai AFTER INSERT ON history BEGIN
  INSERT INTO omnibox_fts(rowid, title, url) VALUES (new.id, new.title, new.url);
END;
CREATE TRIGGER history_fts_ad AFTER DELETE ON history BEGIN
  INSERT INTO omnibox_fts(omnibox_fts, rowid, title, url) VALUES ('delete', old.id, old.title, old.url);
END;
CREATE TRIGGER history_fts_au AFTER UPDATE OF title, url ON history BEGIN
  INSERT INTO omnibox_fts(omnibox_fts, rowid, title, url) VALUES ('delete', old.id, old.title, old.url);
  INSERT INTO omnibox_fts(rowid, title, url) VALUES (new.id, new.title, new.url);
END;
CREATE TRIGGER bookmarks_fts_ai AFTER INSERT ON bookmarks WHEN new.kind = 0 BEGIN
  INSERT INTO omnibox_fts(rowid, title, url) VALUES (-new.id, new.title, new.url);
END;
CREATE TRIGGER bookmarks_fts_ad AFTER DELETE ON bookmarks WHEN old.kind = 0 BEGIN
  INSERT INTO omnibox_fts(omnibox_fts, rowid, title, url) VALUES ('delete', -old.id, old.title, old.url);
END;
CREATE TRIGGER bookmarks_fts_au AFTER UPDATE OF title, url ON bookmarks WHEN new.kind = 0 BEGIN
  INSERT INTO omnibox_fts(omnibox_fts, rowid, title, url) VALUES ('delete', -old.id, old.title, old.url);
  INSERT INTO omnibox_fts(rowid, title, url) VALUES (-new.id, new.title, new.url);
END;

CREATE TABLE downloads (
  id            INTEGER PRIMARY KEY,
  system_id     INTEGER,
  url           TEXT    NOT NULL,
  file_name     TEXT    NOT NULL,
  mime_type     TEXT,
  total_bytes   INTEGER,
  status        INTEGER NOT NULL,              -- 0 pending, 1 running, 2 paused, 3 done, 4 failed, 5 cancelled
  local_uri     TEXT,
  incognito     INTEGER NOT NULL DEFAULT 0,
  created_at    INTEGER NOT NULL,
  finished_at   INTEGER
);
CREATE INDEX idx_downloads_created ON downloads(created_at DESC);

-- Filter lists: the catalog of docs/09 §3.2 plus custom lists
CREATE TABLE filter_lists (
  id              TEXT    PRIMARY KEY,
  grp             TEXT    NOT NULL,            -- ads | privacy | fixes | annoyances_light | annoyances | security | regional | custom
  presets         TEXT    NOT NULL,            -- 'standar,maksimal' | 'maksimal' | ''
  lang            TEXT,                        -- regional: language codes separated by spaces
  title           TEXT    NOT NULL,
  url             TEXT    NOT NULL,
  enabled         INTEGER NOT NULL,
  builtin         INTEGER NOT NULL,            -- 1 = from the catalog, cannot be removed
  etag            TEXT,
  last_modified   TEXT,
  sha256          TEXT,
  size_bytes      INTEGER,
  rule_count      INTEGER,
  expires_hours   INTEGER NOT NULL DEFAULT 96,
  last_checked_at INTEGER,
  last_updated_at INTEGER,
  backoff_until   INTEGER,                     -- unix ms; set after a failure (1 h, 4 h, 24 h)
  fail_count      INTEGER NOT NULL DEFAULT 0,
  last_error      TEXT
) WITHOUT ROWID;

CREATE TABLE site_settings (
  host             TEXT    PRIMARY KEY,        -- registrable domain (eTLD+1)
  adblock_enabled  INTEGER NOT NULL DEFAULT 1,
  cosmetic_enabled INTEGER NOT NULL DEFAULT 1,
  updated_at       INTEGER NOT NULL
) WITHOUT ROWID;

CREATE TABLE stats_daily (
  day              INTEGER PRIMARY KEY,        -- yyyymmdd, device local time
  requests_blocked INTEGER NOT NULL DEFAULT 0,
  trackers_blocked INTEGER NOT NULL DEFAULT 0,
  bytes_saved_est  INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE settings (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL                          -- JSON
) WITHOUT ROWID;

-- Normal tabs only; incognito tabs are never written here.
CREATE TABLE tab_session (
  tab_id       TEXT    PRIMARY KEY,
  position     INTEGER NOT NULL,
  url          TEXT    NOT NULL,
  title        TEXT    NOT NULL DEFAULT '',
  scroll_y     INTEGER NOT NULL DEFAULT 0,
  is_active    INTEGER NOT NULL DEFAULT 0,
  updated_at   INTEGER NOT NULL
) WITHOUT ROWID;

INSERT INTO bookmarks (id, parent_id, kind, url, title, position, created_at, updated_at)
VALUES (1, NULL, 1, NULL, 'Bookmarks', 0, 0, 0);
