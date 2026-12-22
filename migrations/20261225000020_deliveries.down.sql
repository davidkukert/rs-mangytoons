DELETE FROM role_permissions WHERE permission_key = 'deliveries.manage';
DELETE FROM permissions WHERE key = 'deliveries.manage';
DROP TABLE deliveries;
DROP TABLE email_settings;
DROP TABLE push_subscriptions;
DELETE FROM user_notices WHERE NOT in_bell;
DELETE FROM notifications WHERE NOT in_bell;
ALTER TABLE user_notices DROP COLUMN in_bell;
ALTER TABLE notifications DROP COLUMN in_bell;
