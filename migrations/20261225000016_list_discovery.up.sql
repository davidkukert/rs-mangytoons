-- Finding and liking public lists, and copying them to a collection.
ALTER TABLE reading_lists
    ADD COLUMN published_at TIMESTAMPTZ,
    ADD COLUMN like_count   INT NOT NULL DEFAULT 0,
    -- the name in lower case, without accents or punctuation
    ADD COLUMN search_text  TEXT NOT NULL DEFAULT '';
UPDATE reading_lists SET search_text = lower(title), published_at = CASE WHEN is_public THEN updated_at END;
CREATE INDEX idx_reading_lists_recent ON reading_lists (published_at DESC, id DESC) WHERE is_public AND hidden_at IS NULL;
CREATE INDEX idx_reading_lists_liked ON reading_lists (like_count DESC, id DESC) WHERE is_public AND hidden_at IS NULL;

CREATE TABLE list_likes (
    list_id    UUID NOT NULL REFERENCES reading_lists (id) ON DELETE CASCADE,
    user_id    UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (list_id, user_id)
);
CREATE INDEX idx_list_likes_user ON list_likes (user_id, created_at DESC, list_id DESC);

-- who made the list a collection came from
ALTER TABLE collections ADD COLUMN credit_user_id UUID REFERENCES users (id) ON DELETE SET NULL;
CREATE INDEX idx_collections_credit ON collections (credit_user_id) WHERE credit_user_id IS NOT NULL;
