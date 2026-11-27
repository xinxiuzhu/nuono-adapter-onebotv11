//! Nuono 的 OneBot v11 协议适配器。

use async_trait::async_trait;
pub mod avatar;
pub mod normalization;
mod runtime;
pub use runtime::nuono_create_adapter;
use serde_json::Value;

use nuono_app::platform::{
    Action, ActionTarget, AdapterCapabilities, MessageType, PlatformAdapter, SenderInfo,
    UnifiedEvent, UnifiedMessage, UnifiedMeta, UnifiedNotice, UnifiedRequest, UnifiedSegment,
};
use nuono_error::{NuonoError, Result};

#[derive(Debug)]
pub struct OneBotAdapter;

#[async_trait]
impl PlatformAdapter for OneBotAdapter {
    fn platform_name(&self) -> &str {
        "OneBot v11"
    }

    fn platform_version(&self) -> &str {
        "v11"
    }

    fn capabilities(&self) -> AdapterCapabilities {
        AdapterCapabilities {
            markdown: false,
            template_markdown: false,
            buttons: false,
            interactions: false,
            send_message: true,
            delete_message: true,
            send_like: true,
            group_admin: true,
            group_ban: true,
            group_kick: true,
            get_group_list: true,
            get_friend_list: true,
            handle_request: true,
            send_image: true,
            send_voice: true,
            send_video: false,
            custom_action: true,
        }
    }

    fn extract_self_id(&self, raw: &str) -> Option<i64> {
        serde_json::from_str::<Value>(raw).ok().and_then(|v| {
            v.get("self_id").and_then(|id| {
                id.as_i64()
                    .or_else(|| id.as_str().and_then(|s| s.parse::<i64>().ok()))
            })
        })
    }

    fn parse_incoming(&self, raw: &str) -> Result<UnifiedEvent> {
        let v: Value = serde_json::from_str(raw)
            .map_err(|e| NuonoError::OneBot(format!("JSON 解析失败: {}", e)))?;

        let post_type = v
            .get("post_type")
            .and_then(|p| p.as_str())
            .unwrap_or("unknown");

        match post_type {
            "message" => self.parse_message(&v),
            "notice" => self.parse_notice(&v),
            "request" => self.parse_request(&v),
            "meta_event" => self.parse_meta(&v),
            _ => Err(NuonoError::OneBot(format!("未知 post_type: {}", post_type))),
        }
    }

    fn build_action(&self, action: &Action) -> Value {
        match action {
            Action::SendMessage { target, message } => {
                let content = self.segments_to_protocol(message);
                match target {
                    ActionTarget::Private { user_id } => serde_json::json!({
                        "action": "send_private_msg",
                        "params": { "user_id": user_id, "message": content }
                    }),
                    ActionTarget::Group { group_id } => serde_json::json!({
                        "action": "send_group_msg",
                        "params": { "group_id": group_id, "message": content }
                    }),
                    ActionTarget::Channel {
                        guild_id,
                        channel_id,
                    } => serde_json::json!({
                        "action": "send_guild_channel_msg",
                        "params": { "guild_id": guild_id, "channel_id": channel_id, "message": content }
                    }),
                }
            }
            Action::DeleteMessage { message_id } => serde_json::json!({
                "action": "delete_msg",
                "params": { "message_id": message_id }
            }),
            Action::SendLike { user_id, times } => serde_json::json!({
                "action": "send_like",
                "params": { "user_id": user_id, "times": times }
            }),
            Action::SetGroupBan {
                group_id,
                user_id,
                duration,
            } => serde_json::json!({
                "action": "set_group_ban",
                "params": { "group_id": group_id, "user_id": user_id, "duration": duration }
            }),
            Action::SetGroupKick {
                group_id,
                user_id,
                reject_add_request,
            } => serde_json::json!({
                "action": "set_group_kick",
                "params": { "group_id": group_id, "user_id": user_id, "reject_add_request": reject_add_request }
            }),
            Action::SetGroupCard {
                group_id,
                user_id,
                card,
            } => serde_json::json!({
                "action": "set_group_card",
                "params": { "group_id": group_id, "user_id": user_id, "card": card }
            }),
            Action::SetGroupLeave {
                group_id,
                is_dismiss,
            } => serde_json::json!({
                "action": "set_group_leave",
                "params": { "group_id": group_id, "is_dismiss": is_dismiss }
            }),
            Action::GetGroupList => serde_json::json!({
                "action": "get_group_list",
                "params": {}
            }),
            Action::GetFriendList => serde_json::json!({
                "action": "get_friend_list",
                "params": {}
            }),
            Action::GetGroupMemberInfo { group_id, user_id } => serde_json::json!({
                "action": "get_group_member_info",
                "params": { "group_id": group_id, "user_id": user_id }
            }),
            Action::GetLoginInfo => serde_json::json!({
                "action": "get_login_info",
                "params": {}
            }),
            Action::SetGroupAdmin {
                group_id,
                user_id,
                enable,
            } => serde_json::json!({
                "action": "set_group_admin",
                "params": { "group_id": group_id, "user_id": user_id, "enable": enable }
            }),
            Action::HandleRequest {
                request_type,
                flag,
                approve,
                remark,
            } => {
                let action_name = match request_type.as_str() {
                    "friend" => "set_friend_add_request",
                    _ => "set_group_add_request",
                };
                let mut params = serde_json::json!({
                    "flag": flag,
                    "approve": approve,
                });
                if let Some(r) = remark {
                    params["remark"] = serde_json::json!(r);
                }
                serde_json::json!({
                    "action": action_name,
                    "params": params
                })
            }
            Action::Custom { action, params } => serde_json::json!({
                "action": action,
                "params": params
            }),
        }
    }

