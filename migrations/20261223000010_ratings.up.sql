-- Reader ratings: one score (1 to 10) per account and work.
CREATE TABLE ratings (
    user_id    UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    work_id    UUID NOT NULL REFERENCES works (id) ON DELETE CASCADE,
    score      SMALLINT NOT NULL CHECK (score BETWEEN 1 AND 10),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, work_id)
);
CREATE INDEX idx_ratings_work ON ratings (work_id, score);

-- Totals on the work, for cards and sorting. `rating_rank` orders the "best
-- rated" list: 0 while the average is not shown (fewer than 5 ratings, the
-- same limit as domain::rating::MIN_RATINGS), then the average pulled towards
-- 7 as if there were 10 more ratings, so few perfect scores do not win.
ALTER TABLE works
    ADD COLUMN rating_count BIGINT NOT NULL DEFAULT 0 CHECK (rating_count >= 0),
    ADD COLUMN rating_sum   BIGINT NOT NULL DEFAULT 0 CHECK (rating_sum >= 0),
    ADD COLUMN rating_rank  NUMERIC(6, 4) NOT NULL GENERATED ALWAYS AS (
        CASE WHEN rating_count < 5 THEN 0
             ELSE round((rating_sum + 70)::numeric / (rating_count + 10), 4) END
    ) STORED;
CREATE INDEX idx_works_public_rated ON works (rating_rank DESC, id DESC)
    WHERE deleted_at IS NULL AND publication_status = 'published';

-- A trigger keeps the totals right under concurrent ratings and when the
-- ratings of a removed account go away by cascade.
CREATE FUNCTION sync_work_rating() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'INSERT' THEN
        UPDATE works SET rating_count = rating_count + 1, rating_sum = rating_sum + NEW.score
        WHERE id = NEW.work_id;
    ELSIF TG_OP = 'DELETE' THEN
        UPDATE works SET rating_count = rating_count - 1, rating_sum = rating_sum - OLD.score
        WHERE id = OLD.work_id;
    ELSIF NEW.score <> OLD.score THEN
        UPDATE works SET rating_sum = rating_sum + NEW.score - OLD.score
        WHERE id = NEW.work_id;
    END IF;
    RETURN NULL;
END
$$;
CREATE TRIGGER ratings_sync_work AFTER INSERT OR UPDATE OF score OR DELETE ON ratings
    FOR EACH ROW EXECUTE FUNCTION sync_work_rating();
