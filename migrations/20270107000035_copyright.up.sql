-- Requests from copyright holders, and what they took down.
CREATE TABLE copyright_claims (
    id              UUID PRIMARY KEY,
    -- the one people quote
    number          BIGINT GENERATED ALWAYS AS IDENTITY UNIQUE,
    claimant        TEXT NOT NULL,
    email           TEXT NOT NULL,
    role            TEXT NOT NULL CHECK (role IN ('holder', 'representative')),
    -- whom a representative speaks for
    holder          TEXT NOT NULL DEFAULT '',
    work_id         UUID REFERENCES works (id) ON DELETE SET NULL,
    work_title      TEXT NOT NULL,
    -- empty: the whole work
    chapter_ids     UUID[] NOT NULL DEFAULT '{}',
    chapters        TEXT NOT NULL DEFAULT '',
    proof           TEXT NOT NULL,
    status          TEXT NOT NULL DEFAULT 'unconfirmed'
                    CHECK (status IN ('unconfirmed', 'open', 'rejected', 'upheld', 'restored')),
    token_hash      BYTEA UNIQUE,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    due_at          TIMESTAMPTZ,
    decided_at      TIMESTAMPTZ,
    decided_by      UUID REFERENCES users (id) ON DELETE SET NULL,
    answer          TEXT NOT NULL DEFAULT '',
    -- when the last answer was e-mailed; empty if it could not be
    answered_at     TIMESTAMPTZ,
    -- what was public when it was taken down: it comes back like that
    work_was_public BOOLEAN NOT NULL DEFAULT false,
    were_public     UUID[] NOT NULL DEFAULT '{}',
    -- from who published it; settled when the team answers
    contest         TEXT NOT NULL DEFAULT '',
    contested_at    TIMESTAMPTZ,
    contested_by    UUID REFERENCES users (id) ON DELETE SET NULL,
    settled_at      TIMESTAMPTZ,
    CHECK (status = 'unconfirmed' OR due_at IS NOT NULL),
    CHECK ((status IN ('unconfirmed', 'open')) = (decided_at IS NULL))
);
CREATE INDEX idx_copyright_claims_status ON copyright_claims (status, created_at DESC, id DESC);
CREATE INDEX idx_copyright_claims_work ON copyright_claims (work_id);

-- No path of the code publishes these again without a decision.
ALTER TABLE works ADD COLUMN taken_down BOOLEAN NOT NULL DEFAULT false,
    ADD CONSTRAINT works_taken_down CHECK (NOT (taken_down AND publication_status = 'published'));
ALTER TABLE chapters ADD COLUMN taken_down BOOLEAN NOT NULL DEFAULT false,
    ADD CONSTRAINT chapters_taken_down
        CHECK (NOT (taken_down AND (publication_status = 'published' OR scheduled_at IS NOT NULL)));

INSERT INTO permissions (key, description) VALUES
    ('copyright.manage', 'Ver e decidir pedidos de direitos autorais');
INSERT INTO role_permissions (role_id, permission_key)
SELECT id, 'copyright.manage' FROM roles WHERE key = 'admin';
