-- Indexes found while reviewing real query plans (phase 11).

-- Favorite counts per work (catalog cards, dashboard top works).
CREATE INDEX idx_favorites_work ON favorites (work_id);

-- Dashboard: active readers per day / last 7 days.
CREATE INDEX idx_reading_history_last_read ON reading_history (last_read_at);

-- Media garbage collection and ON DELETE SET NULL on works.cover_media_id.
CREATE INDEX idx_media_deleted ON media (deleted_at) WHERE deleted_at IS NOT NULL;
CREATE INDEX idx_works_cover_media ON works (cover_media_id) WHERE cover_media_id IS NOT NULL;

-- Cascades when a work is purged.
CREATE INDEX idx_library_entries_work ON library_entries (work_id);
CREATE INDEX idx_reading_progress_work ON reading_progress (work_id);
CREATE INDEX idx_reading_history_chapter ON reading_history (chapter_id);
CREATE INDEX idx_reading_history_work ON reading_history (work_id);
