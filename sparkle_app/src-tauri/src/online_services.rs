//! Opcjonalne, jawne usługi online Lightning V11:
//! - Wyszukiwanie w internecie (`internet_search`: Wikipedia PL + DuckDuckGo Instant Answer)
//! - Goście AI (`cognitive_guest`: Google Gemini, OpenAI GPT, Anthropic Claude, DeepSeek, Ollama)
//!
//! Wszystkie wywołania wymagają jawnego trybu Online (L2) oraz zgody użytkownika na dany łącznik.
//! Klucze API przekazywane są do `curl` wyłącznie przez stdin (`-K -`), nigdy w argumentach procesu.

use serde::{Deserialize, Serialize};
use std::io::Write;
use std::process::{Command, Stdio};

const MAX_CURL_RESPONSE_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSearchItem {
    pub title: String,
    pub snippet: String,
    pub url: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuestModelInfo {
    pub id: String,
    pub provider: String,
    pub display_name: String,
    pub model_id: String,
    pub requires_api_key: bool,
    pub has_api_key: bool,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuestReply {
    pub provider: String,
    pub display_name: String,
    pub model_id: String,
    pub reply: String,
}

pub struct GuestModelSpec {
    pub id: &'static str,
    pub provider: &'static str,
    pub display_name: &'static str,
    pub model_id: &'static str,
    pub requires_api_key: bool,
    pub description: &'static str,
}

pub const GUEST_MODEL_CATALOG: &[GuestModelSpec] = &[
    GuestModelSpec {
        id: "gemini",
        provider: "gemini",
        display_name: "Google Gemini 2.5 Flash",
        model_id: "gemini-2.5-flash",
        requires_api_key: true,
        description: "Szybki model Google Gemini (wymaga klucza Gemini API).",
    },
    GuestModelSpec {
        id: "openai",
        provider: "openai",
        display_name: "OpenAI GPT-4o mini",
        model_id: "gpt-4o-mini",
        requires_api_key: true,
        description: "Model OpenAI ChatGPT API (wymaga klucza OpenAI API).",
    },
    GuestModelSpec {
        id: "claude",
        provider: "claude",
        display_name: "Anthropic Claude Sonnet 4",
        model_id: "claude-sonnet-4-20250514",
        requires_api_key: true,
        description: "Model Anthropic Claude (wymaga klucza Anthropic API).",
    },
    GuestModelSpec {
        id: "deepseek",
        provider: "deepseek",
        display_name: "DeepSeek Chat",
        model_id: "deepseek-chat",
        requires_api_key: true,
        description: "Model DeepSeek (wymaga klucza DeepSeek API).",
    },
    GuestModelSpec {
        id: "ollama",
        provider: "ollama",
        display_name: "Ollama (Lokalny serwer — bez klucza)",
        model_id: "qwen2.5:7b",
        requires_api_key: false,
        description: "Lokalna Ollama pod http://127.0.0.1:11434 (nie wymaga klucza API).",
    },
];

pub fn find_guest_spec(provider: &str) -> Option<&'static GuestModelSpec> {
    GUEST_MODEL_CATALOG.iter().find(|spec| spec.id == provider)
}

fn curl_binary() -> &'static str {
    if cfg!(windows) {
        "curl.exe"
    } else {
        "curl"
    }
}

fn curl_quote(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

fn curl_args(timeout_secs: u64) -> Vec<String> {
    vec![
        "--silent".into(),
        "--show-error".into(),
        "--fail".into(),
        "--max-filesize".into(),
        MAX_CURL_RESPONSE_BYTES.to_string(),
        "--max-time".into(),
        timeout_secs.to_string(),
        "--config".into(),
        "-".into(),
    ]
}

fn run_curl_config(config_lines: &[String], timeout_secs: u64) -> Result<String, String> {
    let mut cmd = Command::new(curl_binary());
    cmd.args(curl_args(timeout_secs))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Nie można uruchomić klienta HTTP (curl): {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        let payload = config_lines.join("\n");
        stdin
            .write_all(payload.as_bytes())
            .map_err(|e| format!("Błąd przekazywania konfiguracji HTTP: {e}"))?;
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("Błąd oczekiwania na odpowiedź sieciową: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Błąd połączenia sieciowego: {}", stderr.trim()));
    }

    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

pub fn url_encode(input: &str) -> String {
    let mut out = String::new();
    for b in input.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            b' ' => out.push('+'),
            byte => out.push_str(&format!("%{:02X}", byte)),
        }
    }
    out
}

