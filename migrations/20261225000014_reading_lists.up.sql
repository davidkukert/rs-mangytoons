-- Lists of works made by readers.
CREATE TABLE reading_lists (
    id          UUID PRIMARY KEY,
    user_id     UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    title       TEXT NOT NULL CHECK (char_length(title) BETWEEN 1 AND 80),
    description TEXT NOT NULL DEFAULT '' CHECK (char_length(description) <= 500),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_reading_lists_user ON reading_lists (user_id, updated_at DESC, id);

CREATE TABLE reading_list_works (
    list_id  UUID NOT NULL REFERENCES reading_lists (id) ON DELETE CASCADE,
    work_id  UUID NOT NULL REFERENCES works (id) ON DELETE CASCADE,
    position INT NOT NULL,
    added_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (list_id, work_id)
);
CREATE INDEX idx_reading_list_works_order ON reading_list_works (list_id, position, work_id);
CREATE INDEX idx_reading_list_works_work ON reading_list_works (work_id);
