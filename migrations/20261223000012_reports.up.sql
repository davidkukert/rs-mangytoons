-- Problems in chapters reported by readers.
CREATE TABLE reports (
    id             UUID PRIMARY KEY,
    user_id        UUID REFERENCES users (id) ON DELETE SET NULL,
    work_id        UUID NOT NULL REFERENCES works (id) ON DELETE CASCADE,
    chapter_id     UUID NOT NULL REFERENCES chapters (id) ON DELETE CASCADE,
    kind           TEXT NOT NULL CHECK (kind IN ('missing_page', 'wrong_order', 'unreadable', 'other')),
    page_number    INT CHECK (page_number > 0),
    details        TEXT NOT NULL DEFAULT '' CHECK (char_length(details) <= 500),
    status         TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'resolved', 'rejected')),
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    closed_at      TIMESTAMPTZ,
    closed_by      UUID REFERENCES users (id) ON DELETE SET NULL,
    -- the reader saw the notice that it was resolved
    notice_read_at TIMESTAMPTZ,
    CHECK ((status = 'open') = (closed_at IS NULL))
);
-- repeating the same open report only updates it
CREATE UNIQUE INDEX idx_reports_open_once
    ON reports (user_id, chapter_id, kind, COALESCE(page_number, 0)) WHERE status = 'open';
CREATE INDEX idx_reports_queue ON reports (status, chapter_id, created_at DESC);
CREATE INDEX idx_reports_chapter ON reports (chapter_id);
CREATE INDEX idx_reports_work ON reports (work_id);
CREATE INDEX idx_reports_notice ON reports (user_id, closed_at DESC) WHERE status = 'resolved';

INSERT INTO permissions (key, description) VALUES
    ('reports.manage', 'Ver e resolver problemas relatados por leitores');
INSERT INTO role_permissions (role_id, permission_key)
SELECT id, 'reports.manage' FROM roles WHERE key IN ('admin', 'editor', 'moderator');