fn strip_html_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&quot;", "\"")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&#039;", "'")
}

pub fn parse_wikipedia_results(body: &str) -> Vec<WebSearchItem> {
    let Ok(json) = serde_json::from_str::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let Some(items) = json
        .get("query")
        .and_then(|q| q.get("search"))
        .and_then(|s| s.as_array())
    else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let title = item.get("title")?.as_str()?.trim().to_string();
            let snippet = strip_html_tags(item.get("snippet")?.as_str().unwrap_or(""));
            let url = format!(
                "https://pl.wikipedia.org/wiki/{}",
                url_encode(&title.replace(' ', "_"))
            );
            Some(WebSearchItem {
                title,
                snippet,
                url,
                source: "Wikipedia PL".to_string(),
            })
        })
        .collect()
}

pub fn parse_duckduckgo_results(body: &str) -> Vec<WebSearchItem> {
    let Ok(json) = serde_json::from_str::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let mut results = Vec::new();
    if let Some(abstract_text) = json
        .get("AbstractText")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let heading = json
            .get("Heading")
            .and_then(|v| v.as_str())
            .unwrap_or("DuckDuckGo")
            .to_string();
        let url = json
            .get("AbstractURL")
            .and_then(|v| v.as_str())
            .unwrap_or("https://duckduckgo.com")
            .to_string();
        results.push(WebSearchItem {
            title: heading,
            snippet: abstract_text.to_string(),
            url,
            source: "DuckDuckGo".to_string(),
        });
    }
    if let Some(topics) = json.get("RelatedTopics").and_then(|v| v.as_array()) {
        for topic in topics.iter().take(3) {
            if let (Some(text), Some(url)) = (
                topic.get("Text").and_then(|v| v.as_str()),
                topic.get("FirstURL").and_then(|v| v.as_str()),
            ) {
                results.push(WebSearchItem {
                    title: text.chars().take(72).collect(),
                    snippet: text.to_string(),
                    url: url.to_string(),
                    source: "DuckDuckGo".to_string(),
                });
            }
        }
    }
    results
}

/// Wykonuje bezpieczne wyszukiwanie w internecie (Wikipedia PL + DuckDuckGo).
pub fn search_web_online(query: &str) -> Result<Vec<WebSearchItem>, String> {
    let trimmed = query.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 300 {
        return Err("Zapytanie wyszukiwania musi mieć od 1 do 300 znaków.".into());
    }
    let encoded = url_encode(trimmed);
    let mut all_results = Vec::new();

    let wiki_url = format!(
        "https://pl.wikipedia.org/w/api.php?action=query&list=search&srlimit=4&utf8=1&format=json&srsearch={}",
        encoded
    );
    let wiki_cfg = vec![
        format!("url = {}", curl_quote(&wiki_url)),
        format!("user-agent = {}", curl_quote("Lightning-V11/1.0")),
    ];
    if let Ok(body) = run_curl_config(&wiki_cfg, 12) {
        all_results.extend(parse_wikipedia_results(&body));
    }

    let ddg_url = format!(
        "https://api.duckduckgo.com/?q={}&format=json&no_html=1&skip_disambig=1",
        encoded
    );
    let ddg_cfg = vec![
        format!("url = {}", curl_quote(&ddg_url)),
        format!("user-agent = {}", curl_quote("Lightning-V11/1.0")),
    ];
    if let Ok(body) = run_curl_config(&ddg_cfg, 12) {
        all_results.extend(parse_duckduckgo_results(&body));
    }

    if all_results.is_empty() {
        return Err(
            "Brak wyników wyszukiwania lub brak dostępu do internetu (sprawdź połączenie sieciowe)."
                .into(),
        );
    }
    Ok(all_results)
}

