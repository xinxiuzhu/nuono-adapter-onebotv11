use nuono_adapter::{
    AdapterDescriptor, AdapterHost, AdapterInstanceConfig, AdapterProvider, AdapterRuntime,
    BotIdentity, DomainEvent, DomainModelError, PlatformAdapter, UnifiedEvent,
};
use nuono_app::platform::normalization::{DateTime, Utc};
use nuono_error::{NuonoError, Result};
use std::sync::Arc;

struct OneBotProvider;
pub fn nuono_create_adapter() -> Arc<dyn AdapterProvider> {
    Arc::new(OneBotProvider)
}

#[async_trait::async_trait]
impl AdapterProvider for OneBotProvider {
    fn descriptor(&self) -> AdapterDescriptor {
        AdapterDescriptor {
            id: "onebotv11".into(),
            platform: "onebot".into(),
            display_name: "OneBot v11".into(),
            description: "OneBot v11 反向 WebSocket 协议适配器".into(),
            supports_multiple_instances: true,
            fields: vec![],
            secret_fields: vec![],
        }
    }
    fn supports_instances(&self) -> bool {
        false
    }
    fn legacy_codec(&self) -> Option<Arc<dyn PlatformAdapter>> {
        Some(Arc::new(crate::OneBotAdapter))
    }
    fn avatar_source(
        &self,
        request: &nuono_app::media::UserAvatarRequest,
    ) -> Result<Option<String>> {
        crate::avatar::user_avatar_source(request)
    }
    fn normalize(
        &self,
        bot: &BotIdentity,
        event: &UnifiedEvent,
        received_at: DateTime<Utc>,
    ) -> std::result::Result<DomainEvent, DomainModelError> {
        crate::normalization::normalize_event(bot, event, received_at)
    }
    async fn create(
        &self,
        _: AdapterInstanceConfig,
        _: Arc<dyn AdapterHost>,
    ) -> Result<Arc<dyn AdapterRuntime>> {
        Err(NuonoError::Validation(
            "OneBot 客户端通过反向 WebSocket 接入，无需创建托管实例".into(),
        ))
    }
}
