-- Refresh tokens a session already rotated away from. Presenting one again
-- (outside a short grace window for concurrent tabs) means the token leaked:
-- the whole session is revoked. Rows go away with their session and are
-- pruned once the retired token would have expired anyway.
CREATE TABLE session_refresh_history (
    token_hash BYTEA PRIMARY KEY,
    session_id UUID NOT NULL REFERENCES sessions (id) ON DELETE CASCADE,
    expires_at TIMESTAMPTZ NOT NULL,
    retired_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_session_refresh_history_session ON session_refresh_history (session_id);
