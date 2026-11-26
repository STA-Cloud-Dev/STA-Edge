use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth: String,
    pub key_id: Option<String>,
    pub caddyfile: String,
    pub service: String,
    pub description: String,
    pub tags: String,
    pub enabled: bool,
    pub timeout: u32,
    pub updated_at: String,
}

#[derive(Default, Deserialize, Serialize, Zeroize, ZeroizeOnDrop)]
#[serde(rename_all = "camelCase")]
pub struct Credentials {
    pub password: String,
    pub private_key: String,
    pub passphrase: String,
    #[serde(default)]
    pub sudo_password: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct HostKeyPrompt {
    pub node_id: String,
    pub host: String,
    pub port: u16,
    pub fingerprint: String,
    pub previous: Option<String>,
}

#[derive(Serialize, thiserror::Error, Debug)]
#[error("{message}")]
#[serde(rename_all = "camelCase")]
pub struct AppError {
    pub message: String,
    pub code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host_key: Option<serde_json::Value>,
}
impl AppError {
    pub fn coded(code: &str, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            code: code.into(),
            host_key: None,
        }
    }
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            code: "ERROR".into(),
            host_key: None,
        }
    }
}
impl From<anyhow::Error> for AppError {
    fn from(e: anyhow::Error) -> Self {
        Self::new(e.to_string())
    }
}
impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        Self::new(e.to_string())
    }
}
pub type Result<T> = std::result::Result<T, AppError>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyInfo {
    pub id: String,
    pub name: String,
    pub fingerprint: String,
    pub public_key: String,
    pub algorithm: String,
    pub created_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub id: String,
    pub node_name: String,
    pub action: String,
    pub level: String,
    pub message: String,
    pub created_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub node_id: String,
    pub checked_at: String,
    pub sections: std::collections::BTreeMap<String, String>,
}
