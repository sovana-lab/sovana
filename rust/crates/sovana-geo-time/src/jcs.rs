//! RFC 8785 JSON Canonicalization Scheme (JCS) serializer + SHA-256 helper.
//! Matches `packages/geo-time/src/canonical.ts` and `ECMA-262 Number::toString` bit-for-bit.

use crate::sha256::sha256_hex;
use serde::Serialize;
use serde_json::Value;

/// Format a finite `f64` using ECMA-262 `Number::toString` / RFC 8785 JCS rules.
/// Rejects `NaN` and `Infinity`, and normalizes `-0.0` to `"0"`.
pub fn format_js_f64(n: f64) -> Result<String, String> {
    if !n.is_finite() {
        return Err(format!("Non-finite number not allowed in canonical JSON: {n}"));
    }
    if n == 0.0 {
        return Ok("0".to_string());
    }
    let mut buf = ryu_js::Buffer::new();
    Ok(buf.format_finite(n).to_string())
}

fn write_canonical_value(v: &Value, out: &mut String) -> Result<(), String> {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(num) => {
            if let Some(i) = num.as_i64() {
                out.push_str(&i.to_string());
            } else if let Some(u) = num.as_u64() {
                out.push_str(&u.to_string());
            } else if let Some(f) = num.as_f64() {
                out.push_str(&format_js_f64(f)?);
            } else {
                return Err(format!("Unsupported JSON number: {num}"));
            }
        }
        Value::String(s) => {
            let escaped = serde_json::to_string(s)
                .map_err(|e| format!("Failed to serialize JSON string: {e}"))?;
            out.push_str(&escaped);
        }
        Value::Array(arr) => {
            out.push('[');
            for (idx, item) in arr.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                write_canonical_value(item, out)?;
            }
            out.push(']');
        }
        Value::Object(map) => {
            let mut entries: Vec<(&String, &Value)> = map.iter().collect();
            // RFC 8785 Section 3.2.3: sort object keys by UTF-16 code units.
            entries.sort_by(|(a, _), (b, _)| a.encode_utf16().cmp(b.encode_utf16()));
            out.push('{');
            for (idx, (k, val)) in entries.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                let key_escaped = serde_json::to_string(k)
                    .map_err(|e| format!("Failed to serialize object key: {e}"))?;
                out.push_str(&key_escaped);
                out.push(':');
                write_canonical_value(val, out)?;
            }
            out.push('}');
        }
    }
    Ok(())
}

/// Serialize a `serde_json::Value` to RFC 8785 canonical JSON.
pub fn canonical_json_value(value: &Value) -> Result<String, String> {
    let mut out = String::new();
    write_canonical_value(value, &mut out)?;
    Ok(out)
}

/// Serialize any `Serialize` value to RFC 8785 canonical JSON.
pub fn canonical_json<T: Serialize>(value: &T) -> Result<String, String> {
    let v = serde_json::to_value(value)
        .map_err(|e| format!("Failed to convert value to JSON: {e}"))?;
    canonical_json_value(&v)
}

/// Serialize any `Serialize` value to RFC 8785 canonical JSON and compute its SHA-256 hex digest.
pub fn sha256_canonical<T: Serialize>(value: &T) -> Result<String, String> {
    let canon = canonical_json(value)?;
    Ok(sha256_hex(&canon))
}
