//! What a message carries beside its body: one payload shape per [`MessageKind`], the limits
//! each shape keeps, and the business object a message is about ([`ContextRef`]).
//!
//! Hand-written (declared `user_owned`). Pure domain code, no I/O: the module's validated send
//! and a composing service that writes messages with its own SQL check a payload with the same
//! function, [`validate_payload`]. The body stays the readable fallback of every kind (a
//! preview, a notification, a channel that cannot draw the kind), so a payload never replaces it.
//!
//! The stored payload is the shape's JSON with snake_case fields and no kind tag: the kind is
//! its own column. Unknown fields are refused, so a misspelt field fails loudly instead of
//! being dropped.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use super::MessageKind;

/// The limits every payload shape keeps. They follow the WhatsApp interactive-message limits,
/// so a payload this module accepts can be drawn on that channel too; a composing service may
/// keep tighter ones of its own.
pub mod limits {
    /// Characters in a type name: `ObjectRef::object_type`, `ContextRef::ref_type`.
    pub const TYPE_NAME_MAX: usize = 60;
    /// Characters in an object id that is not a UUID (`ObjectRef::object_id`).
    pub const OBJECT_ID_MAX: usize = 200;
    /// Characters in an option or reply id the sender chooses.
    pub const CHOICE_ID_MAX: usize = 64;

    /// Characters in a menu's header.
    pub const MENU_HEADER_MAX: usize = 60;
    /// Characters in the label of the button that opens a menu.
    pub const MENU_BUTTON_MAX: usize = 20;
    /// Sections in one menu.
    pub const MENU_SECTIONS_MAX: usize = 10;
    /// Options in one menu, across all its sections.
    pub const MENU_OPTIONS_MAX: usize = 10;
    /// Characters in a menu section's title.
    pub const MENU_SECTION_TITLE_MAX: usize = 24;
    /// Characters in a menu option's title.
    pub const MENU_OPTION_TITLE_MAX: usize = 24;
    /// Characters in a menu option's description.
    pub const MENU_OPTION_DESCRIPTION_MAX: usize = 72;
    /// Characters in a menu option's icon name.
    pub const MENU_OPTION_ICON_MAX: usize = 32;
    /// Characters in what a menu option opens or starts.
    pub const MENU_OPTION_TARGET_MAX: usize = 200;

    /// Characters in a multi-item message's title.
    pub const MULTI_TITLE_MAX: usize = 60;
    /// Sections in one multi-item message.
    pub const MULTI_SECTIONS_MAX: usize = 10;
    /// Items in one multi-item message, across all its sections.
    pub const MULTI_ITEMS_MAX: usize = 30;
    /// Characters in a multi-item section's title.
    pub const MULTI_SECTION_TITLE_MAX: usize = 24;

    /// Reply buttons under one message.
    pub const QUICK_REPLIES_MAX: usize = 3;
    /// Characters in a reply button's label.
    pub const QUICK_REPLY_LABEL_MAX: usize = 20;
}

/// A business object a card or a multi-item row points at, by a type name and an id the
/// composing service owns (the module never reads the object).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObjectRef {
    /// What the object is (`item`, `order`, `collection`, ...).
    pub object_type: String,
    /// The object's id, as text so that non-UUID ids fit too.
    pub object_id: String,
}

/// What tapping a menu option does. Exactly one per option.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MenuAction {
    /// Sends the option's title back as the counterpart's `menu_reply` message.
    Reply,
    /// Opens the object named by `target`.
    Open,
    /// Starts the flow named by `target`.
    Flow,
    /// Asks for a person to take over the conversation.
    Human,
}

impl MenuAction {
    /// Whether the action needs a `target` to know what to open or start.
    fn needs_target(self) -> bool {
        matches!(self, Self::Open | Self::Flow)
    }
}

/// One tappable option of a menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MenuOption {
    /// Unique within its menu; a `menu_reply` names the option by it.
    pub id: String,
    /// What the option says.
    pub title: String,
    /// One line under the title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// An icon name from the reader's own icon set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// What tapping it does.
    pub action: MenuAction,
    /// What `open` opens or `flow` starts; required for those two, ignored by the others.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

/// A titled group of menu options.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MenuSection {
    /// The group's title; a menu of one section may leave it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The options, in order.
    pub options: Vec<MenuOption>,
}

