DROP TABLE work_suggestions;
DROP TABLE chapter_declarations;
DROP TABLE chapter_reviews;
ALTER TABLE media DROP COLUMN group_id;
ALTER TABLE scan_groups DROP COLUMN max_chapters_day, DROP COLUMN max_bytes, DROP COLUMN trusted;
