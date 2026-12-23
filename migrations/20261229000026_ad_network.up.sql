-- An ad network next to the own ads. Off until someone turns it on.
ALTER TABLE ad_settings
    ADD COLUMN network_enabled BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN network_client  TEXT CHECK (network_client ~ '^ca-pub-[0-9]{16}$'),
    ADD CHECK (NOT network_enabled OR network_client IS NOT NULL);

-- What goes in each place. Without a row, only own ads.
CREATE TABLE ad_places (
    position TEXT PRIMARY KEY,
    source   TEXT NOT NULL CHECK (source IN ('own', 'network', 'own_first')),
    -- the ad unit in the network
    slot     TEXT CHECK (slot ~ '^[0-9]{6,20}$'),
    CHECK (source = 'own' OR slot IS NOT NULL)
);
