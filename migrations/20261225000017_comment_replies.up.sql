-- Notices for who gets an answer to a comment, and what each person wants.
ALTER TABLE user_notices ADD COLUMN comment_id UUID REFERENCES comments (id) ON DELETE CASCADE;
CREATE INDEX idx_user_notices_comment ON user_notices (comment_id) WHERE comment_id IS NOT NULL;

-- Only what differs from the default: the bell is on, any other channel is off.
CREATE TABLE notification_preferences (
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    topic   TEXT NOT NULL,
    channel TEXT NOT NULL,
    enabled BOOLEAN NOT NULL,
    PRIMARY KEY (user_id, topic, channel)
);