pub fn extract_guest_reply(provider: &str, body: &str) -> Result<String, String> {
    let json: serde_json::Value = serde_json::from_str(body)
        .map_err(|e| format!("Nieprawidłowa odpowiedź JSON od dostawcy {provider}: {e}"))?;

    if let Some(err) = json.get("error") {
        let msg = err
            .get("message")
            .and_then(|m| m.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| err.to_string());
        return Err(format!("Błąd API ({provider}): {msg}"));
    }

    let extracted = match provider {
        "gemini" => json
            .get("candidates")
            .and_then(|c| c.get(0))
            .and_then(|c| c.get("content"))
            .and_then(|c| c.get("parts"))
            .and_then(|p| p.get(0))
            .and_then(|p| p.get("text"))
            .and_then(|t| t.as_str()),
        "claude" => json
            .get("content")
            .and_then(|c| c.get(0))
            .and_then(|c| c.get("text"))
            .and_then(|t| t.as_str()),
        "ollama" => json
            .get("message")
            .and_then(|m| m.get("content"))
            .and_then(|t| t.as_str()),
        _ => json
            .get("choices")
            .and_then(|c| c.get(0))
            .and_then(|c| c.get("message"))
            .and_then(|m| m.get("content"))
            .and_then(|t| t.as_str()),
    };

    extracted
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("Dostawca {provider} zwrócił pustą odpowiedź."))
}

