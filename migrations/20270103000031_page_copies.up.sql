-- Smaller copies of the pages, made after the upload:
--   waiting  the API makes them within seconds
--   none     not made: older pages, or it stopped halfway (`api media-variants`)
--   done     tried; `variants` lists the ones worth keeping
-- Covers don't use it: their copies are made during the upload.
ALTER TABLE media ADD COLUMN copies_state TEXT NOT NULL DEFAULT 'none'
    CHECK (copies_state IN ('none', 'waiting', 'done'));
CREATE INDEX idx_media_copies_waiting ON media (id) WHERE copies_state = 'waiting';