/// The payload of a `menu` message: an interactive list of options in sections.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MenuPayload {
    /// The title of the opened list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header: Option<String>,
    /// The label of the button that opens the list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub button_label: Option<String>,
    /// The sections, in order.
    pub sections: Vec<MenuSection>,
    /// After this the menu no longer takes replies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<DateTime<Utc>>,
    /// Whether the menu takes one reply only.
    #[serde(default)]
    pub single_choice: bool,
}

impl MenuPayload {
    /// The option with `id`, in any section.
    pub fn option(&self, id: &str) -> Option<&MenuOption> {
        self.sections
            .iter()
            .flat_map(|s| s.options.iter())
            .find(|o| o.id == id)
    }
}

/// The payload of a `menu_reply` message: the counterpart's choice from a menu message. Its body
/// carries the chosen option's title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MenuReplyPayload {
    /// The `menu` message being answered, in the same thread.
    pub menu_message_id: Uuid,
    /// The chosen option's id.
    pub option_id: String,
}

/// A titled group of items in a multi-item message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemSection {
    /// The group's title; a message of one section may leave it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The items, in order.
    pub items: Vec<ObjectRef>,
}

/// The payload of a `multi_item` message: several items in sections, sent as one message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MultiItemPayload {
    /// The message's title.
    pub title: String,
    /// The sections, in order.
    pub sections: Vec<ItemSection>,
}

/// One reply button under a `quick_replies` message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuickReply {
    /// Unique within its message.
    pub id: String,
    /// What the button says, and what a tap sends back.
    pub label: String,
}

/// The payload of a `quick_replies` message: the body's text with reply buttons under it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuickRepliesPayload {
    /// The buttons, in order.
    pub replies: Vec<QuickReply>,
}

/// A checked payload, one variant per non-text kind. Built only by [`validate_payload`], so a
/// value of this type always keeps its kind's shape and limits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum MessagePayload {
    /// A `card` message: one object.
    Card(ObjectRef),
    /// A `menu` message.
    Menu(MenuPayload),
    /// A `menu_reply` message.
    MenuReply(MenuReplyPayload),
    /// A `multi_item` message.
    MultiItem(MultiItemPayload),
    /// A `quick_replies` message.
    QuickReplies(QuickRepliesPayload),
}

impl MessagePayload {
    /// The kind this payload belongs to.
    pub fn kind(&self) -> MessageKind {
        match self {
            Self::Card(_) => MessageKind::Card,
            Self::Menu(_) => MessageKind::Menu,
            Self::MenuReply(_) => MessageKind::MenuReply,
            Self::MultiItem(_) => MessageKind::MultiItem,
            Self::QuickReplies(_) => MessageKind::QuickReplies,
        }
    }

    /// The JSON to store in `messages.payload`: the shape's fields, defaults filled in.
    pub fn to_json(&self) -> Result<Value, serde_json::Error> {
        serde_json::to_value(self)
    }
}

/// Why a payload was refused. [`PayloadError::code`] is the stable error code the hook rules
/// name (`schema/hooks/message.hook.yaml`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PayloadError {
    /// A text message carried a payload (rule MK1).
    #[error("a {kind} message carries no payload")]
    NotAllowed {
        /// The message's kind.
        kind: MessageKind,
    },
    /// A non-text message came without one (rule MK2).
    #[error("a {kind} message needs a payload")]
    Required {
        /// The message's kind.
        kind: MessageKind,
    },
    /// The payload does not have its kind's shape or breaks one of its limits (rule MK4).
    #[error("{kind} payload: {field}: {problem}")]
    Invalid {
        /// The message's kind.
        kind: MessageKind,
        /// Where in the payload the problem is (`sections[0].options[2].title`).
        field: String,
        /// What is wrong with it.
        problem: String,
    },
    /// A `menu_reply` names no live menu message of its thread (rule MK5).
    #[error("menu_reply: menu message {0} is not a live menu of this thread")]
    MenuNotFound(Uuid),
    /// A `menu_reply` names an option its menu does not have (rule MK5).
    #[error("menu_reply: the menu has no option {0:?}")]
    OptionNotFound(String),
}

impl PayloadError {
    /// The stable error code of the rule this error breaks.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotAllowed { .. } => "payload_not_allowed",
            Self::Required { .. } => "payload_required",
            Self::Invalid { .. } => "payload_invalid",
            Self::MenuNotFound(_) => "menu_not_found",
            Self::OptionNotFound(_) => "menu_option_not_found",
        }
    }
}

