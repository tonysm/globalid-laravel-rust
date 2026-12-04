//! # GlobalID for Laravel Rust
//!
//! App-wide URIs that identify a model, such as `gid://my-app/post/1`, and signed versions of
//! them that can't be tampered with. It's the Rust port of
//! [GlobalID for Laravel](https://github.com/tonysm/globalid-laravel), which was inspired by the
//! [GlobalID Rails gem](https://github.com/rails/globalid).
//!
//! Install the package by registering its service provider in `src/app.rs`:
//!
//! ```no_run
//! use laravel::Application;
//!
//! Application::configure()
//!     .with_providers(|providers| {
//!         providers.add(globalid::GlobalIdServiceProvider);
//!     });
//! ```
//!
//! See `SPEC.md` for the design. The features land one pull request at a time.

#![warn(missing_docs)]

mod config;
mod error;
mod gid;
mod global_id;
mod locate;
mod locator;
mod many;
mod provider;
mod signed;
mod verifier;

pub use crate::config::GlobalIdConfig;
pub use crate::error::{Error, GidError};
pub use crate::gid::Gid;
pub use crate::global_id::{GlobalId, GlobalIdentification};
pub use crate::locate::Locate;
pub use crate::locator::{Locator, Locators};
pub use crate::many::{LocateMany, LocateManySigned};
pub use crate::provider::GlobalIdServiceProvider;
pub use crate::signed::{Find, SignedGlobalId};

/// Makes a [`#[morph]`](laravel::model::morph) enum something Global IDs can point to, so it can be
/// the `T` of [`GlobalId::locate`], [`SignedGlobalId::find`] and the `locate_many` functions.
///
/// ```ignore
/// #[morph]
/// #[globalid::locatable]
/// pub enum Attachable {
///     Post(Post),
///     Image(Image),
/// }
///
/// let attachable = SignedGlobalId::find::<Attachable>(&token).for_purpose("attachable").await?;
///
/// match attachable {
///     Some(Attachable::Post(post)) => { /* ... */ }
///     Some(Attachable::Image(image)) => { /* ... */ }
///     None => { /* the token is invalid, or the record is gone */ }
/// }
/// ```
///
/// It implements [`Locate`] for the enum: a Global ID points to the variant whose model's morph
/// name is the Global ID's model name. `locate_many` loads each variant's models with one query.
/// Write it above or below `#[morph]`. Each variant holds one model.
pub use globalid_laravel_macros::locatable;

#[doc(hidden)]
pub mod __private {
    pub use laravel::Result;

    pub use crate::locate::{__locate_variant as locate_variant, __nothing_located as nothing_located};
}
