-- What a group sends, who looks at it, and how much it may send.
ALTER TABLE scan_groups
    -- publishes without anyone looking at it first
    ADD COLUMN trusted BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN max_bytes BIGINT NOT NULL DEFAULT 5368709120 CHECK (max_bytes > 0),
    ADD COLUMN max_chapters_day INT NOT NULL DEFAULT 20 CHECK (max_chapters_day BETWEEN 1 AND 500);

-- Whose space a file uses.
ALTER TABLE media ADD COLUMN group_id UUID REFERENCES scan_groups (id) ON DELETE SET NULL;
CREATE INDEX idx_media_group ON media (group_id) WHERE group_id IS NOT NULL;

CREATE TABLE chapter_reviews (
    chapter_id   UUID PRIMARY KEY REFERENCES chapters (id) ON DELETE CASCADE,
    group_id     UUID NOT NULL REFERENCES scan_groups (id) ON DELETE CASCADE,
    state        TEXT NOT NULL DEFAULT 'waiting' CHECK (state IN ('waiting', 'approved', 'returned')),
    -- why it was returned
    note         TEXT NOT NULL DEFAULT '',
    -- when the group wants it out; NULL: as soon as it is approved
    publish_at   TIMESTAMPTZ,
    submitted_by UUID REFERENCES users (id) ON DELETE SET NULL,
    submitted_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    decided_by   UUID REFERENCES users (id) ON DELETE SET NULL,
    decided_at   TIMESTAMPTZ
);
CREATE INDEX idx_chapter_reviews_waiting ON chapter_reviews (submitted_at, chapter_id) WHERE state = 'waiting';

-- Who said there is authorization for each chapter sent. Only grows.
CREATE TABLE chapter_declarations (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    chapter_id  UUID REFERENCES chapters (id) ON DELETE SET NULL,
    group_id    UUID REFERENCES scan_groups (id) ON DELETE SET NULL,
    user_id     UUID REFERENCES users (id) ON DELETE SET NULL,
    -- as they were then
    group_name  TEXT NOT NULL,
    subject     TEXT NOT NULL,
    statement   TEXT NOT NULL,
    declared_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_chapter_declarations_chapter ON chapter_declarations (chapter_id, declared_at DESC);

-- Works a group would like to translate.
CREATE TABLE work_suggestions (
    id           UUID PRIMARY KEY,
    group_id     UUID NOT NULL REFERENCES scan_groups (id) ON DELETE CASCADE,
    suggested_by UUID REFERENCES users (id) ON DELETE SET NULL,
    title        TEXT NOT NULL CHECK (char_length(title) BETWEEN 1 AND 300),
    link         TEXT NOT NULL DEFAULT '',
    note         TEXT NOT NULL DEFAULT '' CHECK (char_length(note) <= 1000),
    status       TEXT NOT NULL DEFAULT 'waiting' CHECK (status IN ('waiting', 'accepted', 'refused')),
    answer       TEXT NOT NULL DEFAULT '',
    work_id      UUID REFERENCES works (id) ON DELETE SET NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    decided_at   TIMESTAMPTZ
);
CREATE INDEX idx_work_suggestions_group ON work_suggestions (group_id, created_at DESC);
CREATE INDEX idx_work_suggestions_waiting ON work_suggestions (created_at) WHERE status = 'waiting';
