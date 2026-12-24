-- The older version has no chapters without a date: a far one keeps them paid.
UPDATE chapters SET free_at = now() + interval '10 years' WHERE held;
ALTER TABLE chapters DROP COLUMN held;
UPDATE early_access SET days = 90 WHERE days IS NULL;
ALTER TABLE early_access DROP COLUMN coins, ALTER COLUMN days SET NOT NULL;
DROP TABLE chapter_unlocks;
DROP TABLE coin_entries;
-- purchases of coins can't be kept without them
DELETE FROM orders WHERE plan_id IS NULL;
ALTER TABLE orders DROP CONSTRAINT orders_one_item, DROP COLUMN coins, DROP COLUMN package_id,
    ALTER COLUMN plan_id SET NOT NULL;
DROP TABLE coin_packages;