/// Check `payload` against the shape of `kind` and return it typed.
///
/// A text message takes no payload (`None`, or JSON `null`) and yields `Ok(None)`; every other
/// kind needs one and yields `Ok(Some(_))`. This is the one check of rules MK1, MK2 and MK4: the
/// module's validated send calls it, and so must a composing service that writes messages with
/// its own SQL. Rule MK5 (a `menu_reply` answers a live menu of its thread) needs the stored
/// menu, so it is the caller's second step: [`check_menu_reply`].
pub fn validate_payload(
    kind: MessageKind,
    payload: Option<&Value>,
) -> Result<Option<MessagePayload>, PayloadError> {
    let payload = payload.filter(|v| !v.is_null());
    let Some(value) = payload else {
        return match kind {
            MessageKind::Text => Ok(None),
            _ => Err(PayloadError::Required { kind }),
        };
    };
    let typed = match kind {
        MessageKind::Text => return Err(PayloadError::NotAllowed { kind }),
        MessageKind::Card => MessagePayload::Card(parse(kind, value)?),
        MessageKind::Menu => MessagePayload::Menu(parse(kind, value)?),
        MessageKind::MenuReply => MessagePayload::MenuReply(parse(kind, value)?),
        MessageKind::MultiItem => MessagePayload::MultiItem(parse(kind, value)?),
        MessageKind::QuickReplies => MessagePayload::QuickReplies(parse(kind, value)?),
    };
    check_limits(&typed)?;
    Ok(Some(typed))
}

/// Check that a `menu_reply` answers `menu` (the stored payload of the menu message it names,
/// already found live in the same thread by the caller) with one of its options, and that the
/// menu still takes replies at `now`.
pub fn check_menu_reply(
    reply: &MenuReplyPayload,
    menu: &MenuPayload,
    now: DateTime<Utc>,
) -> Result<(), PayloadError> {
    if menu.expires_at.is_some_and(|at| at <= now) {
        return Err(PayloadError::MenuNotFound(reply.menu_message_id));
    }
    if menu.option(&reply.option_id).is_none() {
        return Err(PayloadError::OptionNotFound(reply.option_id.clone()));
    }
    Ok(())
}

/// Deserialize `value` into the shape of `kind`, reporting serde's reason on failure.
fn parse<T: serde::de::DeserializeOwned>(
    kind: MessageKind,
    value: &Value,
) -> Result<T, PayloadError> {
    T::deserialize(value).map_err(|e| PayloadError::Invalid {
        kind,
        field: "payload".into(),
        problem: e.to_string(),
    })
}

/// Collects the first broken limit of one payload, naming where it is.
struct Limits {
    kind: MessageKind,
}

impl Limits {
    fn fail(&self, field: String, problem: String) -> PayloadError {
        PayloadError::Invalid {
            kind: self.kind,
            field,
            problem,
        }
    }

    /// A required text: not blank, at most `max` characters.
    fn text(
        &self,
        field: impl Fn() -> String,
        value: &str,
        max: usize,
    ) -> Result<(), PayloadError> {
        if value.trim().is_empty() {
            return Err(self.fail(field(), "must not be blank".into()));
        }
        self.max(field, value, max)
    }

    /// An optional text: when present, as [`Self::text`].
    fn opt_text(
        &self,
        field: impl Fn() -> String,
        value: Option<&str>,
        max: usize,
    ) -> Result<(), PayloadError> {
        value.map_or(Ok(()), |v| self.text(field, v, max))
    }

    fn max(&self, field: impl Fn() -> String, value: &str, max: usize) -> Result<(), PayloadError> {
        if value.chars().count() > max {
            return Err(self.fail(field(), format!("must be at most {max} characters")));
        }
        Ok(())
    }

    /// A list length between 1 and `max`.
    fn count(&self, field: &str, n: usize, max: usize) -> Result<(), PayloadError> {
        if n == 0 || n > max {
            return Err(self.fail(field.into(), format!("needs 1 to {max}, has {n}")));
        }
        Ok(())
    }

    fn object(&self, at: &str, o: &ObjectRef) -> Result<(), PayloadError> {
        self.text(
            || format!("{at}.object_type"),
            &o.object_type,
            limits::TYPE_NAME_MAX,
        )?;
        self.text(
            || format!("{at}.object_id"),
            &o.object_id,
            limits::OBJECT_ID_MAX,
        )
    }
}

