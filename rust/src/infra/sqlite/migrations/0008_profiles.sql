-- Profiles (docs/02 §2.5, ADR-35). The registry lives in the main database; a profile's own
-- database (<data>/profiles/<id>/ct.db) carries the table too and never reads it.
CREATE TABLE profiles (
  id       TEXT    PRIMARY KEY,            -- 'main', else a UUID v4 from the app
  name     TEXT    NOT NULL,               -- '' = the app's translated "Main"
  color    INTEGER NOT NULL,               -- 0..5, the tab group colours
  position INTEGER NOT NULL,
  tabs     INTEGER NOT NULL DEFAULT 0,     -- open tabs at the last saved session
  active   INTEGER NOT NULL DEFAULT 0
);
INSERT INTO profiles (id, name, color, position, tabs, active) VALUES ('main', '', 0, 0, 0, 1);
