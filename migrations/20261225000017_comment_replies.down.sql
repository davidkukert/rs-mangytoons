DROP TABLE notification_preferences;
DELETE FROM user_notices WHERE comment_id IS NOT NULL;
ALTER TABLE user_notices DROP COLUMN comment_id;
