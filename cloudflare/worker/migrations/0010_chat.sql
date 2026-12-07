-- Text chat for groups and private conversations (both are rows in groups).
CREATE TABLE messages (
  id TEXT PRIMARY KEY,
  group_id TEXT NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  author_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  content TEXT NOT NULL DEFAULT '',
  -- JSON {url, width, height, title} of a Klipy GIF, signed by the Worker when picked.
  gif TEXT,
  created_at INTEGER NOT NULL,
  edited_at INTEGER
);
CREATE INDEX messages_group_time ON messages(group_id, created_at, id);
CREATE INDEX messages_author_time ON messages(author_id, created_at);

CREATE TABLE message_reactions (
  message_id TEXT NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  emoji TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  PRIMARY KEY(message_id, user_id, emoji)
);
