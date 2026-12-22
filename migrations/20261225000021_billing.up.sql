-- Paid access by period, and chapters that subscribers read first.

CREATE TABLE billing_settings (
    singleton       BOOLEAN PRIMARY KEY DEFAULT true CHECK (singleton),
    sales_enabled   BOOLEAN NOT NULL DEFAULT false,
    -- who sells, shown to whoever buys
    seller_name     TEXT NOT NULL DEFAULT '' CHECK (char_length(seller_name) <= 200),
    seller_document TEXT NOT NULL DEFAULT '' CHECK (char_length(seller_document) <= 20),
    seller_address  TEXT NOT NULL DEFAULT '' CHECK (char_length(seller_address) <= 300),
    seller_email    TEXT NOT NULL DEFAULT '' CHECK (char_length(seller_email) <= 254)
);
INSERT INTO billing_settings DEFAULT VALUES;

CREATE TABLE plans (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name        TEXT NOT NULL CHECK (char_length(name) BETWEEN 1 AND 60),
    days        INT NOT NULL CHECK (days BETWEEN 1 AND 400),
    price_cents INT NOT NULL CHECK (price_cents BETWEEN 100 AND 1000000),
    is_active   BOOLEAN NOT NULL DEFAULT true,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- A purchase keeps what was sold: the plan may change later. It outlives the
-- account, without saying whose it was.
CREATE TABLE orders (
    id            UUID PRIMARY KEY,
    user_id       UUID REFERENCES users (id) ON DELETE SET NULL,
    plan_id       UUID NOT NULL REFERENCES plans (id),
    plan_name     TEXT NOT NULL,
    days          INT NOT NULL,
    price_cents   INT NOT NULL,
    status        TEXT NOT NULL DEFAULT 'open'
                  CHECK (status IN ('open', 'paid', 'expired', 'refunding', 'refunded')),
    -- made by the automatic renewal
    is_renewal    BOOLEAN NOT NULL DEFAULT false,
    checkout_url  TEXT,
    payment_ref   TEXT UNIQUE,
    terms_version TEXT NOT NULL,
    expires_at    TIMESTAMPTZ NOT NULL,
    checks        INT NOT NULL DEFAULT 0,
    next_check_at TIMESTAMPTZ NOT NULL DEFAULT now() + interval '1 minute',
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    paid_at       TIMESTAMPTZ,
    refund_reason TEXT,
    refunded_at   TIMESTAMPTZ
);
CREATE INDEX idx_orders_user ON orders (user_id, created_at DESC);
CREATE INDEX idx_orders_created ON orders (created_at DESC, id DESC);
CREATE INDEX idx_orders_checks ON orders (next_check_at) WHERE status IN ('open', 'refunding');

-- When someone can read what is only for subscribers. Periods follow each other.
CREATE TABLE access_periods (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id    UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    order_id   UUID UNIQUE REFERENCES orders (id),
    -- courtesy
    granted_by UUID REFERENCES users (id) ON DELETE SET NULL,
    note       TEXT NOT NULL DEFAULT '' CHECK (char_length(note) <= 200),
    starts_at  TIMESTAMPTZ NOT NULL,
    ends_at    TIMESTAMPTZ NOT NULL,
    -- the person was told that it is ending
    warned_at  TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (ends_at >= starts_at)
);
CREATE INDEX idx_access_periods_user ON access_periods (user_id, ends_at DESC);
CREATE INDEX idx_access_periods_ending ON access_periods (ends_at) WHERE warned_at IS NULL;

-- The next charge is made before the access ends.
CREATE TABLE renewals (
    user_id    UUID PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    plan_id    UUID NOT NULL REFERENCES plans (id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Works whose new chapters are first for subscribers. Someone vouches that
-- the owner of the work allows paid use.
CREATE TABLE early_access (
    work_id       UUID PRIMARY KEY REFERENCES works (id) ON DELETE CASCADE,
    days          INT NOT NULL CHECK (days BETWEEN 1 AND 90),
    authorized_by UUID REFERENCES users (id) ON DELETE SET NULL,
    authorized_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
-- everyone can read from then on; NULL: since it was published
ALTER TABLE chapters ADD COLUMN free_at TIMESTAMPTZ;

INSERT INTO permissions (key, description) VALUES
    ('billing.manage', 'Gerenciar assinaturas, preços e pagamentos');
INSERT INTO role_permissions (role_id, permission_key)
SELECT id, 'billing.manage' FROM roles WHERE key = 'admin';
