CREATE TABLE site_settings (
    singleton            BOOLEAN PRIMARY KEY DEFAULT true CHECK (singleton),
    -- works for adults can be published; off until someone answers for it
    adult_works          BOOLEAN NOT NULL DEFAULT false,
    -- the panel only opens for who signs in with two steps
    two_factor_for_staff BOOLEAN NOT NULL DEFAULT false
);
INSERT INTO site_settings DEFAULT VALUES;

-- Published, but nobody sees it: a work for adults while they are off. The
-- trigger decides it, so no path can publish one by mistake.
ALTER TABLE works ADD COLUMN off_air BOOLEAN NOT NULL DEFAULT false;
CREATE FUNCTION set_work_off_air() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    NEW.off_air := NEW.content_rating = 'mature' AND NOT (SELECT adult_works FROM site_settings);
    RETURN NEW;
END $$;
CREATE TRIGGER works_off_air BEFORE INSERT OR UPDATE OF content_rating, off_air ON works
    FOR EACH ROW EXECUTE FUNCTION set_work_off_air();
UPDATE works SET off_air = true WHERE content_rating = 'mature';

INSERT INTO permissions (key, description) VALUES
    ('security.manage', 'Configurar a segurança do painel e as obras adultas');
INSERT INTO role_permissions (role_id, permission_key)
SELECT id, 'security.manage' FROM roles WHERE key = 'admin';

-- Sign-in in two steps. The secret is sealed with a key that isn't here
-- (TWO_FACTOR_KEY); only its owner turns it on, by typing a first code.
CREATE TABLE two_factor (
    user_id    UUID PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    secret     BYTEA NOT NULL,
    enabled_at TIMESTAMPTZ,
    -- the last code used: each one works once
    last_step  BIGINT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE recovery_codes (
    user_id   UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    code_hash BYTEA NOT NULL,
    used_at   TIMESTAMPTZ,
    PRIMARY KEY (user_id, code_hash)
);

-- Where each account has signed in from, to warn about a new place.
CREATE TABLE known_devices (
    user_id      UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    device_hash  BYTEA NOT NULL,
    last_seen_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, device_hash)
);
