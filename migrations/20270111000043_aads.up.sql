-- Another network, A-ADS: only banners, in a frame of their address.
-- Off, in the site and in the app, until someone turns it on.
ALTER TABLE ad_settings
    ADD COLUMN aads_site BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN aads_app  BOOLEAN NOT NULL DEFAULT false,
    -- number of the ad unit, the same for the whole site
    ADD COLUMN aads_unit TEXT CHECK (aads_unit ~ '^[0-9]{1,12}$'),
    ADD CONSTRAINT ad_settings_aads_on_check
        CHECK (aads_unit IS NOT NULL OR NOT (aads_site OR aads_app));

-- What goes in each place. Without a row, only own ads.
CREATE TABLE aads_places (
    position   TEXT PRIMARY KEY,
    source     TEXT NOT NULL CHECK (source IN ('own', 'network', 'own_first')),
    -- 300x250 in phones; otherwise, 320x50
    phone_tall BOOLEAN NOT NULL DEFAULT false
);
