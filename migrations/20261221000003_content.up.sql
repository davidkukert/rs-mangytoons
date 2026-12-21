-- Reading content: volumes, chapters and pages.

CREATE TABLE volumes (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    work_id     UUID NOT NULL REFERENCES works (id) ON DELETE CASCADE,
    number      INTEGER NOT NULL CHECK (number >= 0),
    title       TEXT NOT NULL DEFAULT '' CHECK (char_length(title) <= 300),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at  TIMESTAMPTZ
);
CREATE UNIQUE INDEX idx_volumes_work_number ON volumes (work_id, number) WHERE deleted_at IS NULL;

CREATE TABLE chapters (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    work_id             UUID NOT NULL REFERENCES works (id) ON DELETE CASCADE,
    volume_id           UUID REFERENCES volumes (id) ON DELETE SET NULL,
    number              DOUBLE PRECISION NOT NULL CHECK (number >= 0),
    title               TEXT NOT NULL DEFAULT '' CHECK (char_length(title) <= 300),
    language            TEXT NOT NULL DEFAULT 'pt-BR' CHECK (language ~ '^[a-z]{2,3}(-[A-Za-z0-9]{2,8})?$'),
    position            INTEGER NOT NULL,
    publication_status  TEXT NOT NULL DEFAULT 'draft'
                        CHECK (publication_status IN ('draft', 'published')),
    page_count          INTEGER NOT NULL DEFAULT 0 CHECK (page_count >= 0),
    published_at        TIMESTAMPTZ,
    created_by          UUID REFERENCES users (id) ON DELETE SET NULL,
    updated_by          UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at          TIMESTAMPTZ
);
CREATE UNIQUE INDEX idx_chapters_work_number_lang ON chapters (work_id, number, language)
    WHERE deleted_at IS NULL;
CREATE INDEX idx_chapters_work_position ON chapters (work_id, position, id) WHERE deleted_at IS NULL;
CREATE INDEX idx_chapters_published ON chapters (published_at DESC)
    WHERE deleted_at IS NULL AND publication_status = 'published';

CREATE TABLE pages (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    chapter_id  UUID NOT NULL REFERENCES chapters (id) ON DELETE CASCADE,
    media_id    UUID NOT NULL REFERENCES media (id) ON DELETE RESTRICT,
    page_number INTEGER NOT NULL CHECK (page_number >= 1),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT uq_pages_chapter_number UNIQUE (chapter_id, page_number) DEFERRABLE INITIALLY IMMEDIATE
);
CREATE UNIQUE INDEX idx_pages_media ON pages (media_id);
