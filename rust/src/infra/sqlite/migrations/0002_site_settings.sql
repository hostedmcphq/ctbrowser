-- Site settings (docs/02 §2.3, docs/03 §6.9). 0 = follow the default (Settings, or "ask"),
-- 1 = allow, 2 = block.
ALTER TABLE site_settings ADD COLUMN javascript          INTEGER NOT NULL DEFAULT 0;
ALTER TABLE site_settings ADD COLUMN popups              INTEGER NOT NULL DEFAULT 0;
ALTER TABLE site_settings ADD COLUMN third_party_cookies INTEGER NOT NULL DEFAULT 0;
ALTER TABLE site_settings ADD COLUMN sound               INTEGER NOT NULL DEFAULT 0;
ALTER TABLE site_settings ADD COLUMN camera              INTEGER NOT NULL DEFAULT 0;
ALTER TABLE site_settings ADD COLUMN microphone          INTEGER NOT NULL DEFAULT 0;
ALTER TABLE site_settings ADD COLUMN location            INTEGER NOT NULL DEFAULT 0;
