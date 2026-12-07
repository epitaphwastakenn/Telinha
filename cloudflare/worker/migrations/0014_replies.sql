-- Replies, like Discord's and WhatsApp's: the message answered (kept as a plain id, so
-- deleting it leaves the reply saying the original is gone), and whether its author is
-- pinged by the reply.
ALTER TABLE messages ADD COLUMN reply_to TEXT;
ALTER TABLE messages ADD COLUMN reply_ping INTEGER NOT NULL DEFAULT 1;
