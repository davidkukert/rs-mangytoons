DELETE FROM comments WHERE list_id IS NOT NULL;
ALTER TABLE comments
    DROP CONSTRAINT comments_place,
    DROP COLUMN list_id,
    ALTER COLUMN work_id SET NOT NULL,
    ALTER COLUMN chapter_id SET NOT NULL;
ALTER TABLE reading_lists DROP COLUMN comments_enabled;
DROP TABLE list_invites;
DROP TABLE list_members;
