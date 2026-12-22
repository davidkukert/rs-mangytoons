DELETE FROM user_notices WHERE kind = 'new_list' OR kind LIKE 'profile\_%';
ALTER TABLE reading_lists DROP COLUMN announced_at;
DROP TABLE user_blocks;
DROP TABLE follows;
DROP TABLE profile_reports;
DROP TABLE profiles;
