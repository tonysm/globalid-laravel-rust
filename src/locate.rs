//! Loading what a Global ID points to.

use laravel::model::{Model, ModelKey};

use crate::global_id::GlobalId;

/// A type that Global IDs can point to, which [`GlobalId::locate`] loads.
///
/// Every [`#[model]`](laravel::model::model) implements it: a Global ID points to a model when its
/// model name is the model's morph name, and its model ID is one of the model's keys.
pub trait Locate: Sized + Send + 'static {
    /// Whether a Global ID with this model name can point to a `Self`.
    fn accepts(model_name: &str) -> bool;

    /// Loads what the Global ID points to, or `None` when nothing has its model ID, or when its
    /// model name isn't one `Self` [accepts](Self::accepts).
    fn locate(gid: &GlobalId) -> impl Future<Output = laravel::Result<Option<Self>>> + Send;
}

impl<M: Model> Locate for M {
    fn accepts(model_name: &str) -> bool {
        model_name == M::META.morph
    }

    async fn locate(gid: &GlobalId) -> laravel::Result<Option<Self>> {
        if !Self::accepts(gid.model_name()) {
            return Ok(None);
        }

        let Some(key) = parse_key::<M::Key>(gid.model_id()) else {
            return Ok(None);
        };

        // `__query` is what every model's `query()` calls. A generic `M: Model` has no `query()`...
        laravel::model::__query::<M>().find(key).await
    }
}

/// Parses a model ID from a Global ID into a key, or `None` when it isn't one.
///
/// Keys have no `FromStr`, but they deserialize: string keys (`String`, `Uuid`, `Ulid`) from a
/// JSON string, and integer keys from a JSON number. A number only counts when it's written the
/// way the key writes itself, so `01` and ` 1` don't find the model whose key is `1`.
fn parse_key<K: ModelKey>(id: &str) -> Option<K> {
    if let Ok(key) = serde_json::from_value(serde_json::Value::String(id.to_owned())) {
        return Some(key);
    }

    serde_json::from_str::<K>(id).ok().filter(|key| key.to_string() == id)
}

#[cfg(test)]
mod tests {
    use laravel::str::Uuid;

    use super::parse_key;

    #[test]
    fn parses_integer_keys() {
        assert_eq!(parse_key::<i64>("42"), Some(42));
        assert_eq!(parse_key::<i64>("-7"), Some(-7));

        for id in ["01", " 1", "1.0", "1e3", "abc", "", "\"1\""] {
            assert_eq!(parse_key::<i64>(id), None, "{id:?}");
        }
    }

    #[test]
    fn parses_string_keys() {
        assert_eq!(parse_key::<String>("42").as_deref(), Some("42"));
        assert_eq!(parse_key::<String>("\"quoted\"").as_deref(), Some("\"quoted\""));
        assert_eq!(parse_key::<String>("John Doe/1").as_deref(), Some("John Doe/1"));
    }

    #[test]
    fn parses_uuid_keys() {
        let uuid = "8d618861-964f-4fdd-a636-5af844fa92ee";

        assert_eq!(
            parse_key::<Uuid>(uuid).map(|key| key.to_string()).as_deref(),
            Some(uuid)
        );
        assert_eq!(parse_key::<Uuid>("not-a-uuid"), None);
    }
}
