//! Reads the events Claude Code prints while it works, one JSON object a line.

use std::collections::HashMap;

use serde_json::Value;

use super::{Problem, Progress, Reply, WebPage};

/// Failed attempts to reach Claude before we tell the learner. Claude Code itself
/// keeps trying for several minutes, which is too long to leave someone waiting.
const MAX_LOST: u64 = 3;
const MAX_BUSY: u64 = 5;

#[derive(Debug, Default)]
pub struct Stream {
    reply: Reply,
    /// Web tools that have started but not finished: id to web address, or none for a search.
    pending: HashMap<String, Option<String>>,
    /// Page titles seen in search results, by simplified address.
    titles: HashMap<String, String>,
    limit: Option<Problem>,
    give_up: Option<Problem>,
    result: Option<Value>,
}

impl Stream {
    /// Takes in one line. Returns news worth showing, if there is any.
    pub fn feed(&mut self, line: &str) -> Option<Progress> {
        let event: Value = serde_json::from_str(line.trim()).ok()?;
        match event["type"].as_str()? {
            "system" => match event["subtype"].as_str()? {
                "api_retry" => {
                    self.note_retry(&event);
                    None
                }
                _ => None,
            },
            "rate_limit_event" => {
                let info = &event["rate_limit_info"];
                if info["status"] == "rejected" && info["isUsingOverage"] != true {
                    self.limit = Some(match info["errorCode"].as_str() {
                        // Not used up: this model is not part of the plan at all.
                        Some("credits_required") => Problem::NeedsCredits,
                        _ => Problem::UsageLimit(info["resetsAt"].as_i64()),
                    });
                }
                None
            }
            "assistant" => self.note_tools(&event),
            "user" => {
                let was_busy = !self.pending.is_empty();
                self.note_results(&event);
                (was_busy && self.pending.is_empty()).then_some(Progress::Writing)
            }
            "result" => {
                self.result = Some(event);
                None
            }
            _ => None,
        }
    }

    fn note_retry(&mut self, event: &Value) {
        let attempt = event["attempt"].as_u64().unwrap_or(1);
        self.give_up = match event["error_status"].as_u64() {
            // No status means no answer came back at all.
            None if attempt >= MAX_LOST => Some(Problem::NoConnection),
            Some(_) if attempt >= MAX_BUSY => Some(Problem::Busy),
            _ => None,
        };
    }

    fn note_tools(&mut self, event: &Value) -> Option<Progress> {
        let mut news = None;
        for part in event["message"]["content"].as_array()? {
            if part["type"] != "tool_use" {
                continue;
            }
            let id = part["id"].as_str().unwrap_or_default().to_string();
            let input = &part["input"];
            match part["name"].as_str() {
                Some("WebSearch") => {
                    self.pending.insert(id, None);
                    let words = input["query"].as_str().unwrap_or_default();
                    news = Some(Progress::Searching(words.to_string()));
                }
                Some("WebFetch") => {
                    let url = input["url"].as_str().unwrap_or_default().to_string();
                    self.pending.insert(id, Some(url.clone()));
                    news = Some(Progress::Opening(url));
                }
                _ => {}
            }
        }
        news
    }

    fn note_results(&mut self, event: &Value) {
        let details = &event["tool_use_result"];
        for part in event["message"]["content"].as_array().into_iter().flatten() {
            if part["type"] != "tool_result" {
                continue;
            }
            let id = part["tool_use_id"].as_str().unwrap_or_default();
            let Some(url) = self.pending.remove(id) else {
                continue;
            };
            // A page that answers with "not found" or "moved" was not opened.
            let status_ok = details["code"]
                .as_u64()
                .is_none_or(|c| (200..300).contains(&c));
            if part["is_error"] == true || !status_ok {
                self.reply.web_failures += 1;
                continue;
            }
            match url {
                None => {
                    self.reply.searches += 1;
                    self.note_titles(details);
                }
                Some(url) => {
                    if !self.reply.opened.iter().any(|p| same_page(&p.url, &url)) {
                        let name = self
                            .titles
                            .get(&simplify(&url))
                            .cloned()
                            .unwrap_or_default();
                        self.reply.opened.push(WebPage { name, url });
                    }
                }
            }
        }
    }

    /// Collects every `{title, url}` pair, however deep it sits in the search results.
    fn note_titles(&mut self, value: &Value) {
        match value {
            Value::Array(items) => items.iter().for_each(|v| self.note_titles(v)),
            Value::Object(map) => {
                if let (Some(Value::String(title)), Some(Value::String(url))) =
                    (map.get("title"), map.get("url"))
                {
                    self.titles.insert(simplify(url), title.trim().to_string());
                }
                map.values().for_each(|v| self.note_titles(v));
            }
            _ => {}
        }
    }

    /// A reason to stop now, without waiting for Claude Code to finish retrying.
    pub fn give_up(&self) -> Option<Problem> {
        self.give_up.clone()
    }

    pub fn is_finished(&self) -> bool {
        self.result.is_some()
    }

    /// The answer, or the reason there is none. `complaints` is what was printed as errors.
    pub fn finish(self, complaints: &str) -> Result<Reply, Problem> {
        let Some(result) = self.result else {
            return Err(match self.limit {
                Some(problem) => problem,
                None => explain(complaints, None),
            });
        };
        let text = result["result"].as_str().unwrap_or_default().to_string();
        let failed = result["is_error"] == true || result["subtype"] != "success";
        if failed {
            if let Some(problem) = self.limit {
                return Err(problem);
            }
            // Some failures have no text, only a short code and a list of what went wrong.
            let code = format!("{} {}", result["subtype"], result["errors"]);
            let said = [text.as_str(), complaints, &code]
                .into_iter()
                .find(|s| !s.trim().is_empty())
                .unwrap_or_default();
            return Err(explain(said, result["api_error_status"].as_u64()));
        }
        let data = result
            .get("structured_output")
            .filter(|v| !v.is_null())
            .cloned();
        Ok(Reply {
            text,
            data,
            ..self.reply
        })
    }
}

/// Turns an error from Claude Code into a problem we can explain.
fn explain(said: &str, status: Option<u64>) -> Problem {
    let lower = said.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| lower.contains(w));
    if status == Some(401)
        || has(&[
            "not logged in",
            "please run /login",
            "invalid authentication",
            "token has expired",
        ])
    {
        Problem::NotSignedIn
    } else if has(&[
        "hit your limit",
        "usage limit",
        "limit reached",
        "session limit",
        "weekly limit",
    ]) || status == Some(429)
    {
        Problem::UsageLimit(None)
    } else if has(&["unknown option"]) {
        Problem::TooOld
    } else if has(&["overloaded"]) || matches!(status, Some(500..=599)) {
        Problem::Busy
    } else if has(&[
        "unable to connect",
        "connection error",
        "enotfound",
        "econnrefused",
        "econnreset",
        "etimedout",
        "fetch failed",
        "network",
    ]) {
        Problem::NoConnection
    } else {
        Problem::Other(
            said.lines()
                .next()
                .unwrap_or_default()
                .chars()
                .take(200)
                .collect(),
        )
    }
}

/// An address without the parts that do not change which page it is.
fn simplify(url: &str) -> String {
    let url = url.split('#').next().unwrap_or(url);
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host.to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    format!("{host}/{}", path.trim_end_matches('/'))
}

/// Whether two addresses lead to the same page.
pub fn same_page(a: &str, b: &str) -> bool {
    simplify(a) == simplify(b)
}
