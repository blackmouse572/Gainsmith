//! The Member's AI Connection (ADR 0001), shared by the Onboarding step and Settings.

pub mod check;
pub mod jev_key;
pub mod key;
pub mod models;

use serde::Serialize;

use crate::ai::{AiClient, CatalogueModel};
use crate::models::{AiConnection, ConnectionSummary};

/// What the Connect your AI and AI providers pages show. Never the key itself.
#[derive(Serialize)]
pub struct ConnectionPage {
    pub connection: Option<ConnectionSummary>,
    pub models: Vec<CatalogueModel>,
    pub catalogue_error: Option<String>,
}

impl ConnectionPage {
    pub async fn for_member(member_id: i64, ai: &dyn AiClient) -> laravel::Result<Self> {
        let Some(connection) = AiConnection::of(member_id).await? else {
            return Ok(Self {
                connection: None,
                models: Vec::new(),
                catalogue_error: None,
            });
        };

        let (models, catalogue_error) = match ai.catalogue(&connection.credentials()).await {
            Ok(models) => (models, None),
            Err(error) => (Vec::new(), Some(error.to_string())),
        };

        Ok(Self {
            connection: Some(connection.summary()),
            models,
            catalogue_error,
        })
    }
}
