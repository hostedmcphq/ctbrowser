-- Images and videos the data saver held back, per day
-- (docs/superpowers/specs/2026-12-31-site-report-and-week-design.md).
ALTER TABLE stats_daily ADD COLUMN held INTEGER NOT NULL DEFAULT 0;
