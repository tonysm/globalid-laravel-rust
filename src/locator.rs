//! Locators for the Global IDs of other apps.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use crate::gid::Gid;
use crate::global_id::GlobalId;

/// Loads the `T`s that another app's Global IDs point to, such as `gid://billing/customer/42`.
///
/// Register one for an app in [`Locators`]:
///
/// ```no_run
/// # #[derive(Clone)] pub struct BillingClient;
/// # impl BillingClient { async fn customer(&self, _: &str) -> laravel::Result<Option<Customer>> { Ok(None) } }
/// # pub struct Customer;
/// # impl globalid::Locate for Customer {
/// #     fn accepts(_: &str) -> bool { true }
/// #     async fn locate(_: &globalid::GlobalId) -> laravel::Result<Option<Self>> { Ok(None) }
/// # }
/// use globalid::{GlobalId, Locator};
///
/// pub struct BillingLocator {
///     client: BillingClient,
/// }
///
/// impl Locator<Customer> for BillingLocator {
///     async fn locate(&self, gid: &GlobalId) -> laravel::Result<Option<Customer>> {
///         self.client.customer(gid.model_id()).await
///     }
/// }
/// ```
pub trait Locator<T: Send + 'static>: Send + Sync + 'static {
    /// Loads what the Global ID points to, or `None` when it points to nothing.
    fn locate(&self, gid: &GlobalId) -> impl Future<Output = laravel::Result<Option<T>>> + Send;

    /// Loads what each Global ID points to, in the same order, with `None` for each one that
    /// points to nothing. It calls [`locate`](Self::locate) for each Global ID unless it's
    /// overridden.
    fn locate_many(&self, gids: &[&GlobalId]) -> impl Future<Output = laravel::Result<Vec<Option<T>>>> + Send {
        async move {
            let mut located = Vec::with_capacity(gids.len());

            for gid in gids {
                located.push(self.locate(gid).await?);
            }

            Ok(located)
        }
    }
}

type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A [`Locator`] behind a vtable, so `Locators` can store locators of any type.
pub(crate) trait DynLocator<T: Send + 'static>: Send + Sync {
    fn locate<'a>(&'a self, gid: &'a GlobalId) -> BoxFuture<'a, laravel::Result<Option<T>>>;

    fn locate_many<'a>(&'a self, gids: &'a [&'a GlobalId]) -> BoxFuture<'a, laravel::Result<Vec<Option<T>>>>;
}

impl<T: Send + 'static, L: Locator<T>> DynLocator<T> for L {
    fn locate<'a>(&'a self, gid: &'a GlobalId) -> BoxFuture<'a, laravel::Result<Option<T>>> {
        Box::pin(Locator::locate(self, gid))
    }

    fn locate_many<'a>(&'a self, gids: &'a [&'a GlobalId]) -> BoxFuture<'a, laravel::Result<Vec<Option<T>>>> {
        Box::pin(Locator::locate_many(self, gids))
    }
}

/// The locators of other apps, by app and by the type they load.
///
/// The [`GlobalIdServiceProvider`](crate::GlobalIdServiceProvider) registers an empty one.
/// Replace it with yours in `src/app.rs`:
///
/// ```ignore
/// Application::configure()
///     .with_services(|app| {
///         app.instance(globalid::Locators::new().add::<Customer>("billing", BillingLocator::new()));
///     })
/// ```
///
/// Then `gid.locate::<Customer>()` uses `BillingLocator` for `gid://billing/...` Global IDs.
/// A locator registered for this app's own name replaces the models' [`Locate`](crate::Locate)
/// for that type. App names compare case-insensitively.
#[derive(Default)]
pub struct Locators {
    locators: HashMap<(String, TypeId), Box<dyn Any + Send + Sync>>,
}

impl Locators {
    /// No locators.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds the locator of the `T`s that `app`'s Global IDs point to.
    ///
    /// # Panics
    ///
    /// Panics when `app` isn't a valid app name, like a route with a bad path.
    #[must_use]
    pub fn add<T: Send + 'static>(mut self, app: &str, locator: impl Locator<T>) -> Self {
        if let Err(error) = Gid::validate_app(app) {
            panic!("{error}");
        }

        let locator: Arc<dyn DynLocator<T>> = Arc::new(locator);
        self.locators
            .insert((app.to_ascii_lowercase(), TypeId::of::<T>()), Box::new(locator));

        self
    }

    /// The locator of the `T`s of `app`'s Global IDs.
    pub(crate) fn get<T: Send + 'static>(&self, app: &str) -> Option<Arc<dyn DynLocator<T>>> {
        self.locators
            .get(&(app.to_ascii_lowercase(), TypeId::of::<T>()))
            .and_then(|locator| locator.downcast_ref::<Arc<dyn DynLocator<T>>>())
            .cloned()
    }
}

impl fmt::Debug for Locators {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.locators.keys().map(|(app, _)| app)).finish()
    }
}