/// Check the limits of a parsed payload (lengths, counts, unique ids, option targets).
fn check_limits(payload: &MessagePayload) -> Result<(), PayloadError> {
    let l = Limits {
        kind: payload.kind(),
    };
    match payload {
        MessagePayload::Card(o) => l.object("payload", o),
        MessagePayload::Menu(m) => check_menu(&l, m),
        MessagePayload::MenuReply(r) => {
            l.text(|| "option_id".into(), &r.option_id, limits::CHOICE_ID_MAX)
        }
        MessagePayload::MultiItem(m) => check_multi_item(&l, m),
        MessagePayload::QuickReplies(q) => {
            l.count("replies", q.replies.len(), limits::QUICK_REPLIES_MAX)?;
            let mut seen = std::collections::HashSet::new();
            for (i, r) in q.replies.iter().enumerate() {
                l.text(|| format!("replies[{i}].id"), &r.id, limits::CHOICE_ID_MAX)?;
                l.text(
                    || format!("replies[{i}].label"),
                    &r.label,
                    limits::QUICK_REPLY_LABEL_MAX,
                )?;
                if !seen.insert(r.id.as_str()) {
                    return Err(l.fail(format!("replies[{i}].id"), "is not unique".into()));
                }
            }
            Ok(())
        }
    }
}

fn check_menu(l: &Limits, m: &MenuPayload) -> Result<(), PayloadError> {
    l.opt_text(
        || "header".into(),
        m.header.as_deref(),
        limits::MENU_HEADER_MAX,
    )?;
    l.opt_text(
        || "button_label".into(),
        m.button_label.as_deref(),
        limits::MENU_BUTTON_MAX,
    )?;
    l.count("sections", m.sections.len(), limits::MENU_SECTIONS_MAX)?;
    let options: usize = m.sections.iter().map(|s| s.options.len()).sum();
    l.count("options", options, limits::MENU_OPTIONS_MAX)?;
    let mut seen = std::collections::HashSet::new();
    for (si, s) in m.sections.iter().enumerate() {
        l.opt_text(
            || format!("sections[{si}].title"),
            s.title.as_deref(),
            limits::MENU_SECTION_TITLE_MAX,
        )?;
        if s.options.is_empty() {
            return Err(l.fail(format!("sections[{si}].options"), "needs at least 1".into()));
        }
        for (oi, o) in s.options.iter().enumerate() {
            let at = || format!("sections[{si}].options[{oi}]");
            l.text(|| format!("{}.id", at()), &o.id, limits::CHOICE_ID_MAX)?;
            l.text(
                || format!("{}.title", at()),
                &o.title,
                limits::MENU_OPTION_TITLE_MAX,
            )?;
            l.opt_text(
                || format!("{}.description", at()),
                o.description.as_deref(),
                limits::MENU_OPTION_DESCRIPTION_MAX,
            )?;
            l.opt_text(
                || format!("{}.icon", at()),
                o.icon.as_deref(),
                limits::MENU_OPTION_ICON_MAX,
            )?;
            l.opt_text(
                || format!("{}.target", at()),
                o.target.as_deref(),
                limits::MENU_OPTION_TARGET_MAX,
            )?;
            if o.action.needs_target() && o.target.is_none() {
                return Err(l.fail(
                    format!("{}.target", at()),
                    "is required for open and flow".into(),
                ));
            }
            if !seen.insert(o.id.as_str()) {
                return Err(l.fail(format!("{}.id", at()), "is not unique in the menu".into()));
            }
        }
    }
    Ok(())
}

fn check_multi_item(l: &Limits, m: &MultiItemPayload) -> Result<(), PayloadError> {
    l.text(|| "title".into(), &m.title, limits::MULTI_TITLE_MAX)?;
    l.count("sections", m.sections.len(), limits::MULTI_SECTIONS_MAX)?;
    let items: usize = m.sections.iter().map(|s| s.items.len()).sum();
    l.count("items", items, limits::MULTI_ITEMS_MAX)?;
    for (si, s) in m.sections.iter().enumerate() {
        l.opt_text(
            || format!("sections[{si}].title"),
            s.title.as_deref(),
            limits::MULTI_SECTION_TITLE_MAX,
        )?;
        if s.items.is_empty() {
            return Err(l.fail(format!("sections[{si}].items"), "needs at least 1".into()));
        }
        for (ii, item) in s.items.iter().enumerate() {
            l.object(&format!("sections[{si}].items[{ii}]"), item)?;
        }
    }
    Ok(())
}

/// The business object a message is about (an order, a complaint), stored as
/// `context_ref_type` + `context_ref_id`. The module never reads the object; a composing service
/// keys its own rules on it (for example, which messages a block still lets through).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContextRef {
    /// What the object is (`order`, `complaint`, ...).
    #[serde(rename = "type")]
    pub ref_type: String,
    /// The object's id.
    pub id: Uuid,
}

