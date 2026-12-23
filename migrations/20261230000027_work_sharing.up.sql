-- How the link of a work looks in search engines and messages. Empty: made
-- from the title and the synopsis.
ALTER TABLE works
    ADD COLUMN share_title       TEXT NOT NULL DEFAULT '' CHECK (char_length(share_title) <= 100),
    ADD COLUMN share_description TEXT NOT NULL DEFAULT '' CHECK (char_length(share_description) <= 200);
