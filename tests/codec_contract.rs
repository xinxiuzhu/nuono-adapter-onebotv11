use nuono_adapter_onebotv11::OneBotAdapter;
use nuono_app::platform::{Action, ActionTarget, MessageType, PlatformAdapter, UnifiedEvent};

#[test]
fn test_onebot_parse_group_message() {
    let adapter = OneBotAdapter;
    let raw = r#"{
        "post_type": "message",
        "message_type": "group",
        "sub_type": "normal",
        "message_id": 12345,
        "user_id": 10001,
        "group_id": 67890,
        "self_id": 123456,
        "raw_message": "hello world",
        "sender": {
            "user_id": 10001,
            "nickname": "TestUser",
            "card": "",
            "role": "member"
        },
        "time": 1700000000,
        "message": [
            {"type": "text", "data": {"text": "hello world"}}
        ]
    }"#;

    let event = adapter.parse_incoming(raw).expect("parse should succeed");
    assert!(matches!(adapter.platform_name(), "OneBot v11"));

    match event {
        UnifiedEvent::Message(msg) => {
            assert_eq!(msg.user_id, 10001);
            assert_eq!(msg.group_id, Some(67890));
            assert_eq!(msg.self_id, 123456);
            assert_eq!(msg.content, "hello world");
            assert_eq!(msg.message_type, MessageType::Group);
            assert!(!msg.segments.is_empty());
        }
        _ => panic!("Expected Message event"),
    }
}

#[test]
fn test_onebot_parse_private_message() {
    let adapter = OneBotAdapter;
    let raw = r#"{
        "post_type": "message",
        "message_type": "private",
        "sub_type": "friend",
        "message_id": 54321,
        "user_id": 10001,
        "self_id": 123456,
        "raw_message": "private msg",
        "sender": {
            "user_id": 10001,
            "nickname": "TestUser"
        },
        "time": 1700000000,
        "message": []
    }"#;

    let event = adapter.parse_incoming(raw).expect("parse should succeed");
    match event {
        UnifiedEvent::Message(msg) => {
            assert_eq!(msg.user_id, 10001);
            assert_eq!(msg.group_id, None);
            assert_eq!(msg.message_type, MessageType::Private);
            assert!(msg.is_private());
            assert!(!msg.is_group());
        }
        _ => panic!("Expected Message event"),
    }
}

#[test]
fn test_onebot_parse_notice() {
    let adapter = OneBotAdapter;
    let raw = r#"{
        "post_type": "notice",
        "notice_type": "group_increase",
        "sub_type": "approve",
        "group_id": 67890,
        "user_id": 10001,
        "self_id": 123456,
        "time": 1700000000
    }"#;

    let event = adapter.parse_incoming(raw).expect("parse should succeed");
    match event {
        UnifiedEvent::Notice(n) => {
            assert_eq!(n.notice_type, "group_increase");
        }
        _ => panic!("Expected Notice event"),
    }
    assert!(matches!(
        adapter.parse_incoming(raw).unwrap(),
        UnifiedEvent::Notice(_)
    ));
}

#[test]
fn test_onebot_extract_self_id() {
    let adapter = OneBotAdapter;
    let raw = r#"{"self_id": 123456, "post_type": "meta_event"}"#;
    assert_eq!(adapter.extract_self_id(raw), Some(123456));
}

#[test]
fn test_onebot_build_action_send_private() {
    let adapter = OneBotAdapter;
    let action = Action::SendMessage {
        target: ActionTarget::Private { user_id: 10001 },
        message: vec![nuono_app::platform::UnifiedSegment::Text {
            text: "hello".into(),
        }],
    };
    let json = adapter.build_action(&action);
    assert_eq!(json["action"], "send_private_msg");
    assert_eq!(json["params"]["user_id"], 10001);
}

#[test]
fn test_onebot_build_action_send_group() {
    let adapter = OneBotAdapter;
    let action = Action::SendMessage {
        target: ActionTarget::Group { group_id: 67890 },
        message: vec![nuono_app::platform::UnifiedSegment::Text {
            text: "hello".into(),
        }],
    };
    let json = adapter.build_action(&action);
    assert_eq!(json["action"], "send_group_msg");
    assert_eq!(json["params"]["group_id"], 67890);
}

#[test]
fn test_onebot_build_action_set_group_admin_keeps_enable_flag() {
    let adapter = OneBotAdapter;
    for enable in [true, false] {
        let action = Action::SetGroupAdmin {
            group_id: 67890,
            user_id: 10001,
            enable,
        };
        let json = adapter.build_action(&action);
        assert_eq!(json["action"], "set_group_admin");
        assert_eq!(json["params"]["group_id"], 67890);
        assert_eq!(json["params"]["user_id"], 10001);
        assert_eq!(json["params"]["enable"], enable);
    }
}

#[test]
fn test_onebot_build_action_delete_msg() {
    let adapter = OneBotAdapter;
    let action = Action::DeleteMessage {
        message_id: "12345".to_string(),
    };
    let json = adapter.build_action(&action);
    assert_eq!(json["action"], "delete_msg");
    assert_eq!(json["params"]["message_id"], "12345");
}

#[test]
fn test_onebot_capabilities() {
    let adapter = OneBotAdapter;
    let caps = adapter.capabilities();
    assert!(caps.send_message);
    assert!(caps.delete_message);
    assert!(caps.send_like);
    assert!(caps.group_admin);
    assert!(caps.get_group_list);
}

#[test]
fn test_unified_event_helpers() {
    let adapter = OneBotAdapter;
    let raw = r#"{
        "post_type": "message",
        "message_type": "group",
        "message_id": 1,
        "user_id": 100,
        "group_id": 200,
        "self_id": 300,
        "raw_message": "test",
        "sender": {"user_id": 100},
        "time": 0,
        "message": []
    }"#;

    let event = adapter.parse_incoming(raw).unwrap();
    assert!(event.is_message());
    assert!(!event.is_notice());
    assert_eq!(event.self_id(), Some(300));
    assert_eq!(event.user_id(), Some(100));
    assert_eq!(event.group_id(), Some(200));
}
