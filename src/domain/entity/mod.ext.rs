// This directory's extension (hand-written; ADR-0031). The generated mod.rs pulls it in with
// include!, so its lines resolve against this directory.

// The message kinds' payload shapes, their validation and the context reference (declared
// `user_owned` in metaphor.codegen.yaml).
pub mod message_content;
pub use message_content::{
    check_menu_reply, validate_payload, ContextRef, ContextRefError, MessagePayload, PayloadError,
};
