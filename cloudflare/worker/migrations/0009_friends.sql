-- Direct conversations reuse the group machinery (rooms, presence, media) as a
-- hidden two-person group; 'group' rows are the servers shown in the rail.
ALTER TABLE groups ADD COLUMN kind TEXT NOT NULL DEFAULT 'group';

-- One row per pair: user_id asked, friend_id answers.
CREATE TABLE friendships (
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  friend_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  status TEXT NOT NULL CHECK(status IN ('pending', 'accepted')),
  dm_id TEXT REFERENCES groups(id) ON DELETE SET NULL,
  created_at INTEGER NOT NULL,
  accepted_at INTEGER,
  PRIMARY KEY(user_id, friend_id)
);
CREATE INDEX friendships_friend ON friendships(friend_id);
