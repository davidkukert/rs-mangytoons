-- What was taken down stays a draft.
DELETE FROM role_permissions WHERE permission_key = 'copyright.manage';
DELETE FROM permissions WHERE key = 'copyright.manage';
ALTER TABLE chapters DROP COLUMN taken_down;
ALTER TABLE works DROP COLUMN taken_down;
DROP TABLE copyright_claims;
