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
            send_video: true,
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
            } => match request_type.as_str() {
                "friend" => {
                    let mut params = serde_json::json!({
                        "flag": flag,
                        "approve": approve,
                    });
                    if let Some(r) = remark {
                        params["remark"] = serde_json::json!(r);
                    }
                    serde_json::json!({
                        "action": "set_friend_add_request",
                        "params": params
                    })
                }
                other => {
                    let sub_type = match other {
                        "invite" | "group.invite" => "invite",
                        _ => "add",
                    };
                    let mut params = serde_json::json!({
                        "flag": flag,
                        "sub_type": sub_type,
                        "approve": approve,
                    });
                    if let Some(r) = remark {
                        params["reason"] = serde_json::json!(r);
                    }
                    serde_json::json!({
                        "action": "set_group_add_request",
                        "params": params
                    })
                }
            },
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

/// 宽容的原生 ID 字符串解析：非空字符串或非零整数均可解析。
fn id_as_string(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(s) => {
            let trimmed = s.trim();
            (!trimmed.is_empty() && trimmed != "0").then(|| trimmed.to_owned())
        }
        Value::Number(n) => {
            let s = n.to_string();
            (s != "0").then_some(s)
        }
        _ => None,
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

/// 提取 OneBot 媒体段地址：优先使用可下载的 `url`，缺失或为空时回退到 `file`。
fn media_source(data: &Value) -> Option<String> {
    data.get("url")
        .and_then(Value::as_str)
        .filter(|url| !url.trim().is_empty())
        .or_else(|| {
            data.get("file")
                .and_then(Value::as_str)
                .filter(|file| !file.trim().is_empty())
        })
        .map(str::to_owned)
}

/// 反转义 OneBot v11 CQ 码文本与参数值（遵循标准顺序：先还原符号实体，最后还原 `&amp;`）。
fn unescape_cq(raw: &str, in_param: bool) -> String {
    let text = raw.replace("&#91;", "[").replace("&#93;", "]");
    let text = if in_param {
        text.replace("&#44;", ",")
    } else {
        text
    };
    text.replace("&amp;", "&")
}

/// 将单个 OneBot v11 消息段（无论来自 JSON 数组还是 CQ 码字符串）映射为 `UnifiedSegment`。
fn parse_onebot_segment(seg_type: &str, data: Option<&Value>) -> Option<UnifiedSegment> {
    match seg_type {
        "text" => data
            .and_then(|d| d.get("text"))
            .and_then(|t| t.as_str())
            .map(|t| UnifiedSegment::Text {
                text: t.to_string(),
            }),
        "image" => data
            .and_then(media_source)
            .map(|url| UnifiedSegment::Image { url }),
        "record" => data
            .and_then(media_source)
            .map(|url| UnifiedSegment::Voice { url }),
        "video" => data
            .and_then(media_source)
            .map(|url| UnifiedSegment::Video { url }),
        "file" => data.and_then(|d| {
            let url = media_source(d)?;
            let name = d
                .get("name")
                .or_else(|| d.get("file_name"))
                .or_else(|| d.get("file"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .unwrap_or("")
                .to_owned();
            Some(UnifiedSegment::File { url, name })
        }),
        "at" => {
            // 优先保留字符串形式的原生 ID（避免丢失前导零或超出 i64 范围）。
            let qq = data.and_then(|d| d.get("qq"));
            match qq {
                Some(Value::String(id)) if id == "all" => Some(UnifiedSegment::AtAll),
                Some(Value::String(id)) if !id.is_empty() => Some(UnifiedSegment::AtUser {
                    user_id: id.clone(),
                }),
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
        "face" => id_as_i64(data.and_then(|d| d.get("id"))).map(|id| UnifiedSegment::Face { id }),
        "reply" => id_as_string(data.and_then(|d| d.get("id"))).map(|message_id| {
            let text = data
                .and_then(|d| d.get("text"))
                .and_then(Value::as_str)
                .map(str::to_owned);
            let sender_id = id_as_string(data.and_then(|d| d.get("sender_id")));
            let images = data
                .and_then(|d| d.get("images"))
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            UnifiedSegment::Reply {
                message_id,
                text,
                sender_id,
                images,
            }
        }),
        _ => Some(UnifiedSegment::Custom {
            type_name: seg_type.to_string(),
            data: data.cloned().unwrap_or_default(),
        }),
    }
}

/// 解析 OneBot v11 CQ 码字符串格式（`[CQ:type,k=v,...]`）为统一消息段列表。
fn parse_cq_string_segments(input: &str) -> Vec<UnifiedSegment> {
    let mut segments = Vec::new();
    let mut cursor = 0;

    while let Some(rel) = input[cursor..].find("[CQ:") {
        let start = cursor + rel;
        let Some(end_rel) = input[start + 4..].find(']') else {
            break;
        };
        let end = start + 4 + end_rel + 1;
        let inner = &input[start + 4..end - 1];
        let mut parts = inner.split(',');
        let seg_type = parts.next().unwrap_or("").trim();
        if seg_type.is_empty()
            || !seg_type
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            cursor = start + 4;
            continue;
        }
        if start > cursor {
            segments.push(UnifiedSegment::Text {
                text: unescape_cq(&input[cursor..start], false),
            });
        }
        let mut map = serde_json::Map::new();
        for pair in parts {
            if let Some((key, val)) = pair.split_once('=') {
                let key = key.trim();
                if !key.is_empty() {
                    map.insert(key.to_owned(), Value::String(unescape_cq(val, true)));
                }
            }
        }
        let data = Value::Object(map);
        if let Some(segment) = parse_onebot_segment(seg_type, Some(&data)) {
            segments.push(segment);
        }
        cursor = end;
    }

    if cursor < input.len() {
        segments.push(UnifiedSegment::Text {
            text: unescape_cq(&input[cursor..], false),
        });
    }
    segments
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
                user_id: id_as_string(s.get("user_id")).unwrap_or_default(),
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

        // 同时支持 OneBot v11 数组格式与 CQ 码字符串格式；未知段保留为 Custom，完整原始负载仍保留在 raw 中。
        let segments = match v.get("message") {
            Some(Value::Array(arr)) => arr
                .iter()
                .filter_map(|seg| {
                    let seg_type = seg.get("type").and_then(|t| t.as_str()).unwrap_or("");
                    parse_onebot_segment(seg_type, seg.get("data"))
                })
                .collect(),
            Some(Value::String(cq)) => parse_cq_string_segments(cq),
            _ => Vec::new(),
        };

        Ok(UnifiedEvent::Message(UnifiedMessage {
            message_id: id_as_string(v.get("message_id")).unwrap_or_default(),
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
        use nuono_app::platform::normalization::NoticeKind;

        let self_id = v.get("self_id").and_then(Value::as_i64).unwrap_or(0);
        let self_id_str = id_as_string(v.get("self_id"));
        let notice_type = v
            .get("notice_type")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let sub_type = v
            .get("sub_type")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let time = v.get("time").and_then(Value::as_i64).unwrap_or(0);
        let group_id = id_as_string(v.get("group_id"));
        let user_id = id_as_string(v.get("user_id"));
        let operator_id = id_as_string(v.get("operator_id"));
        let target_id = id_as_string(v.get("target_id"));

        let (kind, actor_id, resolved_target) = match (notice_type.as_str(), sub_type.as_str()) {
            ("group_increase", _) => {
                let is_self = self_id_str.is_some() && user_id == self_id_str;
                if is_self {
                    (NoticeKind::BotJoined, operator_id, self_id_str)
                } else {
                    (NoticeKind::MemberJoined, operator_id, user_id)
                }
            }
            ("group_decrease", sub) => {
                let is_self = sub == "kick_me" || (self_id_str.is_some() && user_id == self_id_str);
                if is_self {
                    (NoticeKind::BotLeft, operator_id, self_id_str)
                } else {
                    (NoticeKind::MemberLeft, operator_id, user_id)
                }
            }
            ("friend_add", _) => (NoticeKind::BotJoined, user_id, self_id_str),
            ("notify", "poke") => (NoticeKind::Poke, user_id, target_id),
            _ => {
                let custom_kind = if sub_type.is_empty() {
                    notice_type.clone()
                } else {
                    format!("{notice_type}.{sub_type}")
                };
                let resolved_target = target_id
                    .or_else(|| operator_id.is_some().then_some(user_id.clone()).flatten());
                (
                    NoticeKind::Custom {
                        kind: custom_kind,
                        data: v.clone(),
                        raw: v.clone(),
                    },
                    operator_id.or(user_id),
                    resolved_target,
                )
            }
        };

        Ok(UnifiedEvent::Notice(
            UnifiedNotice::new(self_id, kind, notice_type, sub_type, v.clone())
                .with_actor(actor_id)
                .with_target(resolved_target)
                .with_group(group_id)
                .with_time(time),
        ))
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
            nuono_app::platform::UnifiedSegment::Reply { ref message_id, .. } if message_id == "998877"
        ));
        assert!(matches!(
            parsed[1],
            nuono_app::platform::UnifiedSegment::AtAll
        ));
    }

    #[test]
    fn maps_onebot_notices_to_typed_notice_kind_and_normalizes_without_event_id() {
        use nuono_app::platform::normalization::{
            BotIdentity, ConversationRef, IdentityKind, IdentityRef, IdentityScheme, NoticeKind,
            Platform, Utc,
        };

        let bot = BotIdentity::new(
            "ob-1",
            IdentityRef::new(
                Platform::OneBot,
                IdentityKind::Bot,
                IdentityScheme::Native,
                "10000",
                None::<String>,
            )
            .unwrap(),
            None,
        )
        .unwrap();
        let now = Utc::now();

        // 1. 普通成员进群 -> MemberJoined
        let member_join = parse(
            r#"{"post_type":"notice","notice_type":"group_increase","sub_type":"approve","self_id":10000,"group_id":30001,"user_id":20002,"operator_id":20001,"time":1700000000}"#,
        );
        let domain = crate::normalization::normalize_event(&bot, &member_join, now).unwrap();
        assert_eq!(domain.notice(), Some(&NoticeKind::MemberJoined));
        assert_eq!(domain.actor.as_ref().unwrap().value().as_str(), "20001");
        assert_eq!(domain.target.as_ref().unwrap().value().as_str(), "20002");
        assert!(matches!(
            domain.conversation,
            Some(ConversationRef::Group { ref group }) if group.value().as_str() == "30001"
        ));

        // 2. 机器人自己进群 -> BotJoined
        let bot_join = parse(
            r#"{"post_type":"notice","notice_type":"group_increase","sub_type":"invite","self_id":10000,"group_id":30001,"user_id":10000,"operator_id":20001,"time":1700000000}"#,
        );
        let domain = crate::normalization::normalize_event(&bot, &bot_join, now).unwrap();
        assert_eq!(domain.notice(), Some(&NoticeKind::BotJoined));
        assert_eq!(domain.target.as_ref(), Some(&bot.account_id));

        // 3. 机器人被踢出群 -> BotLeft；普通成员退群 -> MemberLeft
        let bot_left = parse(
            r#"{"post_type":"notice","notice_type":"group_decrease","sub_type":"kick_me","self_id":10000,"group_id":30001,"user_id":10000,"operator_id":20001}"#,
        );
        let domain = crate::normalization::normalize_event(&bot, &bot_left, now).unwrap();
        assert_eq!(domain.notice(), Some(&NoticeKind::BotLeft));
        assert_eq!(domain.target.as_ref(), Some(&bot.account_id));

        let member_left = parse(
            r#"{"post_type":"notice","notice_type":"group_decrease","sub_type":"leave","self_id":10000,"group_id":30001,"user_id":20002,"operator_id":20002}"#,
        );
        let domain = crate::normalization::normalize_event(&bot, &member_left, now).unwrap();
        assert_eq!(domain.notice(), Some(&NoticeKind::MemberLeft));
        assert_eq!(domain.target.as_ref().unwrap().value().as_str(), "20002");

        // 4. 添加好友 -> BotJoined（私聊会话）
        let friend_add = parse(
            r#"{"post_type":"notice","notice_type":"friend_add","self_id":10000,"user_id":20005}"#,
        );
        let domain = crate::normalization::normalize_event(&bot, &friend_add, now).unwrap();
        assert_eq!(domain.notice(), Some(&NoticeKind::BotJoined));
        assert_eq!(domain.actor.as_ref().unwrap().value().as_str(), "20005");
        assert!(matches!(
            domain.conversation,
            Some(ConversationRef::Direct { .. })
        ));

        // 5. 戳一戳 -> Poke
        let poke = parse(
            r#"{"post_type":"notice","notice_type":"notify","sub_type":"poke","self_id":10000,"group_id":30001,"user_id":20001,"target_id":10000}"#,
        );
        let domain = crate::normalization::normalize_event(&bot, &poke, now).unwrap();
        assert_eq!(domain.notice(), Some(&NoticeKind::Poke));
        assert_eq!(domain.actor.as_ref().unwrap().value().as_str(), "20001");
        assert_eq!(domain.target.as_ref(), Some(&bot.account_id));

        // 6. 长尾通知 -> Custom
        let recall = parse(
            r#"{"post_type":"notice","notice_type":"group_recall","self_id":10000,"group_id":30001,"user_id":20002,"operator_id":20001,"message_id":777}"#,
        );
        let domain = crate::normalization::normalize_event(&bot, &recall, now).unwrap();
        assert!(matches!(
            domain.notice(),
            Some(NoticeKind::Custom { kind, .. }) if kind == "group_recall"
        ));
    }

    #[test]
    fn parses_media_segments_string_message_id_and_private_poke() {
        use nuono_app::platform::{UnifiedEvent, UnifiedSegment};

        let event = parse(
            r#"{
                "post_type":"message",
                "message_type":"group",
                "message_id":"msg-str-42",
                "self_id":10000,
                "group_id":30001,
                "user_id":20001,
                "sender":{"user_id":"20001","nickname":"测试员"},
                "message":[
                    {"type":"record","data":{"file":"voice.amr","url":"https://example.com/voice.amr"}},
                    {"type":"video","data":{"file":"clip.mp4","url":""}},
                    {"type":"file","data":{"file":"doc-id","url":"https://example.com/report.pdf","name":"report.pdf"}}
                ]
            }"#,
        );
        let UnifiedEvent::Message(msg) = event else {
            panic!("expected message event");
        };
        assert_eq!(msg.message_id, "msg-str-42");
        assert_eq!(msg.sender.user_id, "20001");
        assert!(matches!(
            &msg.segments[0],
            UnifiedSegment::Voice { url } if url == "https://example.com/voice.amr"
        ));
        assert!(matches!(
            &msg.segments[1],
            UnifiedSegment::Video { url } if url == "clip.mp4"
        ));
        assert!(matches!(
            &msg.segments[2],
            UnifiedSegment::File { url, name } if url == "https://example.com/report.pdf" && name == "report.pdf"
        ));
        assert!(OneBotAdapter.capabilities().send_video);

        // 私聊戳一戳（无 group_id）同样映射为 NoticeKind::Poke。
        let private_poke = parse(
            r#"{"post_type":"notice","notice_type":"notify","sub_type":"poke","self_id":10000,"user_id":20001,"target_id":10000}"#,
        );
        let UnifiedEvent::Notice(notice) = private_poke else {
            panic!("expected notice event");
        };
        assert_eq!(
            notice.kind,
            nuono_app::platform::normalization::NoticeKind::Poke
        );
        assert_eq!(notice.actor_id.as_deref(), Some("20001"));
        assert_eq!(notice.target_id.as_deref(), Some("10000"));
        assert!(notice.group_id.is_none());
    }

    #[test]
    fn parses_cq_code_string_messages_with_standard_unescaping() {
        use nuono_app::platform::UnifiedSegment;

        let parsed = segments(
            r#"{"post_type":"message","message_type":"group","message":"[CQ:reply,id=99]你好 &#91;世界&#93; &amp; [CQ:at,qq=12345] [CQ:image,file=a&#44;b.png] [CQ:face,id=178] [CQ:at,qq=all]"}"#,
        );
        assert!(matches!(
            &parsed[0],
            UnifiedSegment::Reply { message_id, .. } if message_id == "99"
        ));
        assert!(matches!(
            &parsed[1],
            UnifiedSegment::Text { text } if text == "你好 [世界] & "
        ));
        assert!(matches!(
            &parsed[2],
            UnifiedSegment::AtUser { user_id } if user_id == "12345"
        ));
        assert!(matches!(
            &parsed[4],
            UnifiedSegment::Image { url } if url == "a,b.png"
        ));
        assert!(matches!(&parsed[6], UnifiedSegment::Face { id: 178 }));
        assert!(matches!(&parsed[8], UnifiedSegment::AtAll));
    }

    #[test]
    fn builds_standard_request_actions_and_preserves_ban_recall_targets() {
        use nuono_app::platform::{Action, UnifiedEvent};
        use serde_json::json;

        let friend = OneBotAdapter.build_action(&Action::HandleRequest {
            request_type: "friend".into(),
            flag: "f-1".into(),
            approve: true,
            remark: Some("备注名".into()),
        });
        assert_eq!(
            friend,
            json!({
                "action": "set_friend_add_request",
                "params": { "flag": "f-1", "approve": true, "remark": "备注名" }
            })
        );

        let group_decline = OneBotAdapter.build_action(&Action::HandleRequest {
            request_type: "group.invite".into(),
            flag: "g-1".into(),
            approve: false,
            remark: Some("暂不接受".into()),
        });
        assert_eq!(
            group_decline,
            json!({
                "action": "set_group_add_request",
                "params": { "flag": "g-1", "sub_type": "invite", "approve": false, "reason": "暂不接受" }
            })
        );

        // 群禁言与撤回通知应同时保留操作者 actor_id 与目标成员 target_id。
        let ban = parse(
            r#"{"post_type":"notice","notice_type":"group_ban","sub_type":"ban","self_id":10000,"group_id":30001,"operator_id":20001,"user_id":20002,"duration":600}"#,
        );
        let UnifiedEvent::Notice(notice) = ban else {
            panic!("expected notice event");
        };
        assert_eq!(notice.actor_id.as_deref(), Some("20001"));
        assert_eq!(notice.target_id.as_deref(), Some("20002"));
    }
}
