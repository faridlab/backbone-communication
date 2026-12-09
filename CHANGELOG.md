# Changelog

Notable changes to `backbone-communication`. Versions follow semantic versioning; while the
major version is 0, a minor bump (0.x.0) can break the public API.

Releases before 0.13.0 are described in their `release <version>` commit messages.

## 0.15.0 - 2026-12-10

Regenerated with metaphor-schema 0.45.1. The generated public API changes, hence the minor release.

### Changed

- `Entity::new(.., now)` takes the current time, and the builders build with `build_at(now)`, so
  the domain no longer reads the clock.
- The row mapping (and the enums' Postgres types) moves out of `domain` into
  `infrastructure::persistence::entity_io`.
- The generated handlers answer 503 `unavailable` when the database is unreachable
  (`RepositoryError::Unavailable`) instead of a generic 500.
- A write guard refuses a row it cannot serialise with `row_unreadable` instead of letting the
  write through.
- backbone-core, backbone-orm and backbone-outbox are required at 3.21.0, the first release with
  `RepositoryError::Unavailable`.
- `MessageRepository` and `ThreadRepository` are declared in `persistence/mod.ext.rs`, since the
  generated index no longer declares hand-owned files. Their public paths are unchanged.

No migration or seed changes.

## 0.14.0 - 2026-12-09

No change to the compiled behaviour or the public API; released so this module moves with the other
modules of the same round.

- The crate forbids unsafe code.
- Unused example files left by the retired backbone-schema generator are removed. They were never
  part of the module tree.
- A Rust quality baseline is committed, so the gate fails on any new finding.

## 0.13.0 - 2026-12-06

A message now has a kind, a typed payload and an optional reference to the business object it
is about, so a chat can carry cards, menus, menu replies, multi-item lists and quick replies,
not only plain text.

### Added

- `messages.kind` (enum `message_kind`: `text`, `card`, `menu`, `menu_reply`, `multi_item`,
  `quick_replies`; default `text`), `messages.payload` (JSONB) and
  `messages.context_ref_type` + `messages.context_ref_id` (for example an order or a complaint),
  with an index on the context reference.
- `domain::entity::message_content`: typed payload shapes per kind (`MessagePayload` and its
  card, menu, menu reply, multi-item and quick-replies payloads), `ContextRef`,
  `validate_payload(kind, payload)` for rules MK1, MK2 and MK4, and
  `check_menu_reply(reply, menu, now)` for rule MK5. `PayloadError` and `ContextRefError` carry
  stable error codes (`payload_not_allowed`, `payload_required`, `payload_invalid`,
  `menu_not_found`, `context_ref_incomplete`, ...) through `code()`.
- `CommunicationWriteService::send_outbound_content(thread_id, address_to, OutboundContent, port, events)`:
  the validated send for any kind. It checks the payload, checks that a `menu_reply` answers a
  live menu of the same thread, and stores kind, payload and context reference.
  `OutboundContent::text`, `OutboundContent::rich` and `.about(ContextRef)` build its input.
- Rules MK1 to MK5 in `schema/hooks/message.hook.yaml`; MK1 to MK3 are also database checks.
  The database also refuses a payload that is not a JSON object or is larger than 32 KiB.

### Breaking changes

- `Message` has four new public fields (`kind`, `payload`, `context_ref_type`,
  `context_ref_id`), and `Message::new` takes `kind: MessageKind` after `body`. Code that builds
  a `Message` with a struct literal or calls `Message::new` must pass them.
- `CommError` has two new variants, `Payload(PayloadError)` and `ContextRef(ContextRefError)`.
  An exhaustive `match` on `CommError` needs arms for them.
- `CreateMessageDto`, `UpdateMessageDto`, `PatchMessageDto` and `MessageResponseDto` carry
  `kind`, `payload`, `context_ref_type` and `context_ref_id`. Code that builds them with struct
  literals must set the new fields. JSON clients are unaffected: on create, `kind` defaults to
  `text` and the other fields are optional.

### Migration notes

- Run the two new migrations: `20260909113003_add_message_kind_payload_context` (columns,
  index, payload-is-object check) and `20260909113004_add_declared_checks_020448ca` (MK1 to MK3
  checks). Existing rows read as `kind = 'text'` with no payload, and a writer that inserts only
  `body` keeps working. Both migrations have down scripts.
- `send_outbound(body)` is unchanged and still stores a text message.
- A composing service that writes `communication.messages` with its own SQL must write `kind`,
  `payload` and the context reference itself, call `validate_payload` before the insert, and for
  a `menu_reply` load the named menu message of the same thread and call `check_menu_reply`. The
  database holds only MK1 to MK3 and the coarse payload check, not the shape per kind.
