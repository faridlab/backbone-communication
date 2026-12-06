//! Message kinds on the validated send: a payload must fit its kind, a context reference is
//! whole, a menu reply answers a live menu of its own thread, and a sender that writes only a
//! body keeps getting the text message it always got. Each case names the rule it proves
//! (`schema/hooks/message.hook.yaml`).

mod common;
use common::*;

use backbone_communication::application::service::communication_write_service::*;
use backbone_communication::domain::entity::{ContextRef, MessageKind};
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

async fn open(svc: &CommunicationWriteService) -> Uuid {
    svc.open_thread("whatsapp", None, None).await.unwrap()
}

async fn send(
    svc: &CommunicationWriteService,
    thread: Uuid,
    content: OutboundContent,
) -> Result<Uuid, CommError> {
    svc.send_outbound_content(
        thread,
        "+628".into(),
        content,
        &FakeChannel::new(),
        &CapturingSink::new(),
    )
    .await
}

async fn stored(
    pool: &sqlx::PgPool,
    id: Uuid,
) -> (String, Option<Value>, Option<String>, Option<Uuid>) {
    let r = sqlx::query(
        "SELECT kind::text AS kind, payload, context_ref_type, context_ref_id FROM communication.messages WHERE id=$1",
    )
    .bind(id)
    .fetch_one(pool)
    .await
    .unwrap();
    (
        r.get("kind"),
        r.get("payload"),
        r.get("context_ref_type"),
        r.get("context_ref_id"),
    )
}

fn menu() -> Value {
    json!({
        "header": "Mau dibantu apa?",
        "sections": [{
            "title": "Belanja",
            "options": [
                {"id": "catalog", "title": "Lihat katalog", "action": "open", "target": "catalog"},
                {"id": "admin", "title": "Bicara dengan admin", "action": "human"}
            ]
        }]
    })
}

// A body-only sender (the API before kinds) still stores a text message with no payload.
#[tokio::test]
async fn body_only_send_stays_text() {
    let pool = pool().await;
    let svc = CommunicationWriteService::new(pool.clone());
    let thread = open(&svc).await;
    let id = svc
        .send_outbound(
            thread,
            "+628".into(),
            "halo".into(),
            &FakeChannel::new(),
            &CapturingSink::new(),
        )
        .await
        .unwrap();
    assert_eq!(stored(&pool, id).await, ("text".into(), None, None, None));
}

// MK1: a text message with a payload is refused before anything is written.
#[tokio::test]
async fn mk1_text_with_payload_is_refused() {
    let pool = pool().await;
    let svc = CommunicationWriteService::new(pool.clone());
    let thread = open(&svc).await;
    let r = send(
        &svc,
        thread,
        OutboundContent::rich("halo", MessageKind::Text, json!({"a": 1})),
    )
    .await;
    assert!(
        matches!(r, Err(CommError::Payload(ref e)) if e.code() == "payload_not_allowed"),
        "{r:?}"
    );
}

// MK2: a card with no payload is refused.
#[tokio::test]
async fn mk2_card_without_payload_is_refused() {
    let pool = pool().await;
    let svc = CommunicationWriteService::new(pool.clone());
    let thread = open(&svc).await;
    let mut content = OutboundContent::text("Kemeja batik");
    content.kind = MessageKind::Card;
    let r = send(&svc, thread, content).await;
    assert!(
        matches!(r, Err(CommError::Payload(ref e)) if e.code() == "payload_required"),
        "{r:?}"
    );
}

// MK3: a card about an order stores both halves of its context reference, and the database
// refuses a raw-SQL row that names only one half.
#[tokio::test]
async fn mk3_context_ref_is_stored_whole() {
    let pool = pool().await;
    let svc = CommunicationWriteService::new(pool.clone());
    let thread = open(&svc).await;
    let order = Uuid::new_v4();
    let card = json!({"object_type": "order", "object_id": order.to_string()});
    let id = send(
        &svc,
        thread,
        OutboundContent::rich("Pesanan #12", MessageKind::Card, card.clone())
            .about(ContextRef::new("order", order).unwrap()),
    )
    .await
    .unwrap();
    assert_eq!(
        stored(&pool, id).await,
        ("card".into(), Some(card), Some("order".into()), Some(order))
    );

    let half = sqlx::query(
        "INSERT INTO communication.messages (thread_id, direction, channel, body, status, context_ref_type) \
         VALUES ($1, 'outbound', 'whatsapp', 'x', 'sent', 'order')",
    )
    .bind(thread)
    .execute(&pool)
    .await;
    assert!(
        half.is_err(),
        "the database must refuse half a context reference"
    );
}

// MK4: a menu stores its checked shape (defaults filled in); a menu past its option limit is refused.
#[tokio::test]
async fn mk4_menu_shape_and_limits() {
    let pool = pool().await;
    let svc = CommunicationWriteService::new(pool.clone());
    let thread = open(&svc).await;
    let id = send(
        &svc,
        thread,
        OutboundContent::rich("Hai, mau dibantu apa?", MessageKind::Menu, menu()),
    )
    .await
    .unwrap();
    let (kind, payload, _, _) = stored(&pool, id).await;
    assert_eq!(kind, "menu");
    assert_eq!(payload.unwrap()["single_choice"], json!(false));

    let options: Vec<Value> = (0..11)
        .map(|i| json!({"id": format!("o{i}"), "title": "x", "action": "reply"}))
        .collect();
    let too_many = json!({"sections": [{"options": options}]});
    let r = send(
        &svc,
        thread,
        OutboundContent::rich("x", MessageKind::Menu, too_many),
    )
    .await;
    assert!(
        matches!(r, Err(CommError::Payload(ref e)) if e.code() == "payload_invalid"),
        "{r:?}"
    );
}

// MK5: a menu reply answers a live menu of its own thread with one of its options; another
// thread's menu, an unknown option and an expired menu are refused.
#[tokio::test]
async fn mk5_menu_reply_answers_a_menu_of_its_thread() {
    let pool = pool().await;
    let svc = CommunicationWriteService::new(pool.clone());
    let thread = open(&svc).await;
    let other = open(&svc).await;
    let menu_id = send(
        &svc,
        thread,
        OutboundContent::rich("Mau dibantu apa?", MessageKind::Menu, menu()),
    )
    .await
    .unwrap();
    let reply = |option: &str| {
        OutboundContent::rich(
            "Lihat katalog",
            MessageKind::MenuReply,
            json!({"menu_message_id": menu_id, "option_id": option}),
        )
    };

    assert!(send(&svc, thread, reply("catalog")).await.is_ok());

    let r = send(&svc, other, reply("catalog")).await;
    assert!(
        matches!(r, Err(CommError::Payload(ref e)) if e.code() == "menu_not_found"),
        "{r:?}"
    );

    let r = send(&svc, thread, reply("nope")).await;
    assert!(
        matches!(r, Err(CommError::Payload(ref e)) if e.code() == "menu_option_not_found"),
        "{r:?}"
    );

    let mut expired = menu();
    expired["expires_at"] = json!("2020-01-01T00:00:00Z");
    let expired_id = send(
        &svc,
        thread,
        OutboundContent::rich("Lama", MessageKind::Menu, expired),
    )
    .await
    .unwrap();
    let r = send(
        &svc,
        thread,
        OutboundContent::rich(
            "Lihat katalog",
            MessageKind::MenuReply,
            json!({"menu_message_id": expired_id, "option_id": "catalog"}),
        ),
    )
    .await;
    assert!(
        matches!(r, Err(CommError::Payload(ref e)) if e.code() == "menu_not_found"),
        "{r:?}"
    );
}
