DELETE FROM role_permissions WHERE permission_key = 'pages.manage';
DELETE FROM permissions WHERE key = 'pages.manage';
DROP TABLE page_versions;
