-- Catalog: media metadata, works, creators and taxonomies.

CREATE TABLE media (
    id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    kind              TEXT NOT NULL CHECK (kind IN ('cover', 'page', 'avatar', 'other')),
    storage_key       TEXT NOT NULL UNIQUE,
    content_type      TEXT NOT NULL CHECK (content_type IN ('image/jpeg', 'image/png', 'image/webp', 'image/gif')),
    byte_size         BIGINT NOT NULL CHECK (byte_size > 0),
    width             INTEGER NOT NULL CHECK (width > 0),
    height            INTEGER NOT NULL CHECK (height > 0),
    checksum_sha256   TEXT NOT NULL CHECK (char_length(checksum_sha256) = 64),
    original_filename TEXT,
    created_by        UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at        TIMESTAMPTZ
);

CREATE TABLE works (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    slug                TEXT NOT NULL CHECK (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$' AND char_length(slug) <= 120),
    title               TEXT NOT NULL CHECK (char_length(title) BETWEEN 1 AND 300),
    alt_titles          TEXT[] NOT NULL DEFAULT '{}',
    synopsis            TEXT NOT NULL DEFAULT '' CHECK (char_length(synopsis) <= 10000),
    work_type           TEXT NOT NULL CHECK (work_type IN ('manga', 'manhwa', 'manhua', 'webtoon', 'comic', 'other')),
    status              TEXT NOT NULL DEFAULT 'ongoing'
                        CHECK (status IN ('ongoing', 'completed', 'hiatus', 'cancelled', 'upcoming')),
    publication_status  TEXT NOT NULL DEFAULT 'draft'
                        CHECK (publication_status IN ('draft', 'published', 'archived')),
    original_language   TEXT NOT NULL DEFAULT 'ja' CHECK (original_language ~ '^[a-z]{2,3}(-[A-Za-z0-9]{2,8})?$'),
    origin_country      TEXT CHECK (origin_country ~ '^[A-Z]{2}$'),
    release_year        INTEGER CHECK (release_year BETWEEN 1800 AND 2200),
    content_rating      TEXT NOT NULL DEFAULT 'safe' CHECK (content_rating IN ('safe', 'suggestive', 'mature')),
    reading_direction   TEXT NOT NULL DEFAULT 'rtl' CHECK (reading_direction IN ('rtl', 'ltr', 'vertical')),
    cover_media_id      UUID REFERENCES media (id) ON DELETE SET NULL,
    metadata            JSONB NOT NULL DEFAULT '{}'::jsonb,
    search_text         TEXT NOT NULL DEFAULT '',
    view_count          BIGINT NOT NULL DEFAULT 0 CHECK (view_count >= 0),
    published_at        TIMESTAMPTZ,
    last_chapter_at     TIMESTAMPTZ,
    created_by          UUID REFERENCES users (id) ON DELETE SET NULL,
    updated_by          UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at          TIMESTAMPTZ
);
CREATE UNIQUE INDEX idx_works_slug ON works (slug) WHERE deleted_at IS NULL;
CREATE INDEX idx_works_search_trgm ON works USING gin (search_text gin_trgm_ops);
CREATE INDEX idx_works_public_updated ON works (updated_at DESC, id DESC)
    WHERE deleted_at IS NULL AND publication_status = 'published';
CREATE INDEX idx_works_public_popular ON works (view_count DESC, id DESC)
    WHERE deleted_at IS NULL AND publication_status = 'published';
CREATE INDEX idx_works_public_latest_chapter ON works (last_chapter_at DESC NULLS LAST, id DESC)
    WHERE deleted_at IS NULL AND publication_status = 'published';
CREATE INDEX idx_works_created ON works (created_at DESC, id DESC);
CREATE INDEX idx_works_title ON works (lower(title), id);

CREATE TABLE creators (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    slug        TEXT NOT NULL CHECK (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$'),
    name        TEXT NOT NULL CHECK (char_length(name) BETWEEN 1 AND 200),
    alt_names   TEXT[] NOT NULL DEFAULT '{}',
    bio         TEXT NOT NULL DEFAULT '',
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at  TIMESTAMPTZ
);
CREATE UNIQUE INDEX idx_creators_slug ON creators (slug) WHERE deleted_at IS NULL;
CREATE INDEX idx_creators_name_trgm ON creators USING gin (lower(name) gin_trgm_ops);

CREATE TABLE work_creators (
    work_id    UUID NOT NULL REFERENCES works (id) ON DELETE CASCADE,
    creator_id UUID NOT NULL REFERENCES creators (id) ON DELETE CASCADE,
    role       TEXT NOT NULL CHECK (role IN ('author', 'artist')),
    position   INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (work_id, creator_id, role)
);
CREATE INDEX idx_work_creators_creator ON work_creators (creator_id);

-- Genres, categories and tags share the same shape.
CREATE TABLE genres (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    slug        TEXT NOT NULL CHECK (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$'),
    name        TEXT NOT NULL CHECK (char_length(name) BETWEEN 1 AND 80),
    description TEXT NOT NULL DEFAULT '',
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at  TIMESTAMPTZ
);
CREATE UNIQUE INDEX idx_genres_slug ON genres (slug) WHERE deleted_at IS NULL;

CREATE TABLE categories (LIKE genres INCLUDING DEFAULTS INCLUDING CONSTRAINTS);
ALTER TABLE categories ADD PRIMARY KEY (id);
CREATE UNIQUE INDEX idx_categories_slug ON categories (slug) WHERE deleted_at IS NULL;

CREATE TABLE tags (LIKE genres INCLUDING DEFAULTS INCLUDING CONSTRAINTS);
ALTER TABLE tags ADD PRIMARY KEY (id);
CREATE UNIQUE INDEX idx_tags_slug ON tags (slug) WHERE deleted_at IS NULL;

CREATE TABLE work_genres (
    work_id  UUID NOT NULL REFERENCES works (id) ON DELETE CASCADE,
    genre_id UUID NOT NULL REFERENCES genres (id) ON DELETE CASCADE,
    PRIMARY KEY (work_id, genre_id)
);
CREATE INDEX idx_work_genres_genre ON work_genres (genre_id);

CREATE TABLE work_categories (
    work_id     UUID NOT NULL REFERENCES works (id) ON DELETE CASCADE,
    category_id UUID NOT NULL REFERENCES categories (id) ON DELETE CASCADE,
    PRIMARY KEY (work_id, category_id)
);
CREATE INDEX idx_work_categories_category ON work_categories (category_id);

CREATE TABLE work_tags (
    work_id UUID NOT NULL REFERENCES works (id) ON DELETE CASCADE,
    tag_id  UUID NOT NULL REFERENCES tags (id) ON DELETE CASCADE,
    PRIMARY KEY (work_id, tag_id)
);
CREATE INDEX idx_work_tags_tag ON work_tags (tag_id);
