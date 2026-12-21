use serde::Serialize;
use uuid::Uuid;

use crate::Timestamp;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct AuditLog {
    pub id: Uuid,
    pub actor_id: Option<Uuid>,
    pub action: String,
    pub entity_type: String,
    pub entity_id: Option<Uuid>,
    pub changes: serde_json::Value,
    pub request_id: Option<String>,
    pub created_at: Timestamp,
}

/// Builds a `{field: {before, after}}` diff between two JSON objects,
/// including only fields that changed.
pub fn diff(before: &serde_json::Value, after: &serde_json::Value) -> serde_json::Value {
    use serde_json::{Map, Value};
    let empty = Map::new();
    let b = before.as_object().unwrap_or(&empty);
    let a = after.as_object().unwrap_or(&empty);
    let mut out = Map::new();
    for (key, after_value) in a {
        let before_value = b.get(key).unwrap_or(&Value::Null);
        if before_value != after_value {
            out.insert(
                key.clone(),
                serde_json::json!({ "before": before_value, "after": after_value }),
            );
        }
    }
    for (key, before_value) in b {
        if !a.contains_key(key) {
            out.insert(
                key.clone(),
                serde_json::json!({ "before": before_value, "after": null }),
            );
        }
    }
    Value::Object(out)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn diff_reports_only_changes() {
        let d = super::diff(&json!({"a": 1, "b": "x"}), &json!({"a": 2, "b": "x"}));
        assert_eq!(d, json!({"a": {"before": 1, "after": 2}}));
    }
}
