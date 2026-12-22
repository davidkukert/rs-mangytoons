ALTER TABLE collections DROP COLUMN credit_user_id;
DROP TABLE list_likes;
ALTER TABLE reading_lists DROP COLUMN published_at, DROP COLUMN like_count, DROP COLUMN search_text;
