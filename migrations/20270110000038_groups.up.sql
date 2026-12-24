-- Groups that translate (scanlators) and the chapters they are credited for.
-- What readers and the 0.10 use is not changed: everything is on the side.
CREATE TABLE scan_groups (
    id            UUID PRIMARY KEY,
    slug          TEXT NOT NULL UNIQUE,
    name          TEXT NOT NULL CHECK (char_length(name) BETWEEN 2 AND 80),
    description   TEXT NOT NULL DEFAULT '' CHECK (char_length(description) <= 2000),
    -- [{ "label": "...", "url": "https://..." }]
    links         JSONB NOT NULL DEFAULT '[]' CHECK (jsonb_typeof(links) = 'array'),
    -- the group receives there; no money goes through the site
    donation_url  TEXT NOT NULL DEFAULT '' CHECK (char_length(donation_url) <= 300),
    -- suspended: nobody sees it. closed: its page stays, nobody works in it
    status        TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'suspended', 'closed')),
    -- why, for the team of the site
    status_note   TEXT NOT NULL DEFAULT '',
    -- a picture of the kind 'cover': older versions know how to clean it
    logo_media_id UUID REFERENCES media (id) ON DELETE SET NULL,
    created_by    UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX idx_scan_groups_name ON scan_groups (lower(name));

-- Credit. Without a row the chapter has no group.
CREATE TABLE chapter_groups (
    chapter_id UUID NOT NULL REFERENCES chapters (id) ON DELETE CASCADE,
    group_id   UUID NOT NULL REFERENCES scan_groups (id) ON DELETE CASCADE,
    position   SMALLINT NOT NULL,
    PRIMARY KEY (chapter_id, group_id)
);
CREATE INDEX idx_chapter_groups_group ON chapter_groups (group_id, chapter_id);

INSERT INTO permissions (key, description) VALUES
    ('groups.manage', 'Cadastrar grupos de tradução, revisar os envios e dar os créditos');
INSERT INTO role_permissions (role_id, permission_key)
SELECT id, 'groups.manage' FROM roles WHERE key = 'admin';
