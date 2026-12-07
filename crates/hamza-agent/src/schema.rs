//! Minimal JSON Schema validator for tool arguments (no new dependency).
//!
//! Supported keywords: `type` (string or array of: object, array, string, integer, number,
//! boolean, null), `properties`, `required`, `additionalProperties: false`, `items`, `enum`,
//! `minLength`, `maxLength`, `minimum`, `maximum`, `minItems`, `maxItems`. Unknown keywords are
//! ignored (so validation is never stricter than the schema the model saw, but may be looser).

use serde_json::Value;

/// Validate `value` against `schema`. The error names the JSON path of the first problem and
/// never echoes the value itself.
pub fn validate(schema: &Value, value: &Value) -> Result<(), String> {
    check(schema, value, "$")
}

fn check(schema: &Value, value: &Value, path: &str) -> Result<(), String> {
    let Some(s) = schema.as_object() else {
        // `true`/missing schema = anything.
        return Ok(());
    };

    if let Some(t) = s.get("type") {
        let allowed: Vec<&str> = match t {
            Value::String(one) => vec![one.as_str()],
            Value::Array(many) => many.iter().filter_map(Value::as_str).collect(),
            _ => Vec::new(),
        };
        if !allowed.is_empty() && !allowed.iter().any(|t| type_matches(t, value)) {
            return Err(format!(
                "{path}: expected {}, got {}",
                allowed.join(" or "),
                type_name(value)
            ));
        }
    }

    if let Some(Value::Array(options)) = s.get("enum")
        && !options.contains(value)
    {
        return Err(format!("{path}: value is not one of the allowed options"));
    }

    match value {
        Value::Object(map) => {
            if let Some(Value::Array(required)) = s.get("required") {
                for key in required.iter().filter_map(Value::as_str) {
                    if !map.contains_key(key) {
                        return Err(format!("{path}: missing required field '{key}'"));
                    }
                }
            }
            let props = s.get("properties").and_then(Value::as_object);
            for (key, v) in map {
                match props.and_then(|p| p.get(key)) {
                    Some(sub) => check(sub, v, &format!("{path}.{key}"))?,
                    None => {
                        if s.get("additionalProperties") == Some(&Value::Bool(false)) {
                            return Err(format!("{path}: unexpected field '{key}'"));
                        }
                    }
                }
            }
        }
        Value::Array(items) => {
            let n = items.len() as u64;
            if let Some(min) = s.get("minItems").and_then(Value::as_u64)
                && n < min
            {
                return Err(format!("{path}: needs at least {min} item(s)"));
            }
            if let Some(max) = s.get("maxItems").and_then(Value::as_u64)
                && n > max
            {
                return Err(format!("{path}: allows at most {max} item(s)"));
            }
            if let Some(item_schema) = s.get("items") {
                for (i, item) in items.iter().enumerate() {
                    check(item_schema, item, &format!("{path}[{i}]"))?;
                }
            }
        }
        Value::String(text) => {
            let n = text.chars().count() as u64;
            if let Some(min) = s.get("minLength").and_then(Value::as_u64)
                && n < min
            {
                return Err(format!("{path}: shorter than {min} character(s)"));
            }
            if let Some(max) = s.get("maxLength").and_then(Value::as_u64)
                && n > max
            {
                return Err(format!("{path}: longer than {max} character(s)"));
            }
        }
        Value::Number(num) => {
            if let (Some(min), Some(x)) = (s.get("minimum").and_then(Value::as_f64), num.as_f64())
                && x < min
            {
                return Err(format!("{path}: below minimum {min}"));
            }
            if let (Some(max), Some(x)) = (s.get("maximum").and_then(Value::as_f64), num.as_f64())
                && x > max
            {
                return Err(format!("{path}: above maximum {max}"));
            }
        }
        _ => {}
    }
    Ok(())
}

fn type_matches(t: &str, v: &Value) -> bool {
    match t {
        "object" => v.is_object(),
        "array" => v.is_array(),
        "string" => v.is_string(),
        "boolean" => v.is_boolean(),
        "null" => v.is_null(),
        "number" => v.is_number(),
        "integer" => v.is_i64() || v.is_u64() || v.as_f64().is_some_and(|f| f.fract() == 0.0),
        _ => true,
    }
}

fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn schema() -> Value {
        json!({
            "type": "object",
            "required": ["title", "tags"],
            "additionalProperties": false,
            "properties": {
                "title": {"type": "string", "minLength": 1, "maxLength": 5},
                "count": {"type": "integer", "minimum": 0, "maximum": 3},
                "mode": {"type": "string", "enum": ["a", "b"]},
                "tags": {"type": "array", "maxItems": 2, "items": {"type": "string"}},
                "opt": {"type": ["string", "null"]}
            }
        })
    }

    #[test]
    fn accepts_valid_input() {
        validate(
            &schema(),
            &json!({"title": "hi", "tags": ["x"], "count": 2, "mode": "a", "opt": null}),
        )
        .unwrap();
    }

    #[test]
    fn rejects_each_violation() {
        let s = schema();
        let bad = [
            json!("not an object"),
            json!({"tags": []}),
            json!({"title": 5, "tags": []}),
            json!({"title": "", "tags": []}),
            json!({"title": "toolong", "tags": []}),
            json!({"title": "a", "tags": [1]}),
            json!({"title": "a", "tags": ["1", "2", "3"]}),
            json!({"title": "a", "tags": [], "count": -1}),
            json!({"title": "a", "tags": [], "count": 1.5}),
            json!({"title": "a", "tags": [], "mode": "c"}),
            json!({"title": "a", "tags": [], "extra": 1}),
        ];
        for b in bad {
            assert!(validate(&s, &b).is_err(), "{b}");
        }
    }

    #[test]
    fn error_names_the_path_not_the_value() {
        let err = validate(&schema(), &json!({"title": "a", "tags": ["s3cr3t", 7]})).unwrap_err();
        assert!(err.contains("$.tags[1]"), "{err}");
        assert!(!err.contains("s3cr3t"));
    }
}
