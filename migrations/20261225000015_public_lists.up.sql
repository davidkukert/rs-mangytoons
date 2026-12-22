-- Lists their owners make public, with moderation.
ALTER TABLE reading_lists
    ADD COLUMN is_public        BOOLEAN NOT NULL DEFAULT false,
    -- grows with each change of the texts: a moderator only decides on what they read
    ADD COLUMN version          INT NOT NULL DEFAULT 1,
    -- banned words in the texts; with any, the list waits for approval
    ADD COLUMN words            TEXT[] NOT NULL DEFAULT '{}',
    ADD COLUMN approved_version INT,
    ADD COLUMN refused_at       TIMESTAMPTZ,
    -- hidden by a moderator (reversible)
    ADD COLUMN hidden_at        TIMESTAMPTZ,
    -- waiting for a moderator: to be approved, or reported
    ADD COLUMN queued_at        TIMESTAMPTZ;
CREATE INDEX idx_reading_lists_queue ON reading_lists (queued_at, id) WHERE queued_at IS NOT NULL;
CREATE INDEX idx_reading_lists_hidden ON reading_lists (hidden_at DESC, id DESC) WHERE hidden_at IS NOT NULL;

CREATE TABLE list_reports (
    list_id    UUID NOT NULL REFERENCES reading_lists (id) ON DELETE CASCADE,
    user_id    UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    reason     TEXT NOT NULL CHECK (reason IN ('offensive', 'spoiler', 'spam', 'other')),
    -- of the texts: new ones can be reported again
    version    INT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    closed_at  TIMESTAMPTZ,
    PRIMARY KEY (list_id, user_id)
);
CREATE INDEX idx_list_reports_user ON list_reports (user_id);

ALTER TABLE comment_settings ADD COLUMN lists_enabled BOOLEAN NOT NULL DEFAULT true;

-- Notices that are not about a chapter.
CREATE TABLE user_notices (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id    UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    kind       TEXT NOT NULL,
    list_id    UUID REFERENCES reading_lists (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    read_at    TIMESTAMPTZ
);
CREATE INDEX idx_user_notices_user ON user_notices (user_id, created_at DESC, id DESC);
CREATE INDEX idx_user_notices_list ON user_notices (list_id);
CREATE INDEX idx_user_notices_created ON user_notices (created_at);