/// Wysyła zapytanie do wybranego Gościa AI (Gemini, OpenAI, Claude, DeepSeek lub Ollama).
pub fn query_guest_model(
    spec: &GuestModelSpec,
    api_key: Option<&str>,
    prompt: &str,
    conversation_context: Option<&str>,
) -> Result<GuestReply, String> {
    let trimmed = prompt.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 4000 {
        return Err("Zapytanie do Gościa musi mieć od 1 do 4000 znaków.".into());
    }

    let full_user_message = match conversation_context
        .map(str::trim)
        .filter(|c| !c.is_empty())
    {
        Some(ctx) => format!(
            "Kontekst rozmowy z Lightning:\n{}\n\nPytanie do Ciebie:\n{}",
            ctx, trimmed
        ),
        None => trimmed.to_string(),
    };

    let system_msg = "Jesteś zaproszonym Gościem AI w dyskusji obok Lightning. Odpowiadaj konkretnie, życzliwie i poprawnie po polsku.";

    let mut cfg = vec![format!(
        "header = {}",
        curl_quote("Content-Type: application/json")
    )];

    let body_json = match spec.provider {
        "gemini" => {
            let key = api_key
                .filter(|k| !k.trim().is_empty())
                .ok_or("Brak zapisanego klucza API dla Google Gemini.")?;
            let url = format!(
                "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent",
                spec.model_id
            );
            cfg.push(format!("url = {}", curl_quote(&url)));
            cfg.push(format!(
                "header = {}",
                curl_quote(&format!("x-goog-api-key: {}", key.trim()))
            ));
            serde_json::json!({
                "systemInstruction": { "parts": [{ "text": system_msg }] },
                "contents": [{ "role": "user", "parts": [{ "text": full_user_message }] }]
            })
        }
        "openai" => {
            let key = api_key
                .filter(|k| !k.trim().is_empty())
                .ok_or("Brak zapisanego klucza API dla OpenAI.")?;
            cfg.push(format!(
                "url = {}",
                curl_quote("https://api.openai.com/v1/chat/completions")
            ));
            cfg.push(format!(
                "header = {}",
                curl_quote(&format!("Authorization: Bearer {}", key.trim()))
            ));
            serde_json::json!({
                "model": spec.model_id,
                "messages": [
                    { "role": "system", "content": system_msg },
                    { "role": "user", "content": full_user_message }
                ]
            })
        }
        "claude" => {
            let key = api_key
                .filter(|k| !k.trim().is_empty())
                .ok_or("Brak zapisanego klucza API dla Anthropic Claude.")?;
            cfg.push(format!(
                "url = {}",
                curl_quote("https://api.anthropic.com/v1/messages")
            ));
            cfg.push(format!(
                "header = {}",
                curl_quote(&format!("x-api-key: {}", key.trim()))
            ));
            cfg.push(format!(
                "header = {}",
                curl_quote("anthropic-version: 2023-06-01")
            ));
            serde_json::json!({
                "model": spec.model_id,
                "max_tokens": 768,
                "system": system_msg,
                "messages": [{ "role": "user", "content": full_user_message }]
            })
        }
        "deepseek" => {
            let key = api_key
                .filter(|k| !k.trim().is_empty())
                .ok_or("Brak zapisanego klucza API dla DeepSeek.")?;
            cfg.push(format!(
                "url = {}",
                curl_quote("https://api.deepseek.com/chat/completions")
            ));
            cfg.push(format!(
                "header = {}",
                curl_quote(&format!("Authorization: Bearer {}", key.trim()))
            ));
            serde_json::json!({
                "model": spec.model_id,
                "messages": [
                    { "role": "system", "content": system_msg },
                    { "role": "user", "content": full_user_message }
                ]
            })
        }
        "ollama" => {
            cfg.push(format!(
                "url = {}",
                curl_quote("http://127.0.0.1:11434/api/chat")
            ));
            serde_json::json!({
                "model": spec.model_id,
                "stream": false,
                "messages": [
                    { "role": "system", "content": system_msg },
                    { "role": "user", "content": full_user_message }
                ]
            })
        }
        other => return Err(format!("Nieobsługiwany dostawca Gościa: {other}")),
    };

    let serialized_body =
        serde_json::to_string(&body_json).map_err(|e| format!("Błąd serializacji żądania: {e}"))?;
    cfg.push(format!("data-raw = {}", curl_quote(&serialized_body)));

    let raw_response = run_curl_config(&cfg, 30)?;
    let reply = extract_guest_reply(spec.provider, &raw_response)?;

    Ok(GuestReply {
        provider: spec.provider.to_string(),
        display_name: spec.display_name.to_string(),
        model_id: spec.model_id.to_string(),
        reply,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curl_transport_rejects_redirects_and_bounds_responses() {
        let args = curl_args(30);
        let expected_limit = MAX_CURL_RESPONSE_BYTES.to_string();
        assert!(!args.iter().any(|arg| arg == "--location"));
        assert_eq!(
            args.windows(2)
                .find(|pair| pair[0] == "--max-filesize")
                .and_then(|pair| pair.get(1))
                .map(String::as_str),
            Some(expected_limit.as_str())
        );
        assert_eq!(args.last().map(String::as_str), Some("-"));
    }

    #[test]
    fn parses_wikipedia_and_duckduckgo_payloads() {
        let wiki = r#"{"query":{"search":[{"title":"Rust","snippet":"<span class=\"searchmatch\">Rust</span> to język programowania."}]}}"#;
        let wiki_items = parse_wikipedia_results(wiki);
        assert_eq!(wiki_items.len(), 1);
        assert_eq!(wiki_items[0].title, "Rust");
        assert_eq!(wiki_items[0].snippet, "Rust to język programowania.");

        let ddg = r#"{"Heading":"Lightning","AbstractText":"Szybki asystent offline.","AbstractURL":"https://example.com"}"#;
        let ddg_items = parse_duckduckgo_results(ddg);
        assert_eq!(ddg_items.len(), 1);
        assert_eq!(ddg_items[0].title, "Lightning");
    }

    #[test]
    fn extracts_replies_from_all_guest_providers() {
        let gemini = r#"{"candidates":[{"content":{"parts":[{"text":"Cześć z Gemini!"}]}}]}"#;
        assert_eq!(
            extract_guest_reply("gemini", gemini).unwrap(),
            "Cześć z Gemini!"
        );

        let openai = r#"{"choices":[{"message":{"content":"Cześć z OpenAI!"}}]}"#;
        assert_eq!(
            extract_guest_reply("openai", openai).unwrap(),
            "Cześć z OpenAI!"
        );

        let claude = r#"{"content":[{"type":"text","text":"Cześć z Claude!"}]}"#;
        assert_eq!(
            extract_guest_reply("claude", claude).unwrap(),
            "Cześć z Claude!"
        );

        let ollama = r#"{"message":{"content":"Cześć z Ollamy!"}}"#;
        assert_eq!(
            extract_guest_reply("ollama", ollama).unwrap(),
            "Cześć z Ollamy!"
        );
    }
}
