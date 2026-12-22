-- Comments on chapters, with one level of replies.
CREATE TABLE comments (
    id         UUID PRIMARY KEY,
    work_id    UUID NOT NULL REFERENCES works (id) ON DELETE CASCADE,
    chapter_id UUID NOT NULL REFERENCES chapters (id) ON DELETE CASCADE,
    parent_id  UUID REFERENCES comments (id) ON DELETE CASCADE,
    user_id    UUID REFERENCES users (id) ON DELETE SET NULL,
    body       TEXT NOT NULL CHECK (char_length(body) <= 1000),
    spoiler    BOOLEAN NOT NULL DEFAULT false,
    -- grows with each edit: a moderator only decides on the text they read
    version    INT NOT NULL DEFAULT 1,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    edited_at  TIMESTAMPTZ,
    -- hidden by a moderator (reversible)
    hidden_at  TIMESTAMPTZ,
    -- removed by the author or a moderator; the text is erased
    deleted_at TIMESTAMPTZ,
    -- waiting for a moderator: reported, or with banned words
    queued_at  TIMESTAMPTZ,
    words      TEXT[] NOT NULL DEFAULT '{}',
    CHECK ((deleted_at IS NOT NULL) = (body = '')),
    CHECK (deleted_at IS NULL OR queued_at IS NULL)
);
CREATE INDEX idx_comments_chapter ON comments (chapter_id, created_at DESC, id DESC) WHERE parent_id IS NULL;
CREATE INDEX idx_comments_replies ON comments (parent_id, created_at, id) WHERE parent_id IS NOT NULL;
CREATE INDEX idx_comments_queue ON comments (queued_at, id) WHERE queued_at IS NOT NULL;
CREATE INDEX idx_comments_hidden ON comments (hidden_at DESC, id DESC) WHERE hidden_at IS NOT NULL;
CREATE INDEX idx_comments_user ON comments (user_id);
CREATE INDEX idx_comments_work ON comments (work_id);

CREATE TABLE comment_reports (
    comment_id UUID NOT NULL REFERENCES comments (id) ON DELETE CASCADE,
    user_id    UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    reason     TEXT NOT NULL CHECK (reason IN ('offensive', 'spoiler', 'spam', 'other')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- a moderator decided
    closed_at  TIMESTAMPTZ,
    PRIMARY KEY (comment_id, user_id)
);
CREATE INDEX idx_comment_reports_user ON comment_reports (user_id);

CREATE TABLE banned_words (
    -- lower case, without accents or punctuation: what is compared
    folded     TEXT PRIMARY KEY,
    word       TEXT NOT NULL CHECK (char_length(word) BETWEEN 2 AND 60),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_by UUID REFERENCES users (id) ON DELETE SET NULL
);

CREATE TABLE comment_suspensions (
    user_id    UUID PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    -- null: until someone lifts it
    until      TIMESTAMPTZ,
    reason     TEXT NOT NULL DEFAULT '' CHECK (char_length(reason) <= 500),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_by UUID REFERENCES users (id) ON DELETE SET NULL
);

-- one row: comments on or off in the whole site
CREATE TABLE comment_settings (
    id      BOOLEAN PRIMARY KEY DEFAULT true CHECK (id),
    enabled BOOLEAN NOT NULL DEFAULT true
);
INSERT INTO comment_settings DEFAULT VALUES;
ALTER TABLE works ADD COLUMN comments_enabled BOOLEAN NOT NULL DEFAULT true;

INSERT INTO permissions (key, description) VALUES
    ('comments.moderate', 'Moderar comentários, palavras proibidas e quem pode comentar');
INSERT INTO role_permissions (role_id, permission_key)
SELECT id, 'comments.moderate' FROM roles WHERE key IN ('admin', 'moderator');
