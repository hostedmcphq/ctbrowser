-- Desktop windows in the tab session (week 33, docs/09 §2.6). `window_id`, because WINDOW is an
-- SQLite keyword. Phones leave it 0 and never write tab_windows.
ALTER TABLE tab_session ADD COLUMN window_id INTEGER NOT NULL DEFAULT 0;
CREATE TABLE tab_windows (
    window_id INTEGER PRIMARY KEY,
    x INTEGER NOT NULL,
    y INTEGER NOT NULL,
    width INTEGER NOT NULL,
    height INTEGER NOT NULL,
    maximized INTEGER NOT NULL DEFAULT 0
);
