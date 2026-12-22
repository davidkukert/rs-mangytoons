DROP TABLE user_notices;
ALTER TABLE comment_settings DROP COLUMN lists_enabled;
DROP TABLE list_reports;
ALTER TABLE reading_lists
    DROP COLUMN is_public, DROP COLUMN version, DROP COLUMN words, DROP COLUMN approved_version,
    DROP COLUMN refused_at, DROP COLUMN hidden_at, DROP COLUMN queued_at;
