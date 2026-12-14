-- Recently closed tabs and tab groups (docs/02 §2.3, docs/09 §11.1), and the unread mark of the
-- Reading list (docs/03 §6.5). The Reading list folder itself is made on first use (week 16).
ALTER TABLE tab_session ADD COLUMN group_id  TEXT;        -- NULL = no group
ALTER TABLE tab_session ADD COLUMN closed_at INTEGER;     -- NULL = open; else unix ms it was closed
CREATE INDEX tab_session_closed ON tab_session (closed_at) WHERE closed_at IS NOT NULL;

CREATE TABLE tab_groups (
  group_id   TEXT    PRIMARY KEY,                -- UUID v4 from the app
  title      TEXT    NOT NULL DEFAULT '',
  color      INTEGER NOT NULL DEFAULT 0,         -- 0..5, a DESIGN.md tint
  collapsed  INTEGER NOT NULL DEFAULT 0
) WITHOUT ROWID;

ALTER TABLE bookmarks ADD COLUMN unread INTEGER NOT NULL DEFAULT 0;
