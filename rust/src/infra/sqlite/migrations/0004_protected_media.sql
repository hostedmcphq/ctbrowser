-- Protected content (DRM, WebView `RESOURCE_PROTECTED_MEDIA_ID`) per site (docs/03 §6.9):
-- 0 = ask, 1 = allow, 2 = block.
ALTER TABLE site_settings ADD COLUMN protected_media INTEGER NOT NULL DEFAULT 0;
