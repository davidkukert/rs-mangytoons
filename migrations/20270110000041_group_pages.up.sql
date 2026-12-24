-- Groups for readers: following them, asking for one, and saying something is wrong.
CREATE TABLE group_follows (
    group_id   UUID NOT NULL REFERENCES scan_groups (id) ON DELETE CASCADE,
    user_id    UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (group_id, user_id)
);
CREATE INDEX idx_group_follows_user ON group_follows (user_id);

-- Readers can ask for a group of theirs. Off until the panel turns it on.
ALTER TABLE site_settings ADD COLUMN group_requests BOOLEAN NOT NULL DEFAULT false;

CREATE TABLE group_requests (
    id         UUID PRIMARY KEY,
    user_id    UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    name       TEXT NOT NULL CHECK (char_length(name) BETWEEN 2 AND 80),
    link       TEXT NOT NULL DEFAULT '',
    note       TEXT NOT NULL CHECK (char_length(note) BETWEEN 10 AND 1000),
    status     TEXT NOT NULL DEFAULT 'waiting' CHECK (status IN ('waiting', 'accepted', 'refused')),
    answer     TEXT NOT NULL DEFAULT '',
    group_id   UUID REFERENCES scan_groups (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    decided_at TIMESTAMPTZ
);
-- one at a time
CREATE UNIQUE INDEX idx_group_requests_waiting ON group_requests (user_id) WHERE status = 'waiting';

CREATE TABLE group_reports (
    group_id   UUID NOT NULL REFERENCES scan_groups (id) ON DELETE CASCADE,
    user_id    UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    reason     TEXT NOT NULL CHECK (reason IN ('link', 'impersonation', 'content', 'other')),
    details    TEXT NOT NULL DEFAULT '' CHECK (char_length(details) <= 500),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (group_id, user_id)
);

-- A refused request has no group.
ALTER TABLE group_notices ALTER COLUMN group_id DROP NOT NULL;
ALTER TABLE group_notices DROP CONSTRAINT group_notices_kind_check;
ALTER TABLE group_notices ADD CONSTRAINT group_notices_kind_check CHECK (kind IN ('group_invite', 'group_approved',
    'group_returned', 'group_work_accepted', 'group_work_refused', 'group_taken_down', 'group_created', 'group_refused'));
