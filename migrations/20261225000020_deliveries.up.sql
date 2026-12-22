-- Notices by push and in a daily e-mail, besides the bell.

-- a notice only wanted by push or e-mail stays out of the bell
ALTER TABLE notifications ADD COLUMN in_bell BOOLEAN NOT NULL DEFAULT true;
ALTER TABLE user_notices ADD COLUMN in_bell BOOLEAN NOT NULL DEFAULT true;

-- A browser that takes push messages, while its session lasts.
CREATE TABLE push_subscriptions (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    session_id UUID NOT NULL UNIQUE REFERENCES sessions (id) ON DELETE CASCADE,
    endpoint   TEXT NOT NULL UNIQUE CHECK (char_length(endpoint) <= 1000),
    p256dh     BYTEA NOT NULL CHECK (octet_length(p256dh) = 65),
    auth       BYTEA NOT NULL CHECK (octet_length(auth) = 16),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Nothing is sent to an address before its owner confirms it.
CREATE TABLE email_settings (
    user_id            UUID PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    confirmed_email    TEXT,
    -- the link sent and the address it confirms
    pending_email      TEXT,
    pending_hash       BYTEA UNIQUE,
    pending_expires_at TIMESTAMPTZ,
    -- notices up to here are in some digest already
    last_digest_at     TIMESTAMPTZ
);

-- What has to be sent, and what happened.
CREATE TABLE deliveries (
    id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id           UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    channel           TEXT NOT NULL CHECK (channel IN ('push', 'email')),
    -- push: the notice; e-mail: the period of the digest
    notice_id         UUID,
    since             TIMESTAMPTZ,
    until             TIMESTAMPTZ,
    status            TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'sent', 'failed')),
    attempts          INT NOT NULL DEFAULT 0,
    next_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    error             TEXT,
    -- goes in the e-mail; all it can do is stop the e-mails
    unsubscribe_token TEXT UNIQUE,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    done_at           TIMESTAMPTZ,
    CHECK ((channel = 'push') = (notice_id IS NOT NULL)),
    CHECK ((channel = 'email') = (since IS NOT NULL AND until IS NOT NULL))
);
CREATE INDEX idx_deliveries_due ON deliveries (next_at) WHERE status = 'pending';
CREATE INDEX idx_deliveries_problems ON deliveries (created_at DESC, id DESC) WHERE error IS NOT NULL;
CREATE INDEX idx_deliveries_created ON deliveries (created_at);
CREATE INDEX idx_deliveries_user ON deliveries (user_id);

INSERT INTO permissions (key, description) VALUES
    ('deliveries.manage', 'Acompanhar envios de e-mail e push');
INSERT INTO role_permissions (role_id, permission_key)
SELECT id, 'deliveries.manage' FROM roles WHERE key = 'admin';
