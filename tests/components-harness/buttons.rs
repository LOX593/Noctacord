use noctacord_components_check::model::Message;
use noctacord_components_check::{components::{buttons, ButtonInteraction, safe_link}, model::{Id, MessageUpdate}};

fn panel() -> Message { serde_json::from_str(include_str!("../fixtures/tickets-panel.json")).unwrap() }

#[test]
fn tickets_panel_retains_its_real_button_on_the_wire_and_in_cache() {
    let panel: serde_json::Value = serde_json::from_str(include_str!("../fixtures/tickets-panel.json")).unwrap();
    let message: Message = serde_json::from_value(panel.clone()).unwrap();
    let cached = serde_json::to_value(message).unwrap();
    assert_eq!(cached["components"], panel["components"], "the Tickets button was discarded");
}

#[test]
fn real_ticket_button_uses_the_bot_application_and_exact_custom_id() {
    let m = panel();
    let controls = buttons(&m);
    assert_eq!(controls.len(), 1);
    assert!(controls[0].label.contains("Открыть тикет"));
    let id = controls[0].custom_id.as_ref().unwrap();
    let action = ButtonInteraction::from_message(&m, None, id).unwrap();
    let body = action.body("test-session", "123456789").unwrap();
    assert_eq!(body["type"], 3);
    assert_eq!(body["application_id"], serde_json::json!(m.author.id));
    assert_eq!(body["message_id"], serde_json::json!(m.id));
    assert_eq!(body["channel_id"], serde_json::json!(m.channel_id));
    assert_eq!(body["guild_id"], serde_json::json!(m.guild_id));
    assert_eq!(body["data"], serde_json::json!({"component_type":2,"custom_id":id}));
    assert_eq!(body["session_id"], "test-session");
    assert_eq!(body["nonce"], "123456789");
    assert!(action.body("", "1").is_err());
    assert!(!m.forwardable());
}

#[test]
fn disabled_missing_link_and_non_bot_components_never_submit_an_interaction() {
    let mut m = panel();
    let id = buttons(&m)[0].custom_id.clone().unwrap();
    assert!(ButtonInteraction::from_message(&m, None, "invented").is_none());
    m.components[0]["components"][0]["disabled"] = serde_json::json!(true);
    assert!(ButtonInteraction::from_message(&m, None, &id).is_none());
    m.components[0]["components"][0]["disabled"] = serde_json::json!(false);
    m.components[0]["components"][0]["style"] = serde_json::json!(5);
    m.components[0]["components"][0]["url"] = serde_json::json!("https://discord.com/channels/1/2");
    assert!(ButtonInteraction::from_message(&m, None, &id).is_none());
    m.components[0]["components"][0]["style"] = serde_json::json!(1);
    m.author.bot = false;
    assert!(ButtonInteraction::from_message(&m, None, &id).is_none());
    m.application_id = Some(Id(7));
    assert!(ButtonInteraction::from_message(&m, None, &id).is_some());
}

#[test]
fn component_updates_distinguish_no_change_from_removal_and_cache_round_trips() {
    let missing: MessageUpdate = serde_json::from_value(serde_json::json!({"id":"1","channel_id":"2"})).unwrap();
    assert!(missing.components.is_none());
    let clear: MessageUpdate = serde_json::from_value(serde_json::json!({"id":"1","channel_id":"2","components":[]})).unwrap();
    assert_eq!(clear.components.unwrap().len(), 0);
    let m = panel();
    let cached: Message = serde_json::from_value(serde_json::to_value(&m).unwrap()).unwrap();
    assert_eq!(buttons(&cached)[0].custom_id, buttons(&m)[0].custom_id);
}

#[test]
fn unknown_components_and_malformed_buttons_are_safe_and_links_never_run_local_schemes() {
    let mut m = panel();
    m.components = vec![serde_json::json!({"type":999,"components":[]}), serde_json::json!({"type":2,"style":6,"label":"Premium"}),serde_json::json!({"type":2,"style":1,"label":"Broken"})];
    assert_eq!(buttons(&m).len(), 1);
    assert!(buttons(&m)[0].disabled);
    for url in ["javascript:alert(1)","file:///C:/secret","https://user:pass@example.com","not a url"] { assert!(!safe_link(url)); }
    assert!(safe_link("https://discord.com/channels/1/2"));
}
