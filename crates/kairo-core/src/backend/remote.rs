//! Local HTTP bridge to an external neural backend.
//!
//! This is intentionally std-only. It is meant for localhost development with
//! `tools/kairo_ai_server.py`, while the default build remains dependency-free.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use super::{Candidate, KanaKanjiBackend, Segment};

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);

pub struct RemoteBackend {
    endpoint: Endpoint,
    fallback: Option<Box<dyn KanaKanjiBackend>>,
    timeout: Duration,
}

impl RemoteBackend {
    pub fn new(url: impl AsRef<str>) -> Result<Self, String> {
        Ok(RemoteBackend {
            endpoint: Endpoint::parse(url.as_ref())?,
            fallback: None,
            timeout: DEFAULT_TIMEOUT,
        })
    }

    pub fn with_fallback(
        url: impl AsRef<str>,
        fallback: Box<dyn KanaKanjiBackend>,
    ) -> Result<Self, String> {
        Ok(RemoteBackend {
            endpoint: Endpoint::parse(url.as_ref())?,
            fallback: Some(fallback),
            timeout: DEFAULT_TIMEOUT,
        })
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    fn fallback(&self, segment: &Segment) -> Vec<Candidate> {
        self.fallback
            .as_ref()
            .map(|backend| backend.convert(segment))
            .unwrap_or_default()
    }
}

impl KanaKanjiBackend for RemoteBackend {
    fn convert(&self, segment: &Segment) -> Vec<Candidate> {
        match request_candidates(&self.endpoint, segment, self.timeout) {
            Ok(candidates) if !candidates.is_empty() => candidates,
            _ => self.fallback(segment),
        }
    }

