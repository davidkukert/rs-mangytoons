DELETE FROM role_permissions WHERE permission_key = 'sources.manage';
DELETE FROM permissions WHERE key = 'sources.manage';
ALTER TABLE works DROP COLUMN synopsis_untranslated;
DROP TABLE work_sources;
DROP TABLE work_source_settings;
