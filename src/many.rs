//! Locating many Global IDs at once.

use std::future::{Future, IntoFuture};
use std::marker::PhantomData;
use std::pin::Pin;

use crate::error::Error;
use crate::global_id::GlobalId;
use crate::locate::Locate;
use crate::locator::Locators;
use crate::signed::SignedGlobalId;

/// Locates many Global IDs, once awaited. [`GlobalId::locate_many`] makes one.
#[must_use = "a `LocateMany` does nothing until it's awaited"]
pub struct LocateMany<T> {
    gids: Vec<GlobalId>,
    ignore_missing: bool,
    target: PhantomData<fn() -> T>,
}

impl<T> LocateMany<T> {
    pub(crate) fn new(gids: impl IntoIterator<Item: ToString>) -> Self {
        Self {
            gids: gids
                .into_iter()
                .filter_map(|gid| GlobalId::parse(&gid.to_string()).ok())
                .collect(),
            ignore_missing: false,
            target: PhantomData,
        }
    }

    /// Leaves out the Global IDs that point to nothing, instead of failing.
    pub fn ignore_missing(mut self) -> Self {
        self.ignore_missing = true;
        self
    }
}

impl<T: Locate> IntoFuture for LocateMany<T> {
    type Output = laravel::Result<Vec<T>>;
    type IntoFuture = Pin<Box<dyn Future<Output = Self::Output> + Send>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(locate_all(self.gids, self.ignore_missing))
    }
}

/// Verifies and locates many Signed Global IDs, once awaited. [`SignedGlobalId::locate_many`]
/// makes one.
#[must_use = "a `LocateManySigned` does nothing until it's awaited"]
pub struct LocateManySigned<T> {
    sgids: Vec<String>,
    purpose: String,
    ignore_missing: bool,
    target: PhantomData<fn() -> T>,
}

impl<T> LocateManySigned<T> {
    pub(crate) fn new(sgids: impl IntoIterator<Item: ToString>) -> Self {
        Self {
            sgids: sgids.into_iter().map(|sgid| sgid.to_string()).collect(),
            purpose: SignedGlobalId::DEFAULT_PURPOSE.to_owned(),
            ignore_missing: false,
            target: PhantomData,
        }
    }

    /// Sets the purpose the tokens must be signed for.
    pub fn for_purpose(mut self, purpose: impl Into<String>) -> Self {
        self.purpose = purpose.into();
        self
    }

    /// Leaves out the Signed Global IDs that point to nothing, instead of failing.
    pub fn ignore_missing(mut self) -> Self {
        self.ignore_missing = true;
        self
    }
}

impl<T: Locate> IntoFuture for LocateManySigned<T> {
    type Output = laravel::Result<Vec<T>>;
    type IntoFuture = Pin<Box<dyn Future<Output = Self::Output> + Send>>;

    fn into_future(self) -> Self::IntoFuture {
        let gids = self
            .sgids
            .into_iter()
            .filter_map(|sgid| SignedGlobalId::parse_for(&sgid, &self.purpose).ok())
            .map(|sgid| sgid.global_id().clone())
            .collect();

        Box::pin(locate_all(gids, self.ignore_missing))
    }
}

/// Loads what each Global ID that `T` accepts points to, in order, with one batch per app: the
/// app's locator when one is registered for `T`, or else `T`'s own when the app is this one.
async fn locate_all<T: Locate>(gids: Vec<GlobalId>, ignore_missing: bool) -> laravel::Result<Vec<T>> {
    let gids: Vec<GlobalId> = gids.into_iter().filter(|gid| T::accepts(gid.model_name())).collect();

    // Group by app, remembering where each Global ID came from...
    let mut apps: Vec<(String, Vec<usize>)> = Vec::new();
    for (index, gid) in gids.iter().enumerate() {
        let app = gid.app().to_ascii_lowercase();
        match apps.iter_mut().find(|(name, _)| *name == app) {
            Some((_, indexes)) => indexes.push(index),
            None => apps.push((app, vec![index])),
        }
    }

    let mut located: Vec<Option<T>> = std::iter::repeat_with(|| None).take(gids.len()).collect();

    let locators = laravel::resolve::<Locators>().await?;

    for (app, indexes) in apps {
        let group: Vec<&GlobalId> = indexes.iter().map(|&index| &gids[index]).collect();

        let values = match locators.get::<T>(&app) {
            Some(locator) => locator.locate_many(&group).await?,
            None => {
                group[0].ensure_local()?;
                T::locate_many(&group).await?
            }
        };

        for (index, value) in indexes.into_iter().zip(values) {
            located[index] = value;
        }
    }

    if !ignore_missing && located.iter().any(Option::is_none) {
        return Err(Error::ModelNotFound.into());
    }

    Ok(located.into_iter().flatten().collect())
}
