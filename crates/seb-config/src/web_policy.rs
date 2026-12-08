use crate::{SebConfig, UrlFilterRule};
use serde::{Deserialize, Serialize};
use url::Url;

/// Ajustes mínimos que se comparten con el proceso web de WebKit.
#[derive(Deserialize, Serialize)]
pub struct WebPolicy {
    pub exam_origin: Option<String>,
    pub config_key: String,
    pub send_config_key: bool,
    pub content_rules: Option<Vec<UrlFilterRule>>,
}

impl WebPolicy {
    pub fn from_config(config: &SebConfig) -> Self {
        let exam_origin = Url::parse(&config.start_url)
            .ok()
            .filter(|url| matches!(url.scheme(), "http" | "https"))
            .map(|url| url.origin().ascii_serialization());

        Self {
            exam_origin,
            config_key: config.config_key.clone(),
            send_config_key: config.send_config_key,
            content_rules: (config.enable_url_filter && config.enable_content_filter)
                .then(|| config.url_filter_rules.clone()),
        }
    }
}
