-- New-chapter notices, written in the transaction that publishes a chapter.
CREATE TABLE notifications (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id    UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    work_id    UUID NOT NULL REFERENCES works (id) ON DELETE CASCADE,
    chapter_id UUID NOT NULL REFERENCES chapters (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    read_at    TIMESTAMPTZ
);
-- one notice per reader and chapter; chapter first also serves the cascade
CREATE UNIQUE INDEX idx_notifications_chapter_user ON notifications (chapter_id, user_id);
CREATE INDEX idx_notifications_user_created ON notifications (user_id, created_at DESC, id DESC);
CREATE INDEX idx_notifications_unread ON notifications (user_id) WHERE read_at IS NULL;
CREATE INDEX idx_notifications_created ON notifications (created_at);
CREATE INDEX idx_notifications_work ON notifications (work_id);

-- Works a reader follows without wanting notices.
CREATE TABLE notification_mutes (
    user_id    UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    work_id    UUID NOT NULL REFERENCES works (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, work_id)
);
CREATE INDEX idx_notification_mutes_work ON notification_mutes (work_id);
