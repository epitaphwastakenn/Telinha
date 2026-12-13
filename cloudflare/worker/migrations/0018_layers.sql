CREATE TABLE published_track_mids_next (
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK(kind IN ('video', 'audio', 'video_low')),
  mid TEXT NOT NULL,
  PRIMARY KEY(user_id, kind)
);
INSERT INTO published_track_mids_next SELECT user_id, kind, mid FROM published_track_mids;
DROP TABLE published_track_mids;
ALTER TABLE published_track_mids_next RENAME TO published_track_mids;