/// Why a context reference was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ContextRefError {
    /// Only one of `context_ref_type` and `context_ref_id` was given (rule MK3).
    #[error("context_ref_type and context_ref_id are set together or not at all")]
    Incomplete,
    /// The type is blank or longer than its limit.
    #[error("context_ref_type must be 1 to {max} characters", max = limits::TYPE_NAME_MAX)]
    InvalidType,
}

impl ContextRefError {
    /// The stable error code of the rule this error breaks.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Incomplete => "context_ref_incomplete",
            Self::InvalidType => "context_ref_invalid",
        }
    }
}

impl ContextRef {
    /// A checked reference: the type is not blank and fits its limit.
    pub fn new(ref_type: impl Into<String>, id: Uuid) -> Result<Self, ContextRefError> {
        let ref_type = ref_type.into();
        if ref_type.trim().is_empty() || ref_type.chars().count() > limits::TYPE_NAME_MAX {
            return Err(ContextRefError::InvalidType);
        }
        Ok(Self { ref_type, id })
    }

    /// Read the reference back from its two columns: both set, or neither.
    pub fn from_columns(
        ref_type: Option<&str>,
        id: Option<Uuid>,
    ) -> Result<Option<Self>, ContextRefError> {
        match (ref_type, id) {
            (None, None) => Ok(None),
            (Some(t), Some(id)) => Self::new(t, id).map(Some),
            _ => Err(ContextRefError::Incomplete),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn menu(options: usize) -> Value {
        let opts: Vec<Value> = (0..options)
            .map(|i| json!({"id": format!("o{i}"), "title": format!("Option {i}"), "action": "reply"}))
            .collect();
        json!({"sections": [{"title": "Belanja", "options": opts}]})
    }

    #[test]
    fn text_takes_no_payload() {
        assert_eq!(validate_payload(MessageKind::Text, None), Ok(None));
        assert_eq!(
            validate_payload(MessageKind::Text, Some(&Value::Null)),
            Ok(None)
        );
        let e = validate_payload(MessageKind::Text, Some(&json!({}))).unwrap_err();
        assert_eq!(e.code(), "payload_not_allowed");
    }

    #[test]
    fn every_other_kind_needs_one() {
        for kind in [
            MessageKind::Card,
            MessageKind::Menu,
            MessageKind::MenuReply,
            MessageKind::MultiItem,
            MessageKind::QuickReplies,
        ] {
            let e = validate_payload(kind, None).unwrap_err();
            assert_eq!(e.code(), "payload_required", "{kind}");
        }
    }

    #[test]
    fn a_menu_keeps_its_option_limit() {
        assert!(validate_payload(MessageKind::Menu, Some(&menu(10))).is_ok());
        let e = validate_payload(MessageKind::Menu, Some(&menu(11))).unwrap_err();
        assert_eq!(e.code(), "payload_invalid");
    }

    #[test]
    fn open_and_flow_need_a_target() {
        let v =
            json!({"sections": [{"options": [{"id": "a", "title": "Katalog", "action": "open"}]}]});
        let e = validate_payload(MessageKind::Menu, Some(&v)).unwrap_err();
        assert!(matches!(e, PayloadError::Invalid { ref field, .. } if field.ends_with(".target")));
    }

    #[test]
    fn unknown_fields_are_refused() {
        let v = json!({"object_type": "item", "object_id": "1", "price": 10});
        let e = validate_payload(MessageKind::Card, Some(&v)).unwrap_err();
        assert_eq!(e.code(), "payload_invalid");
    }

    #[test]
    fn the_stored_json_fills_defaults() {
        let typed = validate_payload(MessageKind::Menu, Some(&menu(1)))
            .unwrap()
            .unwrap();
        assert_eq!(typed.to_json().unwrap()["single_choice"], json!(false));
    }

    #[test]
    fn a_context_ref_is_whole() {
        let id = Uuid::new_v4();
        assert_eq!(ContextRef::from_columns(None, None), Ok(None));
        assert_eq!(
            ContextRef::from_columns(Some("order"), None),
            Err(ContextRefError::Incomplete)
        );
        assert_eq!(
            ContextRef::from_columns(Some(" "), Some(id)),
            Err(ContextRefError::InvalidType)
        );
        assert!(ContextRef::from_columns(Some("order"), Some(id))
            .unwrap()
            .is_some());
    }
}
