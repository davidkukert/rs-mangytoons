-- How many times each chapter was opened and finished. Only sums: nothing
-- says who. A person counts once a day for each chapter.
CREATE TABLE reading_days (
    chapter_id UUID NOT NULL REFERENCES chapters (id) ON DELETE CASCADE,
    -- in Brasília
    day        DATE NOT NULL,
    -- without an account
    visitors   BOOLEAN NOT NULL,
    work_id    UUID NOT NULL REFERENCES works (id) ON DELETE CASCADE,
    reads      BIGINT NOT NULL DEFAULT 0,
    finishes   BIGINT NOT NULL DEFAULT 0,
    PRIMARY KEY (chapter_id, day, visitors)
);
CREATE INDEX idx_reading_days_day ON reading_days (day);
CREATE INDEX idx_reading_days_work ON reading_days (work_id, day);

-- What the histories already tell: the first time of each person, on that day.
INSERT INTO reading_days (chapter_id, day, visitors, work_id, reads, finishes)
SELECT h.chapter_id, (h.first_read_at AT TIME ZONE 'America/Sao_Paulo')::date, false, c.work_id,
       count(*), count(*) FILTER (WHERE h.completed)
FROM reading_history h JOIN chapters c ON c.id = h.chapter_id
GROUP BY 1, 2, 4;

INSERT INTO permissions (key, description) VALUES
    ('stats.view', 'Ver as estatísticas de leitura');
INSERT INTO role_permissions (role_id, permission_key)
SELECT id, 'stats.view' FROM roles WHERE key = 'admin';
