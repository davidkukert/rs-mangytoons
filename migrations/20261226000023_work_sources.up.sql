-- Public catalogs the panel can bring the data of a work from. All of them
-- start off: each has its own terms of use.

CREATE TABLE work_source_settings (
    source  TEXT PRIMARY KEY CHECK (source ~ '^[a-z_]{1,30}$'),
    enabled BOOLEAN NOT NULL DEFAULT false
);
INSERT INTO work_source_settings (source) VALUES ('anilist'), ('mangaupdates');

-- Where the data of a work came from.
CREATE TABLE work_sources (
    work_id     UUID NOT NULL REFERENCES works (id) ON DELETE CASCADE,
    source      TEXT NOT NULL REFERENCES work_source_settings (source),
    external_id TEXT NOT NULL CHECK (external_id ~ '^[0-9]{1,18}$'),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (work_id, source)
);
CREATE INDEX idx_work_sources_external ON work_sources (source, external_id);

-- The synopsis came in another language and nobody has rewritten it yet.
ALTER TABLE works ADD COLUMN synopsis_untranslated BOOLEAN NOT NULL DEFAULT false;

INSERT INTO permissions (key, description) VALUES
    ('sources.manage', 'Ligar e desligar as fontes de dados das obras');
INSERT INTO role_permissions (role_id, permission_key)
SELECT id, 'sources.manage' FROM roles WHERE key = 'admin';
