use plist::{Dictionary, Value};
use sha2::{Digest, Sha256};

/// Calcula el Config Key (SHA-256 hex en minúsculas) según la especificación abierta de SEB:
/// 1. Se omite la clave raíz `originatorVersion`.
/// 2. Se ordenan las claves de cada diccionario alfabéticamente (insensible a mayúsculas).
/// 3. Se serializa a SEB-JSON, que conserva las cadenas sin escape, y se calcula SHA-256.
pub fn compute_config_key(root: &Dictionary) -> String {
    let mut filtered = root.clone();
    filtered.retain(|key, _| !key.eq_ignore_ascii_case("originatorVersion"));
    let canonical = serialize_dict_canonical(&filtered);
    let mut hasher = Sha256::new();
    hasher.update(canonical.as_bytes());
    hex::encode(hasher.finalize())
}

/// Calcula `SHA-256(url_sin_fragmento + config_key)` en hex minúsculas,
/// conforme a la especificación pública de `X-SafeExamBrowser-ConfigKeyHash`.
pub fn compute_config_key_hash(request_url: &str, config_key: &str) -> String {
    let clean_url = request_url.split('#').next().unwrap_or(request_url);
    let mut hasher = Sha256::new();
    hasher.update(clean_url.as_bytes());
    hasher.update(config_key.as_bytes());
    hex::encode(hasher.finalize())
}

fn serialize_dict_canonical(dict: &Dictionary) -> String {
    let mut entries: Vec<(&String, &Value)> = dict
        .iter()
        .filter(|(_, v)| !is_empty_dict(v))
        .collect();
    entries.sort_by(|(a, _), (b, _)| a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase()));

    let mut out = String::from("{");
    for (idx, (k, v)) in entries.into_iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str(&quote_seb_string(k));
        out.push(':');
        out.push_str(&serialize_value_canonical(v));
    }
    out.push('}');
    out
}

fn serialize_value_canonical(val: &Value) -> String {
    match val {
        Value::Dictionary(d) => serialize_dict_canonical(d),
        Value::Array(arr) => {
            let mut out = String::from("[");
            let mut first = true;
            for item in arr {
                if !first {
                    out.push(',');
                }
                first = false;
                out.push_str(&serialize_value_canonical(item));
            }
            out.push(']');
            out
        }
        Value::Boolean(b) => if *b { "true" } else { "false" }.to_string(),
        Value::Integer(i) => {
            if let Some(v) = i.as_signed() {
                v.to_string()
            } else if let Some(v) = i.as_unsigned() {
                v.to_string()
            } else {
                "0".to_string()
            }
        }
        Value::Real(r) => {
            if r.fract() == 0.0 && r.is_finite() {
                format!("{:.0}", r)
            } else {
                r.to_string()
            }
        }
        Value::String(s) => quote_seb_string(s),
        Value::Data(bytes) => {
            let encoded = base64_encode(bytes);
            serde_json::to_string(&encoded).unwrap_or_else(|_| "\"\"".to_string())
        }
        Value::Date(d) => serde_json::to_string(&d.to_xml_format()).unwrap_or_else(|_| "\"\"".to_string()),
        Value::Uid(u) => u.get().to_string(),
        _ => "null".to_string(),
    }
}

fn quote_seb_string(value: &str) -> String {
    format!("\"{value}\"")
}

fn is_empty_dict(v: &Value) -> bool {
    matches!(v, Value::Dictionary(d) if d.is_empty())
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_key_ignores_originator_version_and_sorts_keys() {
        let mut d1 = Dictionary::new();
        d1.insert("startURL".into(), Value::String("http://127.0.0.1:8765".into()));
        d1.insert("allowQuit".into(), Value::Boolean(true));
        d1.insert("originatorVersion".into(), Value::String("SEB_Linux_0.1".into()));

        let mut d2 = Dictionary::new();
        d2.insert("allowQuit".into(), Value::Boolean(true));
        d2.insert("startURL".into(), Value::String("http://127.0.0.1:8765".into()));

        assert_eq!(compute_config_key(&d1), compute_config_key(&d2));
    }

    #[test]
    fn request_hash_strips_fragment() {
        let key = "abcd1234";
        assert_eq!(
            compute_config_key_hash("http://127.0.0.1:8765/exam#q1", key),
            compute_config_key_hash("http://127.0.0.1:8765/exam", key)
        );
    }

    #[test]
    fn config_key_preserves_backslashes_in_url_rules() {
        let mut rule = Dictionary::new();
        rule.insert("expression".into(), Value::String(r"example\.org".into()));
        let mut config = Dictionary::new();
        config.insert("startURL".into(), Value::String("https://example.org".into()));
        config.insert("URLFilterRules".into(), Value::Array(vec![Value::Dictionary(rule)]));

        let canonical = br#"{"startURL":"https://example.org","URLFilterRules":[{"expression":"example\.org"}]}"#;
        assert_eq!(compute_config_key(&config), hex::encode(Sha256::digest(canonical)));
    }
}
