//! Local HTTP bridge to an external neural backend.
//!
//! Gated behind `--features remote`. Uses [`ureq`] for HTTP and [`serde_json`]
//! for JSON, replacing the previous hand-written parser.
//!
//! Meant for localhost development with `tools/kairo_ai_server.py`.

use std::time::Duration;

use serde::Deserialize;
use ureq::Agent;

use super::{Candidate, KanaKanjiBackend, Segment};

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);

pub struct RemoteBackend {
    url: String,
    agent: Agent,
    fallback: Option<Box<dyn KanaKanjiBackend>>,
}

impl RemoteBackend {
    pub fn new(url: impl AsRef<str>) -> Result<Self, String> {
        let url = url.as_ref().to_string();
        if !url.starts_with("http://") {
            return Err("remote backend only supports http:// URLs".to_string());
        }
        Ok(RemoteBackend {
            url,
            agent: make_agent(DEFAULT_TIMEOUT),
            fallback: None,
        })
    }

    pub fn with_fallback(
        url: impl AsRef<str>,
        fallback: Box<dyn KanaKanjiBackend>,
    ) -> Result<Self, String> {
        let url = url.as_ref().to_string();
        if !url.starts_with("http://") {
            return Err("remote backend only supports http:// URLs".to_string());
        }
        Ok(RemoteBackend {
            url,
            agent: make_agent(DEFAULT_TIMEOUT),
            fallback: Some(fallback),
        })
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.agent = make_agent(timeout);
        self
    }

    fn fallback(&self, segment: &Segment) -> Vec<Candidate> {
        self.fallback
            .as_ref()
            .map(|backend| backend.convert(segment))
            .unwrap_or_default()
    }
}

fn make_agent(timeout: Duration) -> Agent {
    Agent::config_builder()
        .timeout_global(Some(timeout))
        .build()
        .into()
}

impl KanaKanjiBackend for RemoteBackend {
    fn convert(&self, segment: &Segment) -> Vec<Candidate> {
        match request_candidates(&self.agent, &self.url, segment) {
            Ok(candidates) if !candidates.is_empty() => candidates,
            _ => self.fallback(segment),
        }
    }

    fn name(&self) -> &str {
        "remote"
    }
}

/// JSON request body sent to the AI server.
#[derive(serde::Serialize)]
struct ConvertRequest<'a> {
    text: &'a str,
    left_context: &'a str,
    beam_width: u32,
}

/// JSON response envelope from the AI server.
#[derive(Deserialize)]
struct ConvertResponse {
    #[serde(default)]
    candidates: Vec<Candidate>,
}

fn request_candidates(
    agent: &Agent,
    url: &str,
    segment: &Segment,
) -> Result<Vec<Candidate>, String> {
    let beam_width = if segment.is_explicit { 5 } else { 1 };
    let body = ConvertRequest {
        text: &segment.reading,
        left_context: &segment.left_context,
        beam_width,
    };

    let mut response = agent
        .post(url)
        .send_json(&body)
        .map_err(|e| format!("remote backend request failed: {e}"))?;

    let envelope: ConvertResponse = response
        .body_mut()
        .read_json()
        .map_err(|e| format!("remote backend response parse failed: {e}"))?;

    Ok(envelope.candidates)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_http_url() {
        assert!(RemoteBackend::new("https://example.com").is_err());
        assert!(RemoteBackend::new("ftp://example.com").is_err());
    }

    #[test]
    fn accepts_http_url() {
        assert!(RemoteBackend::new("http://127.0.0.1:8765/convert").is_ok());
    }

    #[test]
    fn deserializes_response() {
        let json = r#"{"candidates":[{"text":"吾輩は猫である。","score":0.9962},{"text":"a\"b","score":0.1}]}"#;
        let envelope: ConvertResponse = serde_json::from_str(json).unwrap();
        assert_eq!(envelope.candidates[0], Candidate::new("吾輩は猫である。", 0.9962));
        assert_eq!(envelope.candidates[1].text, "a\"b");
    }

    #[test]
    fn deserializes_empty_candidates() {
        let json = r#"{"candidates":[]}"#;
        let envelope: ConvertResponse = serde_json::from_str(json).unwrap();
        assert!(envelope.candidates.is_empty());
    }

    #[test]
    fn deserializes_missing_candidates_field() {
        let json = r#"{"error":"something"}"#;
        let envelope: ConvertResponse = serde_json::from_str(json).unwrap();
        assert!(envelope.candidates.is_empty());
    }
}
