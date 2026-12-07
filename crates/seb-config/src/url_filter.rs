use regex::Regex;
use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilterAction {
    Block,
    Allow,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UrlFilterRule {
    pub active: bool,
    pub action: FilterAction,
    pub expression: String,
    pub regex: bool,
}

#[derive(Debug, Clone)]
struct CompiledRule {
    action: FilterAction,
    pattern: Regex,
}

#[derive(Debug, Clone)]
pub struct UrlFilterEngine {
    enabled: bool,
    rules: Vec<CompiledRule>,
    has_allow_rules: bool,
}

impl UrlFilterEngine {
    pub fn new(enabled: bool, rules: &[UrlFilterRule]) -> Self {
        let mut compiled = Vec::new();
        let mut has_allow_rules = false;

        for rule in rules {
            if !rule.active || rule.expression.trim().is_empty() {
                continue;
            }
            if rule.action == FilterAction::Allow {
                has_allow_rules = true;
            }
            let pattern_str = if rule.regex {
                rule.expression.clone()
            } else {
                glob_to_regex(&rule.expression)
            };
            if let Ok(re) = Regex::new(&pattern_str) {
                compiled.push(CompiledRule {
                    action: rule.action.clone(),
                    pattern: re,
                });
            }
        }

        Self {
            enabled,
            rules: compiled,
            has_allow_rules,
        }
    }

    /// Evalúa si una URL está permitida para navegación.
    /// - Si el filtro está desactivado, permite http/https/about:blank.
    /// - Siempre bloquea esquemas peligrosos (`file://`, `javascript:`, `data:` en navegación principal).
    /// - Las reglas `Block` tienen prioridad sobre las reglas `Allow`.
    pub fn is_allowed(&self, raw_url: &str) -> bool {
        if raw_url == "about:blank" {
            return true;
        }

        let parsed = match Url::parse(raw_url) {
            Ok(u) => u,
            Err(_) => return false,
        };

        match parsed.scheme() {
            "http" | "https" => {}
            _ => return false,
        }

        if !self.enabled {
            return true;
        }

        let normalized = raw_url.split('#').next().unwrap_or(raw_url);
        let host_and_path = format!(
            "{}{}",
            parsed.host_str().unwrap_or(""),
            parsed.path()
        );

        let mut matched_allow = false;

        for rule in &self.rules {
            let is_match =
                rule.pattern.is_match(normalized) || rule.pattern.is_match(&host_and_path);
            if is_match {
                match rule.action {
                    FilterAction::Block => return false,
                    FilterAction::Allow => matched_allow = true,
                }
            }
        }

        if self.has_allow_rules {
            matched_allow
        } else {
            true
        }
    }
}

fn glob_to_regex(glob: &str) -> String {
    let mut out = String::from("^");
    for ch in glob.chars() {
        match ch {
            '*' => out.push_str(".*"),
            '?' => out.push('.'),
            '.' | '+' | '(' | ')' | '|' | '^' | '$' | '{' | '}' | '[' | ']' | '\\' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out.push('$');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_dangerous_schemes_even_when_disabled() {
        let engine = UrlFilterEngine::new(false, &[]);
        assert!(engine.is_allowed("https://exam.local/quiz/1"));
        assert!(!engine.is_allowed("file:///etc/passwd"));
        assert!(!engine.is_allowed("javascript:alert(1)"));
    }

    #[test]
    fn allows_matching_allow_rule_and_blocks_others() {
        let rules = vec![
            UrlFilterRule {
                active: true,
                action: FilterAction::Allow,
                expression: "http://127.0.0.1:8765/*".into(),
                regex: false,
            },
            UrlFilterRule {
                active: true,
                action: FilterAction::Block,
                expression: "http://127.0.0.1:8765/admin*".into(),
                regex: false,
            },
        ];
        let engine = UrlFilterEngine::new(true, &rules);
        assert!(engine.is_allowed("http://127.0.0.1:8765/exam/1"));
        assert!(!engine.is_allowed("http://127.0.0.1:8765/admin/panel"));
        assert!(!engine.is_allowed("https://google.com/"));
    }
}
