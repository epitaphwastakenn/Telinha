-- Pictures sent in chat: JSON {id, width, height, bytes, animated}. The picture and a
-- small preview of it live in R2 under images/<group>/<id>, compressed by the app.
ALTER TABLE messages ADD COLUMN image TEXT;
CREATE INDEX messages_group_images ON messages(group_id, created_at) WHERE image IS NOT NULL;
