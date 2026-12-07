CREATE TABLE published_track_mids (
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK(kind IN ('video', 'audio')),
  mid TEXT NOT NULL,
  PRIMARY KEY(user_id, kind)
);

CREATE TABLE realtime_subscriptions (
  id TEXT PRIMARY KEY,
  group_id TEXT NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  session_id TEXT NOT NULL,
  mids TEXT NOT NULL
);
CREATE INDEX realtime_subscriptions_user ON realtime_subscriptions(group_id, user_id);
