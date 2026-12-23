-- Ads sold by the site itself. The network ones have their own settings.
CREATE TABLE ads (
    id              UUID PRIMARY KEY,
    advertiser      TEXT NOT NULL CHECK (char_length(advertiser) BETWEEN 1 AND 80),
    category        TEXT NOT NULL CHECK (category ~ '^[a-z_]{1,30}$'),
    alt_text        TEXT NOT NULL CHECK (char_length(alt_text) BETWEEN 1 AND 200),
    link_url        TEXT NOT NULL CHECK (char_length(link_url) <= 500),
    image_id        UUID NOT NULL REFERENCES media (id),
    -- without it, phones get the other one
    mobile_image_id UUID REFERENCES media (id),
    positions       TEXT[] NOT NULL CHECK (cardinality(positions) BETWEEN 1 AND 10),
    -- on pages of a work, only in works of these genres; empty: any. Not a
    -- foreign key: a deleted genre must not turn it into an ad for every work
    genre_ids       UUID[] NOT NULL DEFAULT '{}',
    weight          INT NOT NULL CHECK (weight BETWEEN 1 AND 10),
    is_paused       BOOLEAN NOT NULL DEFAULT false,
    starts_at       TIMESTAMPTZ NOT NULL,
    ends_at         TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (ends_at > starts_at)
);

-- One row: turns every ad on or off at once. Off until someone turns it on:
-- the terms promise a notice to the readers before that.
CREATE TABLE ad_settings (
    id         BOOLEAN PRIMARY KEY DEFAULT true CHECK (id),
    is_enabled BOOLEAN NOT NULL DEFAULT false
);
INSERT INTO ad_settings DEFAULT VALUES;

INSERT INTO permissions (key, description) VALUES
    ('ads.manage', 'Gerenciar os anúncios do site');
INSERT INTO role_permissions (role_id, permission_key)
SELECT id, 'ads.manage' FROM roles WHERE key = 'admin';
