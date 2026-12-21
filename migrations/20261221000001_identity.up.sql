-- Identity: users, roles, permissions, sessions, security events.
CREATE EXTENSION IF NOT EXISTS pg_trgm;

CREATE TABLE users (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    email           TEXT NOT NULL CHECK (char_length(email) BETWEEN 3 AND 254),
    username        TEXT NOT NULL CHECK (username ~ '^[a-zA-Z0-9_.-]{3,32}$'),
    display_name    TEXT NOT NULL CHECK (char_length(display_name) BETWEEN 1 AND 64),
    password_hash   TEXT NOT NULL,
    status          TEXT NOT NULL DEFAULT 'active'
                    CHECK (status IN ('active', 'suspended', 'banned')),
    preferences     JSONB NOT NULL DEFAULT '{}'::jsonb,
    last_login_at   TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at      TIMESTAMPTZ
);
CREATE UNIQUE INDEX idx_users_email ON users (lower(email)) WHERE deleted_at IS NULL;
CREATE UNIQUE INDEX idx_users_username ON users (lower(username)) WHERE deleted_at IS NULL;
CREATE INDEX idx_users_created_at ON users (created_at DESC, id DESC);

CREATE TABLE permissions (
    key         TEXT PRIMARY KEY CHECK (key ~ '^[a-z_]+\.[a-z_]+$'),
    description TEXT NOT NULL
);

CREATE TABLE roles (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    key         TEXT NOT NULL UNIQUE CHECK (key ~ '^[a-z_]{2,32}$'),
    name        TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    is_system   BOOLEAN NOT NULL DEFAULT false,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE role_permissions (
    role_id        UUID NOT NULL REFERENCES roles (id) ON DELETE CASCADE,
    permission_key TEXT NOT NULL REFERENCES permissions (key) ON DELETE CASCADE,
    PRIMARY KEY (role_id, permission_key)
);

CREATE TABLE user_roles (
    user_id    UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    role_id    UUID NOT NULL REFERENCES roles (id) ON DELETE CASCADE,
    granted_by UUID REFERENCES users (id) ON DELETE SET NULL,
    granted_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, role_id)
);
CREATE INDEX idx_user_roles_role ON user_roles (role_id);

CREATE TABLE sessions (
    id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id            UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    access_token_hash  BYTEA NOT NULL UNIQUE,
    refresh_token_hash BYTEA NOT NULL UNIQUE,
    access_expires_at  TIMESTAMPTZ NOT NULL,
    refresh_expires_at TIMESTAMPTZ NOT NULL,
    user_agent         TEXT,
    ip                 TEXT,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_used_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    revoked_at         TIMESTAMPTZ
);
CREATE INDEX idx_sessions_user ON sessions (user_id) WHERE revoked_at IS NULL;

CREATE TABLE password_reset_tokens (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id    UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    token_hash BYTEA NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    used_at    TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_password_reset_user ON password_reset_tokens (user_id);

CREATE TABLE security_events (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id    UUID REFERENCES users (id) ON DELETE SET NULL,
    kind       TEXT NOT NULL,
    ip         TEXT,
    user_agent TEXT,
    details    JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_security_events_user ON security_events (user_id, created_at DESC);
CREATE INDEX idx_security_events_created ON security_events (created_at DESC);

CREATE TABLE audit_logs (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    actor_id    UUID REFERENCES users (id) ON DELETE SET NULL,
    action      TEXT NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id   UUID,
    changes     JSONB NOT NULL DEFAULT '{}'::jsonb,
    request_id  TEXT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_audit_logs_created ON audit_logs (created_at DESC, id DESC);
CREATE INDEX idx_audit_logs_entity ON audit_logs (entity_type, entity_id, created_at DESC);
CREATE INDEX idx_audit_logs_actor ON audit_logs (actor_id, created_at DESC);

-- Permission catalogue and system roles (structural data, not dev seed).
INSERT INTO permissions (key, description) VALUES
    ('admin.access',      'Acessar o painel administrativo'),
    ('dashboard.read',    'Ver indicadores do painel'),
    ('works.manage',      'Criar, editar, arquivar, excluir e restaurar obras'),
    ('works.publish',     'Publicar e despublicar obras e capítulos'),
    ('taxonomy.manage',   'Gerenciar gêneros, categorias, tags, autores e artistas'),
    ('chapters.manage',   'Gerenciar volumes, capítulos e páginas'),
    ('media.upload',      'Enviar capas e páginas'),
    ('users.read',        'Listar e consultar usuários'),
    ('users.manage',      'Alterar status de contas e encerrar sessões'),
    ('roles.manage',      'Gerenciar cargos, permissões e atribuições'),
    ('audit.read',        'Consultar auditoria e histórico'),
    ('content.purge',     'Remover conteúdo fisicamente (irreversível)');

INSERT INTO roles (key, name, description, is_system) VALUES
    ('admin',     'Administrador', 'Acesso total à plataforma', true),
    ('editor',    'Editor',        'Gerencia catálogo, capítulos e mídia', true),
    ('moderator', 'Moderador',     'Gerencia contas de usuários', true),
    ('reader',    'Leitor',        'Conta padrão de leitura', true);

INSERT INTO role_permissions (role_id, permission_key)
SELECT r.id, p.key FROM roles r CROSS JOIN permissions p WHERE r.key = 'admin';

INSERT INTO role_permissions (role_id, permission_key)
SELECT r.id, p.key FROM roles r JOIN permissions p ON p.key IN (
    'admin.access', 'dashboard.read', 'works.manage', 'works.publish', 'taxonomy.manage',
    'chapters.manage', 'media.upload', 'audit.read'
) WHERE r.key = 'editor';

INSERT INTO role_permissions (role_id, permission_key)
SELECT r.id, p.key FROM roles r JOIN permissions p ON p.key IN (
    'admin.access', 'dashboard.read', 'users.read', 'users.manage', 'audit.read'
) WHERE r.key = 'moderator';
