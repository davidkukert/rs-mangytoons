-- What the team puts on the reader's home page: highlights, collections and
-- notices. With all of them empty the home page stays automatic.
CREATE TABLE featured_works (
    work_id  UUID PRIMARY KEY REFERENCES works (id) ON DELETE CASCADE,
    position INT NOT NULL
);

CREATE TABLE collections (
    id           UUID PRIMARY KEY,
    slug         TEXT NOT NULL UNIQUE,
    title        TEXT NOT NULL CHECK (char_length(title) BETWEEN 1 AND 80),
    description  TEXT NOT NULL DEFAULT '',
    is_published BOOLEAN NOT NULL DEFAULT false,
    position     INT NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE collection_works (
    collection_id UUID NOT NULL REFERENCES collections (id) ON DELETE CASCADE,
    work_id       UUID NOT NULL REFERENCES works (id) ON DELETE CASCADE,
    position      INT NOT NULL,
    PRIMARY KEY (collection_id, work_id)
);
CREATE INDEX idx_collection_works_work ON collection_works (work_id);

CREATE TABLE announcements (
    id         UUID PRIMARY KEY,
    message    TEXT NOT NULL CHECK (char_length(message) BETWEEN 1 AND 300),
    tone       TEXT NOT NULL CHECK (tone IN ('info', 'warning')),
    link_url   TEXT,
    link_label TEXT,
    starts_at  TIMESTAMPTZ NOT NULL,
    ends_at    TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (ends_at > starts_at)
);

INSERT INTO permissions (key, description) VALUES
    ('showcase.manage', 'Gerenciar destaques, coleções e avisos do início');
INSERT INTO role_permissions (role_id, permission_key)
SELECT id, 'showcase.manage' FROM roles WHERE key IN ('admin', 'editor');
