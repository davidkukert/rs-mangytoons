DROP INDEX idx_creators_name_folded;
ALTER TABLE works DROP COLUMN search_folded;
DROP FUNCTION search_close(text, text);
DROP FUNCTION search_fold(text);
DROP EXTENSION fuzzystrmatch;
