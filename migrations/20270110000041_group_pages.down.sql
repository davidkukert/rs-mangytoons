DELETE FROM group_notices WHERE group_id IS NULL OR kind IN ('group_created', 'group_refused');
ALTER TABLE group_notices DROP CONSTRAINT group_notices_kind_check;
ALTER TABLE group_notices ADD CONSTRAINT group_notices_kind_check CHECK (kind IN ('group_invite', 'group_approved',
    'group_returned', 'group_work_accepted', 'group_work_refused', 'group_taken_down'));
ALTER TABLE group_notices ALTER COLUMN group_id SET NOT NULL;
DROP TABLE group_reports;
DROP TABLE group_requests;
ALTER TABLE site_settings DROP COLUMN group_requests;
DROP TABLE group_follows;
