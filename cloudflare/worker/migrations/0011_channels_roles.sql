-- Channels: a group has text channels (each with its own chat) and stream channels
-- (each with its own stage). Private conversations have none: their chat and stage
-- belong to the conversation itself.
CREATE TABLE channels (
  id TEXT PRIMARY KEY,
  group_id TEXT NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK(kind IN ('text', 'stream')),
  name TEXT NOT NULL,
  position INTEGER NOT NULL,
  -- 1: only the owner, admins and the roles in channel_roles may talk (send messages
  -- in a text channel, share the screen in a stream channel).
  restricted INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL
);
CREATE INDEX channels_group ON channels(group_id, kind, position);

-- Roles created by the group on top of the built-in Admin (memberships.role).
CREATE TABLE roles (
  id TEXT PRIMARY KEY,
  group_id TEXT NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  color INTEGER,
  position INTEGER NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE INDEX roles_group ON roles(group_id, position);

CREATE TABLE member_roles (
  group_id TEXT NOT NULL,
  user_id TEXT NOT NULL,
  role_id TEXT NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
  PRIMARY KEY(group_id, user_id, role_id),
  FOREIGN KEY(group_id, user_id) REFERENCES memberships(group_id, user_id) ON DELETE CASCADE
);
CREATE INDEX member_roles_role ON member_roles(role_id);

CREATE TABLE channel_roles (
  channel_id TEXT NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
  role_id TEXT NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
  PRIMARY KEY(channel_id, role_id)
);
CREATE INDEX channel_roles_role ON channel_roles(role_id);

ALTER TABLE messages ADD COLUMN channel_id TEXT REFERENCES channels(id) ON DELETE CASCADE;
CREATE INDEX messages_channel_time ON messages(channel_id, created_at, id);
ALTER TABLE published_streams ADD COLUMN channel_id TEXT;

-- Every existing group keeps its #chat (with its history) and its stage.
INSERT INTO channels (id, group_id, kind, name, position, restricted, created_at)
  SELECT lower(hex(randomblob(16))), id, 'text', 'chat', 0, 0, created_at FROM groups WHERE kind = 'group';
INSERT INTO channels (id, group_id, kind, name, position, restricted, created_at)
  SELECT lower(hex(randomblob(16))), id, 'stream', 'palco', 0, 0, created_at FROM groups WHERE kind = 'group';
UPDATE messages SET channel_id = (SELECT c.id FROM channels c WHERE c.group_id = messages.group_id AND c.kind = 'text')
  WHERE group_id IN (SELECT id FROM groups WHERE kind = 'group');
UPDATE published_streams SET channel_id = (SELECT c.id FROM channels c WHERE c.group_id = published_streams.group_id AND c.kind = 'stream')
  WHERE group_id IN (SELECT id FROM groups WHERE kind = 'group');
