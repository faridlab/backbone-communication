-- Hand-authored (user-owned). Not regenerated.
--
-- Give a message a kind, a structured payload and a context reference. The generator emits the
-- create-table migration of a new entity, not the added columns of an existing one, so this file
-- adds them; the declared rule checks that read them (MK1 to MK3, the context_ref_type length)
-- come from the generated declared-checks migration that sorts after this one.
--
-- Backward compatible by construction: `kind` defaults to 'text' and the other columns are
-- nullable, so every stored row reads as the text message it was, and a writer that names only
-- `body` keeps working unchanged. Adding a NOT NULL column with a constant default rewrites no
-- rows (PostgreSQL 11+). The CHECK below is added NOT VALID and then validated, so the long scan
-- holds only a SHARE UPDATE EXCLUSIVE lock.
--
-- Re-runnable: every step is guarded (IF NOT EXISTS, or a catalog probe), as the migration
-- tracker keeps no checksums.

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'message_kind') THEN
        CREATE TYPE message_kind AS ENUM ('text', 'card', 'menu', 'menu_reply', 'multi_item', 'quick_replies');
    END IF;
END
$$;

ALTER TABLE communication.messages ADD COLUMN IF NOT EXISTS kind message_kind NOT NULL DEFAULT 'text';
ALTER TABLE communication.messages ADD COLUMN IF NOT EXISTS payload JSONB;
ALTER TABLE communication.messages ADD COLUMN IF NOT EXISTS context_ref_type TEXT;
ALTER TABLE communication.messages ADD COLUMN IF NOT EXISTS context_ref_id UUID;

CREATE INDEX IF NOT EXISTS idx_messages_context_ref_type_context_ref_id
    ON communication.messages (context_ref_type, context_ref_id);

-- The coarse form of MK4 that a database can hold for every writer, raw SQL included: a payload
-- is a JSON object of at most 32 KiB. Its shape per kind is checked in Rust
-- (domain::entity::message_content::validate_payload), which a raw-SQL writer must call itself.
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_constraint
                   WHERE conrelid = 'communication.messages'::regclass
                     AND conname = 'ck_messages_payload_is_object') THEN
        ALTER TABLE communication.messages ADD CONSTRAINT ck_messages_payload_is_object
            CHECK (payload IS NULL OR (jsonb_typeof(payload) = 'object' AND octet_length(payload::text) <= 32768))
            NOT VALID;
    END IF;
END
$$;
ALTER TABLE communication.messages VALIDATE CONSTRAINT ck_messages_payload_is_object;