    fn name(&self) -> &str {
        "remote"
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Endpoint {
    host: String,
    port: u16,
    path: String,
}

impl Endpoint {
    fn parse(url: &str) -> Result<Self, String> {
        let rest = url
            .strip_prefix("http://")
            .ok_or_else(|| "remote backend only supports http:// URLs".to_string())?;
        let (authority, path) = match rest.split_once('/') {
            Some((authority, path)) => (authority, format!("/{path}")),
            None => (rest, "/convert".to_string()),
        };
        if authority.is_empty() {
            return Err("remote backend URL is missing a host".to_string());
        }
        let (host, port) = match authority.rsplit_once(':') {
            Some((host, port)) => {
                let port = port
                    .parse::<u16>()
                    .map_err(|_| format!("invalid remote backend port: {port}"))?;
                (host.to_string(), port)
            }
            None => (authority.to_string(), 80),
        };
        if host.is_empty() {
            return Err("remote backend URL is missing a host".to_string());
        }
        Ok(Endpoint { host, port, path })
    }
}

fn request_candidates(
    endpoint: &Endpoint,
    segment: &Segment,
    timeout: Duration,
) -> Result<Vec<Candidate>, String> {
    let beam_width = if segment.is_explicit { 5 } else { 1 };
    let body = format!(
        r#"{{"text":"{}","left_context":"{}","beam_width":{}}}"#,
        escape_json_string(&segment.reading),
        escape_json_string(&segment.left_context),
        beam_width
    );
    let request = format!(
        "POST {} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        endpoint.path,
        endpoint.host,
        body.as_bytes().len(),
        body
    );

    let mut stream = TcpStream::connect((endpoint.host.as_str(), endpoint.port))
        .map_err(|e| format!("remote backend connect failed: {e}"))?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    stream
        .write_all(request.as_bytes())
        .map_err(|e| format!("remote backend request failed: {e}"))?;

    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .map_err(|e| format!("remote backend response failed: {e}"))?;
    let (headers, body) = response
        .split_once("\r\n\r\n")
        .ok_or_else(|| "remote backend returned a malformed HTTP response".to_string())?;
    if !headers.starts_with("HTTP/1.1 200") && !headers.starts_with("HTTP/1.0 200") {
        return Err("remote backend returned a non-200 response".to_string());
    }
    parse_candidates(body)
}

fn escape_json_string(input: &str) -> String {
    let mut out = String::new();
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn parse_candidates(body: &str) -> Result<Vec<Candidate>, String> {
    let mut candidates = Vec::new();
    let mut pos = 0;
    while let Some(text_key) = body[pos..].find("\"text\"") {
        pos += text_key + "\"text\"".len();
        pos = skip_ws_and_colon(body, pos)?;
        let (text, next) = parse_json_string(body, pos)?;
        pos = next;

        let score_key = body[pos..]
            .find("\"score\"")
            .ok_or_else(|| "candidate is missing score".to_string())?;
        pos += score_key + "\"score\"".len();
        pos = skip_ws_and_colon(body, pos)?;
        let (score, next) = parse_json_number(body, pos)?;
        pos = next;
        candidates.push(Candidate::new(text, score));
    }
    Ok(candidates)
}

fn skip_ws_and_colon(body: &str, mut pos: usize) -> Result<usize, String> {
    pos = skip_ws(body, pos);
    if body[pos..].starts_with(':') {
        Ok(skip_ws(body, pos + 1))
    } else {
        Err("expected ':' in remote backend JSON".to_string())
    }
}

fn skip_ws(body: &str, mut pos: usize) -> usize {
    while let Some(ch) = body[pos..].chars().next() {
        if !ch.is_whitespace() {
            break;
        }
        pos += ch.len_utf8();
    }
    pos
}

fn parse_json_string(body: &str, mut pos: usize) -> Result<(String, usize), String> {
    if !body[pos..].starts_with('"') {
        return Err("expected JSON string".to_string());
    }
    pos += 1;
    let mut out = String::new();
    while let Some(ch) = body[pos..].chars().next() {
        pos += ch.len_utf8();
        match ch {
            '"' => return Ok((out, pos)),
            '\\' => {
                let escaped = body[pos..]
                    .chars()
                    .next()
                    .ok_or_else(|| "unterminated JSON escape".to_string())?;
                pos += escaped.len_utf8();
                match escaped {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    'b' => out.push('\u{0008}'),
                    'f' => out.push('\u{000c}'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'u' => {
                        let end = pos + 4;
                        let hex = body
                            .get(pos..end)
                            .ok_or_else(|| "short JSON unicode escape".to_string())?;
                        let value = u16::from_str_radix(hex, 16)
                            .map_err(|_| "invalid JSON unicode escape".to_string())?;
                        let ch = char::from_u32(value as u32)
                            .ok_or_else(|| "invalid JSON unicode scalar".to_string())?;
                        out.push(ch);
                        pos = end;
                    }
                    _ => return Err("invalid JSON escape".to_string()),
                }
            }
            _ => out.push(ch),
        }
    }
    Err("unterminated JSON string".to_string())
}

fn parse_json_number(body: &str, pos: usize) -> Result<(f32, usize), String> {
    let mut end = pos;
    while let Some(ch) = body[end..].chars().next() {
        if !(ch.is_ascii_digit() || matches!(ch, '-' | '+' | '.' | 'e' | 'E')) {
            break;
        }
        end += ch.len_utf8();
    }
    if end == pos {
        return Err("expected JSON number".to_string());
    }
    let score = body[pos..end]
        .parse::<f32>()
        .map_err(|_| "invalid JSON number".to_string())?;
    Ok((score, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_endpoint_with_default_path() {
        assert_eq!(
            Endpoint::parse("http://127.0.0.1:8765").unwrap(),
            Endpoint {
                host: "127.0.0.1".to_string(),
                port: 8765,
                path: "/convert".to_string(),
            }
        );
    }

    #[test]
    fn parses_candidates() {
        let candidates = parse_candidates(
            r#"{"candidates":[{"text":"吾輩は猫である。","score":0.9962},{"text":"a\"b","score":0.1}]}"#,
        )
        .unwrap();
        assert_eq!(candidates[0], Candidate::new("吾輩は猫である。", 0.9962));
        assert_eq!(candidates[1], Candidate::new("a\"b", 0.1));
    }

    #[test]
    fn escapes_request_text() {
        assert_eq!(escape_json_string("a\"b\\c\n"), "a\\\"b\\\\c\\n");
    }
}
