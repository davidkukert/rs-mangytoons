-- Purchases paid with a stablecoin, straight to the wallet of the shop.

-- What someone was asked to pay for an order, for a while: the price in the
-- coin moves. The code (`reference`) travels inside the payment.
CREATE TABLE crypto_quotes (
    id         UUID PRIMARY KEY,
    order_id   UUID NOT NULL REFERENCES orders (id) ON DELETE CASCADE,
    coin       TEXT NOT NULL CHECK (coin IN ('usdc', 'usdt')),
    reference  TEXT NOT NULL UNIQUE,
    -- millionths of the coin; no two quotes of a time ask for the same
    amount     BIGINT NOT NULL CHECK (amount > 0),
    -- millionths of real for one coin
    rate       BIGINT NOT NULL CHECK (rate > 0),
    -- the wallet of the shop then
    wallet     TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX idx_crypto_quotes_order ON crypto_quotes (order_id, created_at DESC);
CREATE INDEX idx_crypto_quotes_amount ON crypto_quotes (coin, amount, expires_at);

-- Everything that arrived at the wallet, once each. What doesn't pay an order
-- by itself waits for the team (`review`).
CREATE TABLE crypto_transfers (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    coin       TEXT NOT NULL CHECK (coin IN ('usdc', 'usdt')),
    signature  TEXT NOT NULL,
    amount     BIGINT NOT NULL CHECK (amount > 0),
    sender     TEXT NOT NULL DEFAULT '',
    sent_at    TIMESTAMPTZ NOT NULL,
    quote_id   UUID REFERENCES crypto_quotes (id) ON DELETE SET NULL,
    status     TEXT NOT NULL CHECK (status IN ('counted', 'review', 'done')),
    -- why it waits
    problem    TEXT CHECK (problem IN ('no_order', 'short', 'over', 'late', 'already_paid', 'other_coin', 'no_account')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (signature, coin),
    CHECK (status <> 'review' OR problem IS NOT NULL)
);
CREATE INDEX idx_crypto_transfers_quote ON crypto_transfers (quote_id);
CREATE INDEX idx_crypto_transfers_review ON crypto_transfers (sent_at) WHERE status = 'review';

-- How far the account of each coin was read.
CREATE TABLE crypto_scans (
    coin       TEXT PRIMARY KEY CHECK (coin IN ('usdc', 'usdt')),
    account    TEXT NOT NULL,
    cursor     TEXT,
    started_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
