-- Public pages of readers, off until each one turns theirs on.
CREATE TABLE profiles (
    -- of its own: the page never shows the account
    id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id          UUID NOT NULL UNIQUE REFERENCES users (id) ON DELETE CASCADE,
    is_public        BOOLEAN NOT NULL DEFAULT false,
    bio              TEXT NOT NULL DEFAULT '' CHECK (char_length(bio) <= 300),
    show_lists       BOOLEAN NOT NULL DEFAULT true,
    show_since       BOOLEAN NOT NULL DEFAULT false,
    -- moderation of the name and the bio, as in reading_lists
    version          INT NOT NULL DEFAULT 1,
    words            TEXT[] NOT NULL DEFAULT '{}',
    approved_version INT,
    refused_at       TIMESTAMPTZ,
    hidden_at        TIMESTAMPTZ,
    queued_at        TIMESTAMPTZ,
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_profiles_queue ON profiles (queued_at, id) WHERE queued_at IS NOT NULL;
CREATE INDEX idx_profiles_hidden ON profiles (hidden_at DESC, id DESC) WHERE hidden_at IS NOT NULL;

CREATE TABLE profile_reports (
    profile_id UUID NOT NULL REFERENCES profiles (id) ON DELETE CASCADE,
    user_id    UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    reason     TEXT NOT NULL CHECK (reason IN ('offensive', 'spoiler', 'spam', 'other')),
    version    INT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    closed_at  TIMESTAMPTZ,
    PRIMARY KEY (profile_id, user_id)
);
CREATE INDEX idx_profile_reports_user ON profile_reports (user_id);

CREATE TABLE follows (
    follower_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    -- who is followed
    user_id     UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (follower_id, user_id),
    CHECK (follower_id <> user_id)
);
CREATE INDEX idx_follows_user ON follows (user_id);

CREATE TABLE user_blocks (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    -- who blocked
    user_id    UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    blocked_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (user_id, blocked_id),
    CHECK (user_id <> blocked_id)
);
CREATE INDEX idx_user_blocks_blocked ON user_blocks (blocked_id);

-- When its followers heard about the list: once, however often it is published.
ALTER TABLE reading_lists ADD COLUMN announced_at TIMESTAMPTZ;
UPDATE reading_lists SET announced_at = published_at WHERE published_at IS NOT NULL;
