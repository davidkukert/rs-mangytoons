-- Donations are asked for in the site. Who gives and how much is not kept.
ALTER TABLE billing_settings ADD COLUMN donations_enabled BOOLEAN NOT NULL DEFAULT false;
