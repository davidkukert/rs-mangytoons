DELETE FROM role_permissions WHERE permission_key = 'comments.moderate';
DELETE FROM permissions WHERE key = 'comments.moderate';
ALTER TABLE works DROP COLUMN comments_enabled;
DROP TABLE comment_settings;
DROP TABLE comment_suspensions;
DROP TABLE banned_words;
DROP TABLE comment_reports;
DROP TABLE comments;
