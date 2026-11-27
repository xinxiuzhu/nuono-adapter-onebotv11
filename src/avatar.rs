//! OneBot v11 的 QQ 用户头像地址解析（由适配器生成头像 URL，再交由宿主统一安全下载）。
use nuono_app::{
    media::UserAvatarRequest,
    platform::normalization::{IdentityScheme, Platform},
};
use nuono_error::{NuonoError, Result};

/// 兼容传统 QQ 公共头像接口：OneBot v11 标准未定义获取用户头像的 action，
/// 此处仅接受纯数字 QQ 号，绝不把群号或 QQ 官方机器人 OpenID 拼进头像 URL。
pub fn user_avatar_source(request: &UserAvatarRequest) -> Result<Option<String>> {
    request.validate()?;
    if request.identity.platform() != &Platform::OneBot
        || !matches!(
            request.identity.scheme(),
            IdentityScheme::Native | IdentityScheme::Numeric
        )
    {
        return Ok(None);
    }
    if request.identity.namespace().is_some()
        || !request
            .identity
            .value()
            .as_str()
            .bytes()
            .all(|byte| byte.is_ascii_digit())
        || request
            .identity
            .value()
            .as_str()
            .parse::<u64>()
            .ok()
            .is_none_or(|id| id == 0)
    {
        return Err(NuonoError::Validation(
            "OneBot 头像需要无命名空间的原生 QQ 用户 ID".into(),
        ));
    }
    // 传统 QQ 头像 CDN 仅支持固定的离散尺寸档位（如 100、640），不支持任意像素值。
    let size = if request.size <= 100 { 100 } else { 640 };
    Ok(Some(format!(
        "https://q1.qlogo.cn/g?b=qq&nk={}&s={size}",
        request.identity.value()
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use nuono_app::platform::{
        PlatformAdapter,
        normalization::{BotIdentity, IdentityKind, Utc, identity},
    };

    #[test]
    fn only_native_user_identity_builds_the_legacy_avatar_source() {
        let mut request = UserAvatarRequest {
            identity: identity(
                Platform::OneBot,
                IdentityKind::User,
                IdentityScheme::Numeric,
                "123456789".into(),
                None,
            )
            .unwrap(),
            size: 256,
            max_bytes: 1024,
            source_hint: Some("https://untrusted.invalid/arbitrary".into()),
        };
        assert_eq!(
            user_avatar_source(&request).unwrap().as_deref(),
            Some("https://q1.qlogo.cn/g?b=qq&nk=123456789&s=640")
        );
        request.size = 64;
        assert!(
            user_avatar_source(&request)
                .unwrap()
                .unwrap()
                .ends_with("s=100")
        );
        request.identity = identity(
            Platform::OneBot,
            IdentityKind::Group,
            IdentityScheme::Numeric,
            "123456789".into(),
            None,
        )
        .unwrap();
        assert!(user_avatar_source(&request).is_err());
        request.identity = identity(
            Platform::QqOfficial,
            IdentityKind::User,
            IdentityScheme::OpenId,
            "openid".into(),
            Some("app/groups/group".into()),
        )
        .unwrap();
        assert!(user_avatar_source(&request).unwrap().is_none());
    }

    #[test]
    fn normalized_private_and_group_actors_resolve_the_senders_avatar() {
        let bot = BotIdentity::new(
            "onebot-instance",
            identity(
                Platform::OneBot,
                IdentityKind::Bot,
                IdentityScheme::Native,
                "999999999".into(),
                None,
            )
            .unwrap(),
            None,
        )
        .unwrap();
        for message_type in ["private", "group"] {
            let incoming = crate::OneBotAdapter
                .parse_incoming(
                    &serde_json::json!({
                        "post_type": "message",
                        "message_type": message_type,
                        "self_id": 999999999,
                        "user_id": 123456789,
                        "group_id": 777777777,
                        "message_id": 42,
                        "sender": {"user_id": "123456789", "nickname": "sender"},
                        "message": [
                            {"type": "text", "data": {"text": "你好"}},
                            {"type": "at", "data": {"qq": "888888888"}}
                        ]
                    })
                    .to_string(),
                )
                .unwrap();
            let event = crate::normalization::normalize_event(&bot, &incoming, Utc::now()).unwrap();
            let actor = event.actor.unwrap();
            assert_eq!(actor.scheme(), &IdentityScheme::Native);
            let request = UserAvatarRequest {
                identity: actor,
                size: 256,
                max_bytes: 1024,
                source_hint: None,
            };
            assert_eq!(
                user_avatar_source(&request).unwrap().as_deref(),
                Some("https://q1.qlogo.cn/g?b=qq&nk=123456789&s=640")
            );
        }
    }
}
