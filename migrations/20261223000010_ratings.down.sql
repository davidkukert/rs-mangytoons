DROP TABLE ratings;
DROP FUNCTION sync_work_rating();
DROP INDEX idx_works_public_rated;
ALTER TABLE works
    DROP COLUMN rating_rank,
    DROP COLUMN rating_sum,
    DROP COLUMN rating_count;
