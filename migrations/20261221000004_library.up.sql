-- Per-user data: library, favorites, reading progress and history.

CREATE TABLE library_entries (
    user_id    UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    work_id    UUID NOT NULL REFERENCES works (id) ON DELETE CASCADE,
    status     TEXT NOT NULL DEFAULT 'reading'
               CHECK (status IN ('reading', 'plan_to_read', 'completed', 'on_hold', 'dropped')),
    added_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, work_id)
);
CREATE INDEX idx_library_user_updated ON library_entries (user_id, updated_at DESC);

CREATE TABLE favorites (
    user_id    UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    work_id    UUID NOT NULL REFERENCES works (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, work_id)
);
CREATE INDEX idx_favorites_user_created ON favorites (user_id, created_at DESC);

-- Latest position per (user, work). `client_updated_at` drives conflict resolution.
CREATE TABLE reading_progress (
    user_id           UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    work_id           UUID NOT NULL REFERENCES works (id) ON DELETE CASCADE,
    chapter_id        UUID NOT NULL REFERENCES chapters (id) ON DELETE CASCADE,
    page_number       INTEGER NOT NULL CHECK (page_number >= 1),
    completed         BOOLEAN NOT NULL DEFAULT false,
    client_updated_at TIMESTAMPTZ NOT NULL,
    device_id         TEXT CHECK (char_length(device_id) <= 64),
    version           BIGINT NOT NULL DEFAULT 1,
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, work_id)
);
CREATE INDEX idx_reading_progress_user_updated ON reading_progress (user_id, updated_at DESC);

-- One row per (user, chapter), refreshed on every read.
CREATE TABLE reading_history (
    user_id      UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    chapter_id   UUID NOT NULL REFERENCES chapters (id) ON DELETE CASCADE,
    work_id      UUID NOT NULL REFERENCES works (id) ON DELETE CASCADE,
    page_number  INTEGER NOT NULL CHECK (page_number >= 1),
    completed    BOOLEAN NOT NULL DEFAULT false,
    first_read_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_read_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, chapter_id)
);
CREATE INDEX idx_reading_history_user_last ON reading_history (user_id, last_read_at DESC);
