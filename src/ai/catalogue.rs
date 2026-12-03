use serde::Serialize;

use super::{JEV, Provider, Usage};

/// A model a provider offers. Prices are US dollars per 1M tokens, when the provider publishes them.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CatalogueModel {
    pub id: String,
    pub name: String,
    pub input_price: Option<f64>,
    pub output_price: Option<f64>,
    pub sees_photos: bool,
    pub uses_tools: bool,
    /// Answers only fixed-choice questions, like Jev, so it can't be the main model.
    pub decides_only: bool,
}

impl CatalogueModel {
    pub fn new(id: &str, name: &str) -> Self {
        Self {
            id: id.to_owned(),
            name: name.to_owned(),
            input_price: None,
            output_price: None,
            sees_photos: false,
            uses_tools: false,
            decides_only: false,
        }
    }

    pub fn priced(mut self, input: f64, output: f64) -> Self {
        self.input_price = Some(input);
        self.output_price = Some(output);
        self
    }

    pub fn sees_photos(mut self) -> Self {
        self.sees_photos = true;
        self
    }

    pub fn uses_tools(mut self) -> Self {
        self.uses_tools = true;
        self
    }

    pub fn decides_only(mut self) -> Self {
        self.decides_only = true;
        self
    }

    /// The main model reads meal photos and Training Plans and calls tools (ADR 0001).
    pub fn can_be_main(&self) -> bool {
        self.sees_photos && self.uses_tools && !self.decides_only
    }

    /// What a call cost at this model's published prices, unless the provider already said.
    pub fn cost_of(&self, usage: &Usage) -> Option<f64> {
        usage.cost.or_else(|| {
            let per_token = |tokens: u64, price: Option<f64>| price.map(|price| tokens as f64 * price / 1e6);
            Some(per_token(usage.input_tokens, self.input_price)? + per_token(usage.output_tokens, self.output_price)?)
        })
    }

    pub fn jev() -> Self {
        Self::new(JEV, "Jev").decides_only()
    }
}

/// Main models we pre-select, strongest first, when the catalogue has them.
const PREFERRED_MAIN: [&str; 4] = [
    "anthropic/claude-sonnet-4.5",
    "google/gemini-2.5-flash",
    "openai/gpt-5-mini",
    "deepseek-flash",
];

/// The decision and main models a new connection starts with.
pub fn default_models(provider: Provider, catalogue: &[CatalogueModel]) -> (Option<String>, Option<String>) {
    let main = PREFERRED_MAIN
        .iter()
        .find_map(|id| catalogue.iter().find(|model| model.id == *id && model.can_be_main()))
        .or_else(|| catalogue.iter().find(|model| model.can_be_main()))
        .map(|model| model.id.clone());

    let decision = match provider {
        Provider::OpenRouter => catalogue
            .iter()
            .find(|model| model.id == JEV)
            .map(|model| model.id.clone()),
        Provider::DeepSeek => None,
    }
    // Without Jev the main model makes the decisions too (ADR 0002).
    .or_else(|| main.clone());

    (decision, main)
}
