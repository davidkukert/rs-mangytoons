-- Scheduled publication. A scheduled chapter stays a draft until the API's
-- periodic job publishes it. No CHECK ties the column to the draft status:
-- v0.2 knows nothing about it, and must keep working after a rollback.
ALTER TABLE chapters ADD COLUMN scheduled_at TIMESTAMPTZ;
CREATE INDEX idx_chapters_scheduled ON chapters (scheduled_at)
    WHERE scheduled_at IS NOT NULL AND deleted_at IS NULL AND publication_status = 'draft';
