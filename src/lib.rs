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
mod many;
mod provider;
mod signed;
mod verifier;

pub use crate::config::GlobalIdConfig;
pub use crate::error::{Error, GidError};
pub use crate::gid::Gid;
pub use crate::global_id::{GlobalId, GlobalIdentification};
pub use crate::locate::Locate;
pub use crate::many::{LocateMany, LocateManySigned};
pub use crate::provider::GlobalIdServiceProvider;
pub use crate::signed::{Find, SignedGlobalId};
