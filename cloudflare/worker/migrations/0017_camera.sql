CREATE TABLE published_cameras (
  user_id TEXT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
  group_id TEXT NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  session_id TEXT NOT NULL REFERENCES realtime_sessions(id) ON DELETE CASCADE,
  track TEXT NOT NULL,
  mid TEXT NOT NULL,
  width INTEGER NOT NULL,
  height INTEGER NOT NULL,
  channel_id TEXT,
  created_at INTEGER NOT NULL
);
