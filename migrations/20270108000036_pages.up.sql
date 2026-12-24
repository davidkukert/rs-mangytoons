-- Texts of the public pages, written in the panel. Every version stays: a
-- purchase points to the terms that were accepted.
CREATE TABLE page_versions (
    id         UUID PRIMARY KEY,
    page       TEXT NOT NULL CHECK (page IN ('about', 'terms', 'privacy', 'copyright')),
    -- empty: back to the text that comes with the site
    body       TEXT CHECK (char_length(body) BETWEEN 1 AND 60000),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_by UUID REFERENCES users(id) ON DELETE SET NULL
);
CREATE INDEX page_versions_latest ON page_versions (page, created_at DESC);

INSERT INTO permissions (key, description) VALUES
    ('pages.manage', 'Editar as páginas Sobre, Termos, Privacidade e Direitos autorais');
INSERT INTO role_permissions (role_id, permission_key)
SELECT id, 'pages.manage' FROM roles WHERE key = 'admin';