    fn build_send_message(
        &self,
        target_type: &MessageType,
        target_id: i64,
        content: &str,
    ) -> Value {
        let action = Action::SendMessage {
            target: match target_type {
                MessageType::Private => ActionTarget::Private { user_id: target_id },
                MessageType::Group => ActionTarget::Group {
                    group_id: target_id,
                },
                MessageType::Channel => ActionTarget::Channel {
                    guild_id: 0,
                    channel_id: target_id,
                },
            },
            message: vec![UnifiedSegment::Text {
                text: content.to_string(),
            }],
        };
        self.build_action(&action)
    }

    fn segments_to_protocol(&self, segments: &[UnifiedSegment]) -> Value {
        nuono_app::platform::outbound::compatibility_segments(segments)
    }
}

/// 宽容的数字 ID 解析：数字或数字字符串都接受，其余返回 `None`。
///
/// NapCat 等实现可能把 message_id、qq、face id 下发为字符串。
fn id_as_i64(v: Option<&Value>) -> Option<i64> {
    v.and_then(|v| {
        v.as_i64()
            .or_else(|| v.as_str().and_then(|s| s.parse::<i64>().ok()))
    })
}

impl OneBotAdapter {
    fn parse_message(&self, v: &Value) -> Result<UnifiedEvent> {
        // 缺失/类型不匹配的数字字段以 0 作为“未知”sentinel，以保持宽松兼容；
        // raw 始终保留原值，调用方不得把 0 当成真实平台账号或用户。
        let self_id = v.get("self_id").and_then(|id| id.as_i64()).unwrap_or(0);
        let user_id = v.get("user_id").and_then(|id| id.as_i64()).unwrap_or(0);
        let group_id = v.get("group_id").and_then(|id| id.as_i64());
        let message_type = v
            .get("message_type")
            .and_then(|m| m.as_str())
            .unwrap_or("private");

        let sender = v
            .get("sender")
            .map(|s| SenderInfo {
                user_id: s
                    .get("user_id")
                    .and_then(|id| id.as_i64())
                    .map(|id| id.to_string())
                    .unwrap_or_default(),
                nickname: s.get("nickname").and_then(|n| n.as_str()).map(String::from),
                card: s.get("card").and_then(|n| n.as_str()).map(String::from),
                role: s.get("role").and_then(|n| n.as_str()).map(String::from),
            })
            .unwrap_or_else(|| SenderInfo {
                user_id: user_id.to_string(),
                nickname: None,
                card: None,
                role: None,
            });

        // 统一段模型只识别常用子集。未知 OneBot 段保留为 Custom；已知段若关键
        // 字段不是预期数字/字符串则会被丢弃，完整信息仍可从 raw 读取。
        let segments =
            v.get("message")
                .and_then(|m| m.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|seg| {
                            let seg_type = seg.get("type").and_then(|t| t.as_str()).unwrap_or("");
                            match seg_type {
                                "text" => seg
                                    .get("data")
                                    .and_then(|d| d.get("text"))
                                    .and_then(|t| t.as_str())
                                    .map(|t| UnifiedSegment::Text {
                                        text: t.to_string(),
                                    }),
                                "image" => seg
                                    .get("data")
                                    .and_then(|d| {
                                        d.get("url")
                                            .and_then(Value::as_str)
                                            .filter(|url| !url.trim().is_empty())
                                            .or_else(|| d.get("file").and_then(Value::as_str))
                                    })
                                    .map(|u| UnifiedSegment::Image { url: u.to_string() }),
                                "at" => {
                                    // 优先保留字符串形式的原生 ID（避免丢失前导零或超出 i64 范围）。
                                    let qq = seg.get("data").and_then(|d| d.get("qq"));
                                    match qq {
                                        Some(Value::String(id)) if id == "all" => {
                                            Some(UnifiedSegment::AtAll)
                                        }
                                        Some(Value::String(id)) if !id.is_empty() => {
                                            Some(UnifiedSegment::AtUser {
                                                user_id: id.clone(),
                                            })
                                        }
                                        Some(value) => value
                                            .as_i64()
                                            .map(|user_id| UnifiedSegment::At { user_id })
                                            .or_else(|| {
                                                value.as_u64().map(|id| UnifiedSegment::AtUser {
                                                    user_id: id.to_string(),
                                                })
                                            }),
                                        None => None,
                                    }
                                }
                                "face" => id_as_i64(seg.get("data").and_then(|d| d.get("id")))
                                    .map(|id| UnifiedSegment::Face { id }),
                                "reply" => id_as_i64(seg.get("data").and_then(|d| d.get("id")))
                                    .map(|id| UnifiedSegment::Reply {
                                        message_id: id.to_string(),
                                    }),
                                _ => {
                                    let data = seg.get("data").cloned().unwrap_or_default();
                                    Some(UnifiedSegment::Custom {
                                        type_name: seg_type.to_string(),
                                        data,
                                    })
                                }
                            }
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();

        Ok(UnifiedEvent::Message(UnifiedMessage {
            message_id: v
                .get("message_id")
                .and_then(|id| id.as_i64())
                .map(|id| id.to_string())
                .unwrap_or_default(),
            self_id,
            user_id,
            group_id,
            content: v
                .get("raw_message")
                .and_then(|m| m.as_str())
                .unwrap_or("")
                .to_string(),
            message_type: match message_type {
                "group" => MessageType::Group,
                "guild" => MessageType::Channel,
                _ => MessageType::Private,
            },
            sub_type: v
                .get("sub_type")
                .and_then(|s| s.as_str())
                .unwrap_or("")
                .to_string(),
            sender,
            time: v.get("time").and_then(|t| t.as_i64()).unwrap_or(0),
            raw: v.clone(),
            segments,
        }))
    }

    fn parse_notice(&self, v: &Value) -> Result<UnifiedEvent> {
        Ok(UnifiedEvent::Notice(UnifiedNotice {
            self_id: v.get("self_id").and_then(|id| id.as_i64()).unwrap_or(0),
            notice_type: v
                .get("notice_type")
                .and_then(|n| n.as_str())
                .unwrap_or("")
                .to_string(),
            sub_type: v
                .get("sub_type")
                .and_then(|n| n.as_str())
                .unwrap_or("")
                .to_string(),
            raw: v.clone(),
        }))
    }

    fn parse_request(&self, v: &Value) -> Result<UnifiedEvent> {
        Ok(UnifiedEvent::Request(UnifiedRequest {
            self_id: v.get("self_id").and_then(|id| id.as_i64()).unwrap_or(0),
            request_type: v
                .get("request_type")
                .and_then(|n| n.as_str())
                .unwrap_or("")
                .to_string(),
            sub_type: v
                .get("sub_type")
                .and_then(|n| n.as_str())
                .unwrap_or("")
                .to_string(),
            raw: v.clone(),
        }))
    }

    fn parse_meta(&self, v: &Value) -> Result<UnifiedEvent> {
        Ok(UnifiedEvent::Meta(UnifiedMeta {
            self_id: v.get("self_id").and_then(|id| id.as_i64()).unwrap_or(0),
            meta_event_type: v
                .get("meta_event_type")
                .and_then(|n| n.as_str())
                .unwrap_or("")
                .to_string(),
            sub_type: v
                .get("sub_type")
                .and_then(|n| n.as_str())
                .unwrap_or("")
                .to_string(),
            raw: v.clone(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::{OneBotAdapter, PlatformAdapter};

    fn parse(raw: &str) -> nuono_app::platform::UnifiedEvent {
        OneBotAdapter
            .parse_incoming(raw)
            .expect("onebot event should parse")
    }

    fn segments(raw: &str) -> Vec<nuono_app::platform::UnifiedSegment> {
        match parse(raw) {
            nuono_app::platform::UnifiedEvent::Message(m) => m.segments,
            _ => panic!("expected message event"),
        }
    }

    #[test]
    fn incoming_image_prefers_download_url_and_falls_back_to_file() {
        let parsed = segments(
            r#"{"post_type":"message","message_type":"group","message":[
            {"type":"image","data":{"file":"opaque-image-id","url":"https://example.com/image.png"}},
            {"type":"image","data":{"file":"fallback-image-id","url":""}}]}"#,
        );
        assert!(
            matches!(&parsed[0], nuono_app::platform::UnifiedSegment::Image{url} if url == "https://example.com/image.png")
        );
        assert!(
            matches!(&parsed[1], nuono_app::platform::UnifiedSegment::Image{url} if url == "fallback-image-id")
        );
    }

    #[test]
    fn parses_at_segment_with_numeric_or_string_qq() {
        // NapCat 实际下发字符串 qq；go-cqhttp 下发数字。两种都要能识别。
        let numeric = segments(
            r#"{"post_type":"message","message_type":"group","message":[
                {"type":"at","data":{"qq":123456}}]}"#,
        );
        assert!(matches!(
            numeric[0],
            nuono_app::platform::UnifiedSegment::At { user_id: 123456 }
        ));

        let string = segments(
            r#"{"post_type":"message","message_type":"group","message":[
                {"type":"at","data":{"qq":"123456"}}]}"#,
        );
        assert!(matches!(
            string[0],
            nuono_app::platform::UnifiedSegment::AtUser { ref user_id } if user_id == "123456"
        ));
    }

    #[test]
    fn native_mentions_round_trip_without_integer_coercion() {
        use nuono_app::platform::PlatformAdapter;
        use serde_json::json;
        for id in [
            json!("00123"),
            json!("ou_openid"),
            json!("18446744073709551615"),
            json!(18446744073709551615_u64),
        ] {
            let message = json!({"post_type":"message","message_type":"group","message":[{"type":"at","data":{"qq":id}}]});
            let parsed = segments(&message.to_string());
            let expected = id
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| id.to_string());
            assert!(
                matches!(&parsed[0], nuono_app::platform::UnifiedSegment::AtUser { user_id } if user_id == &expected)
            );
            let outgoing = super::OneBotAdapter.segments_to_protocol(&parsed);
            assert_eq!(outgoing[0]["data"]["qq"], expected);
        }
        let malformed = segments(
            r#"{"post_type":"message","message_type":"group","message":[{"type":"at","data":{"qq":1.5}},{"type":"at","data":{"qq":true}},{"type":"at","data":{"qq":""}}]}"#,
        );
        assert!(malformed.is_empty());
    }

    #[test]
    fn parses_at_all_and_tolerant_reply_id() {
        let parsed = segments(
            r#"{"post_type":"message","message_type":"group","message":[
                {"type":"reply","data":{"id":"998877"}},
                {"type":"at","data":{"qq":"all"}}]}"#,
        );
        assert!(matches!(
            parsed[0],
            nuono_app::platform::UnifiedSegment::Reply { ref message_id } if message_id == "998877"
        ));
        assert!(matches!(
            parsed[1],
            nuono_app::platform::UnifiedSegment::AtAll
        ));
    }
}
