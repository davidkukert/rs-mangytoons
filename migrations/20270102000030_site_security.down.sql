DROP TABLE known_devices;
DROP TABLE recovery_codes;
DROP TABLE two_factor;
DELETE FROM role_permissions WHERE permission_key = 'security.manage';
DELETE FROM permissions WHERE key = 'security.manage';
DROP TRIGGER works_off_air ON works;
DROP FUNCTION set_work_off_air();
ALTER TABLE works DROP COLUMN off_air;
DROP TABLE site_settings;
