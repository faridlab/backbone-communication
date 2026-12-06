use serde::{Deserialize, Serialize};
use sqlx::Type;
use std::str::FromStr;
#[cfg(feature = "openapi")]
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[cfg_attr(feature = "openapi", derive(ToSchema))]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "message_kind", rename_all = "snake_case")]
pub enum MessageKind {
    Text,
    Card,
    Menu,
    MenuReply,
    MultiItem,
    QuickReplies,
}

impl std::fmt::Display for MessageKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Text => write!(f, "text"),
            Self::Card => write!(f, "card"),
            Self::Menu => write!(f, "menu"),
            Self::MenuReply => write!(f, "menu_reply"),
            Self::MultiItem => write!(f, "multi_item"),
            Self::QuickReplies => write!(f, "quick_replies"),
        }
    }
}

impl FromStr for MessageKind {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "text" => Ok(Self::Text),
            "card" => Ok(Self::Card),
            "menu" => Ok(Self::Menu),
            "menu_reply" => Ok(Self::MenuReply),
            "multi_item" => Ok(Self::MultiItem),
            "quick_replies" => Ok(Self::QuickReplies),
            _ => Err(format!("Unknown MessageKind variant: {}", s)),
        }
    }
}

impl Default for MessageKind {
    fn default() -> Self {
        Self::Text
    }
}
