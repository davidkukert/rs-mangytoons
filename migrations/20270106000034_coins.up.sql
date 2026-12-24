-- Coins, bought or given, that open chapters one by one.

CREATE TABLE coin_packages (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name        TEXT NOT NULL CHECK (char_length(name) BETWEEN 1 AND 60),
    coins       INT NOT NULL CHECK (coins BETWEEN 1 AND 100000),
    price_cents INT NOT NULL CHECK (price_cents BETWEEN 100 AND 1000000),
    is_active   BOOLEAN NOT NULL DEFAULT true,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- A purchase is of a plan (days of access) or of a package (coins).
ALTER TABLE orders
    ALTER COLUMN plan_id DROP NOT NULL,
    ADD COLUMN package_id UUID REFERENCES coin_packages (id),
    ADD COLUMN coins INT NOT NULL DEFAULT 0,
    ADD CONSTRAINT orders_one_item CHECK (
        (plan_id IS NOT NULL AND package_id IS NULL AND coins = 0)
        OR (plan_id IS NULL AND package_id IS NOT NULL AND coins > 0 AND days = 0));

-- Everything that happened to the coins of someone; the balance is the sum.
-- Rows are only added, never changed.
CREATE TABLE coin_entries (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id    UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    kind       TEXT NOT NULL CHECK (kind IN ('purchase', 'refund', 'unlock', 'unlock_returned', 'courtesy', 'correction')),
    -- what changed in the coins that were paid for, and in the ones given
    bought     INT NOT NULL DEFAULT 0,
    given      INT NOT NULL DEFAULT 0,
    order_id   UUID REFERENCES orders (id),
    chapter_id UUID REFERENCES chapters (id) ON DELETE SET NULL,
    made_by    UUID REFERENCES users (id) ON DELETE SET NULL,
    note       TEXT NOT NULL DEFAULT '' CHECK (char_length(note) <= 200),
    created_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    CHECK (bought <> 0 OR given <> 0),
    CHECK ((order_id IS NOT NULL) = (kind IN ('purchase', 'refund')))
);
CREATE INDEX idx_coin_entries_user ON coin_entries (user_id, created_at DESC, id DESC);
CREATE INDEX idx_coin_entries_created ON coin_entries (created_at) WHERE kind = 'unlock';
-- a purchase enters once and leaves once
CREATE UNIQUE INDEX idx_coin_entries_order ON coin_entries (order_id, kind) WHERE order_id IS NOT NULL;

-- Chapters someone opened for good, with what was paid (to give it back).
CREATE TABLE chapter_unlocks (
    user_id    UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    chapter_id UUID NOT NULL REFERENCES chapters (id) ON DELETE CASCADE,
    bought     INT NOT NULL DEFAULT 0 CHECK (bought >= 0),
    given      INT NOT NULL DEFAULT 0 CHECK (given >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, chapter_id)
);
CREATE INDEX idx_chapter_unlocks_chapter ON chapter_unlocks (chapter_id);

-- NULL days: until someone frees the chapter. NULL coins: only subscribers.
ALTER TABLE early_access
    ALTER COLUMN days DROP NOT NULL,
    ADD COLUMN coins INT CHECK (coins BETWEEN 1 AND 10000);
-- paid with no date to be free
ALTER TABLE chapters ADD COLUMN held BOOLEAN NOT NULL DEFAULT false;
