-- User scripts (docs/superpowers/specs/2026-12-19-five-features-design.md §5). The header
-- (@name, @match …) is read from the source, so only the source and the switch are stored.
CREATE TABLE user_scripts (
    id INTEGER PRIMARY KEY,
    source TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    created_ms INTEGER NOT NULL
);
