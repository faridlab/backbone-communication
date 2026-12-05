-- Hand-authored (user-owned). Not regenerated.
--
-- Undo the message kind, payload and context reference. Dropping the columns loses the payload
-- and context of every non-text message; their body (the readable fallback) stays, so the
-- conversation still reads as text. Run the generated declared-checks down first (it drops the
-- checks that read these columns); the DROP COLUMN below would drop them anyway.

ALTER TABLE IF EXISTS communication.messages DROP CONSTRAINT IF EXISTS ck_messages_payload_is_object;
DROP INDEX IF EXISTS communication.idx_messages_context_ref_type_context_ref_id;
ALTER TABLE IF EXISTS communication.messages DROP COLUMN IF EXISTS context_ref_id;
ALTER TABLE IF EXISTS communication.messages DROP COLUMN IF EXISTS context_ref_type;
ALTER TABLE IF EXISTS communication.messages DROP COLUMN IF EXISTS payload;
ALTER TABLE IF EXISTS communication.messages DROP COLUMN IF EXISTS kind;
DROP TYPE IF EXISTS message_kind;
