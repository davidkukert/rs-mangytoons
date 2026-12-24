-- Takedowns of what each group translated. One that is undone doesn't count.
CREATE TABLE group_strikes (
    group_id   UUID NOT NULL REFERENCES scan_groups (id) ON DELETE CASCADE,
    claim_id   UUID NOT NULL REFERENCES copyright_claims (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (group_id, claim_id)
);
CREATE INDEX idx_group_strikes_claim ON group_strikes (claim_id);
-- Until when the team of the site saw the repeated ones.
ALTER TABLE scan_groups ADD COLUMN strikes_seen_at TIMESTAMPTZ;
