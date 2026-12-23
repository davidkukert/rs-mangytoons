DELETE FROM role_permissions WHERE permission_key = 'stats.view';
DELETE FROM permissions WHERE key = 'stats.view';
DROP TABLE reading_days;
