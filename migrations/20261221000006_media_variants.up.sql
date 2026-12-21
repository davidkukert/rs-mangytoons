-- Smaller copies of an image (covers: 160, 320 and 640 px wide), generated on
-- upload: [{ "width", "height", "storageKey", "contentType", "byteSize" }].
ALTER TABLE media ADD COLUMN variants JSONB NOT NULL DEFAULT '[]'::jsonb
    CHECK (jsonb_typeof(variants) = 'array');
