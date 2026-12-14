-- Per-site user agent and images (docs/decisions/2026-12-07-setelan-via.md §5.2, §5.5).
-- user_agent: '' (the browser's), 'desktop', 'iphone', 'android' or 'custom:<text>'.
-- images: 0 = follow Settings.images, 1 = allow, 2 = block.
ALTER TABLE site_settings ADD COLUMN user_agent TEXT NOT NULL DEFAULT '';
ALTER TABLE site_settings ADD COLUMN images INTEGER NOT NULL DEFAULT 0;
