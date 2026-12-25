-- Another network, Adsterra: only banners, in a frame of an address of its own.
-- Off, in the site and in the app, until someone turns it on.
ALTER TABLE ad_settings
    ADD COLUMN adsterra_site BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN adsterra_app  BOOLEAN NOT NULL DEFAULT false;

-- What goes in each place. Without a row, only own ads.
CREATE TABLE adsterra_places (
    position   TEXT PRIMARY KEY,
    source     TEXT NOT NULL CHECK (source IN ('own', 'network', 'own_first')),
    -- keys of the banners; phones get the first one, and so do wide screens
    -- when the other is missing
    phone_key  TEXT CHECK (phone_key ~ '^[0-9a-f]{32}$'),
    -- 300x250; otherwise, 320x50
    phone_tall BOOLEAN NOT NULL DEFAULT false,
    -- 728x90
    wide_key   TEXT CHECK (wide_key ~ '^[0-9a-f]{32}$'),
    CHECK (source = 'own' OR phone_key IS NOT NULL)
);
