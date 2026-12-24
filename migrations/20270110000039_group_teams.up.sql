-- The people of each group, the works it may translate and the notices it gets.
CREATE TABLE group_members (
    group_id   UUID NOT NULL REFERENCES scan_groups (id) ON DELETE CASCADE,
    user_id    UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    role       TEXT NOT NULL DEFAULT 'member' CHECK (role IN ('leader', 'member')),
    -- NULL: invited, hasn't answered yet
    joined_at  TIMESTAMPTZ,
    -- the person agreed to appear on the page of the group
    shown      BOOLEAN NOT NULL DEFAULT false,
    invited_by UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (group_id, user_id)
);
CREATE INDEX idx_group_members_user ON group_members (user_id);

-- A group only touches chapters of these works that are credited to it.
CREATE TABLE group_works (
    group_id    UUID NOT NULL REFERENCES scan_groups (id) ON DELETE CASCADE,
    work_id     UUID NOT NULL REFERENCES works (id) ON DELETE CASCADE,
    assigned_by UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (group_id, work_id)
);
CREATE INDEX idx_group_works_work ON group_works (work_id);

-- Apart from user_notices: the 0.10 does not know these kinds.
CREATE TABLE group_notices (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id    UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    group_id   UUID NOT NULL REFERENCES scan_groups (id) ON DELETE CASCADE,
    kind       TEXT NOT NULL CHECK (kind IN ('group_invite', 'group_approved', 'group_returned',
                   'group_work_accepted', 'group_work_refused', 'group_taken_down')),
    -- what it is about, as it was then: "Work · chapter 5"
    subject    TEXT NOT NULL DEFAULT '',
    note       TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    read_at    TIMESTAMPTZ
);
CREATE INDEX idx_group_notices_user ON group_notices (user_id, created_at DESC);
