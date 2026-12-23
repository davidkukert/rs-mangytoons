-- How many times each ad was seen and clicked. Only sums: nothing says who.
CREATE TABLE ad_days (
    ad_id    UUID NOT NULL REFERENCES ads (id) ON DELETE CASCADE,
    -- in Brasília
    day      DATE NOT NULL,
    position TEXT NOT NULL,
    views    BIGINT NOT NULL DEFAULT 0,
    clicks   BIGINT NOT NULL DEFAULT 0,
    PRIMARY KEY (ad_id, day, position)
);
