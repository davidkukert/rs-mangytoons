-- Lists edited by a group, and comments on public lists.
CREATE TABLE list_members (
    id        UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    list_id   UUID NOT NULL REFERENCES reading_lists (id) ON DELETE CASCADE,
    user_id   UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    joined_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (list_id, user_id)
);
CREATE INDEX idx_list_members_user ON list_members (user_id, joined_at DESC);

-- One link per list: a new one cancels the other. Only its hash is kept.
CREATE TABLE list_invites (
    list_id    UUID PRIMARY KEY REFERENCES reading_lists (id) ON DELETE CASCADE,
    token_hash BYTEA NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- the owner turns them off in their list
ALTER TABLE reading_lists ADD COLUMN comments_enabled BOOLEAN NOT NULL DEFAULT true;

-- A comment is on a chapter or on a list.
ALTER TABLE comments
    ALTER COLUMN work_id DROP NOT NULL,
    ALTER COLUMN chapter_id DROP NOT NULL,
    ADD COLUMN list_id UUID REFERENCES reading_lists (id) ON DELETE CASCADE,
    ADD CONSTRAINT comments_place CHECK (num_nonnulls(chapter_id, list_id) = 1 AND (work_id IS NULL) = (chapter_id IS NULL));
CREATE INDEX idx_comments_list ON comments (list_id, created_at DESC, id DESC) WHERE list_id IS NOT NULL AND parent_id IS NULL;
