//! Loading what a Global ID points to.

use std::collections::{HashMap, HashSet};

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

    /// Loads what each Global ID points to, in the same order, with `None` for each one that
    /// points to nothing.
    ///
    /// It calls [`locate`](Self::locate) for each Global ID unless it's overridden. Models load
    /// them all with one query.
    fn locate_many(gids: &[&GlobalId]) -> impl Future<Output = laravel::Result<Vec<Option<Self>>>> + Send {
        async move {
            let mut located = Vec::with_capacity(gids.len());

            for gid in gids {
                located.push(Self::locate(gid).await?);
            }

            Ok(located)
        }
    }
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

    async fn locate_many(gids: &[&GlobalId]) -> laravel::Result<Vec<Option<Self>>> {
        let keys: Vec<Option<M::Key>> = gids
            .iter()
            .map(|gid| {
                Self::accepts(gid.model_name())
                    .then(|| parse_key::<M::Key>(gid.model_id()))
                    .flatten()
            })
            .collect();

        let unique: HashSet<&M::Key> = keys.iter().flatten().collect();

        let found: HashMap<M::Key, M> = if unique.is_empty() {
            HashMap::new()
        } else {
            laravel::model::__query::<M>()
                .find_many(unique.into_iter().cloned().collect::<Vec<_>>())
                .await?
                .into_iter()
                .map(|model| (M::META.key.get(&model).clone(), model))
                .collect()
        };

        Ok(keys
            .into_iter()
            .map(|key| key.and_then(|key| found.get(&key).cloned()))
            .collect())
    }
}

/// `[None, None, ...]`, for `#[globalid::locatable]`'s `locate_many`, since `Option<E>` isn't
/// `Clone` for every `E`.
#[doc(hidden)]
pub fn __nothing_located<E>(count: usize) -> Vec<Option<E>> {
    std::iter::repeat_with(|| None).take(count).collect()
}

/// Locates the Global IDs that the variant model `V` accepts, all at once, and puts them in
/// their places as variants of `E`. `#[globalid::locatable]` calls it once per variant.
#[doc(hidden)]
pub async fn __locate_variant<V: Locate, E>(
    gids: &[&GlobalId],
    located: &mut [Option<E>],
    wrap: fn(V) -> E,
) -> laravel::Result<()> {
    let (indexes, group): (Vec<usize>, Vec<&GlobalId>) = gids
        .iter()
        .enumerate()
        .filter(|(_, gid)| V::accepts(gid.model_name()))
        .map(|(index, gid)| (index, *gid))
        .unzip();

    if group.is_empty() {
        return Ok(());
    }

    for (index, value) in indexes.into_iter().zip(V::locate_many(&group).await?) {
        located[index] = value.map(wrap);
    }

    Ok(())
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
