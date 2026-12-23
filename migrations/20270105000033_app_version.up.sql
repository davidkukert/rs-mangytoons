-- Android apps older than this ask to be updated before anything else. NULL: any works.
ALTER TABLE site_settings ADD COLUMN app_min_version TEXT
    CHECK (app_min_version ~ '^[0-9]{1,3}\.[0-9]{1,3}\.[0-9]{1,3}$');
