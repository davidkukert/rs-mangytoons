DELETE FROM role_permissions WHERE permission_key = 'groups.manage';
DELETE FROM permissions WHERE key = 'groups.manage';
DROP TABLE chapter_groups;
DROP TABLE scan_groups;
