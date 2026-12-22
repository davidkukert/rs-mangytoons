-- Offline reading for subscribers: the panel can forbid it in a work.
ALTER TABLE works ADD COLUMN downloads_allowed BOOLEAN NOT NULL DEFAULT true;
