DELETE FROM role_permissions WHERE permission_key = 'ads.manage';
DELETE FROM permissions WHERE key = 'ads.manage';
DROP TABLE ad_settings;
DROP TABLE ads;
