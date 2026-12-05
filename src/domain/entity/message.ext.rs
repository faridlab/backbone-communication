// Message's extension (hand-written; ADR-0031): typed readers of the columns the schema stores
// as plain JSON and text.

use super::Message;
use crate::domain::entity::message_content::{
    validate_payload, ContextRef, ContextRefError, MessagePayload, PayloadError,
};

impl Message {
    /// The payload, checked against the shape of the message's kind (`None` for a text
    /// message). A stored row written past the validated send can fail here.
    pub fn typed_payload(&self) -> Result<Option<MessagePayload>, PayloadError> {
        validate_payload(self.kind, self.payload.as_ref())
    }

    /// The business object the message is about, when it names one.
    pub fn context_ref(&self) -> Result<Option<ContextRef>, ContextRefError> {
        ContextRef::from_columns(self.context_ref_type.as_deref(), self.context_ref_id)
    }
}
