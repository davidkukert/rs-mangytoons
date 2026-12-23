-- Search that ignores accents, case and punctuation, and forgives small typos.
CREATE EXTENSION IF NOT EXISTS fuzzystrmatch;

-- Lower case, without accents, words separated by single spaces. Leaves no
-- LIKE wildcards. Only what never changes, so that it can be indexed.
CREATE FUNCTION search_fold(t text) RETURNS text
LANGUAGE sql IMMUTABLE STRICT PARALLEL SAFE AS $$
    SELECT trim(regexp_replace(
        lower(regexp_replace(normalize(t, NFD), '[\u0300-\u036F]', '', 'g')),
        '[\s!-/:-@\[-`{-~\u00A0\u00B7\u2010-\u2027]+', ' ', 'g'))
$$;

-- Whether a typed word is another one, or its start, with a slip or two.
CREATE FUNCTION search_close(typed text, word text) RETURNS boolean
LANGUAGE sql IMMUTABLE STRICT PARALLEL SAFE AS $$
    SELECT CASE
        WHEN position(typed IN word) > 0 THEN true
        -- too short to tell a slip from another word; too long for levenshtein
        WHEN length(typed) < 4 OR length(typed) > 40 THEN false
        ELSE levenshtein(typed, left(word, length(typed))) <= s.slips
            OR (abs(length(word) - length(typed)) <= s.slips AND levenshtein(typed, left(word, 60)) <= s.slips)
    END
    FROM (SELECT CASE WHEN length(typed) < 6 THEN 1 ELSE 2 END AS slips) s
$$;

-- generated: the previous version of the API, after a rollback, keeps it right
ALTER TABLE works ADD COLUMN search_folded TEXT GENERATED ALWAYS AS (search_fold(search_text)) STORED;
CREATE INDEX idx_works_search_folded ON works USING gin (search_folded gin_trgm_ops);
CREATE INDEX idx_creators_name_folded ON creators USING gin (search_fold(name) gin_trgm_ops);
