# GlobalID for Laravel Rust — Specification

This crate brings GlobalID to [Laravel Rust](https://laravel.com/rust) applications. It's a rewrite of the PHP
[`tonysm/globalid-laravel`](https://github.com/tonysm/globalid-laravel) package (itself a port of the
[Rails gem](https://github.com/rails/globalid)). It keeps what [Rich Text Laravel](https://github.com/tonysm/rich-text-laravel)
needs from it, plus custom locators and `locate_many`, and reshapes it so the code reads like any other Rust code.

This document records every design decision. Each pull request in the [stack](#12-delivery-plan) implements one or more
sections and links back here.

## Contents

1. [Goals and non-goals](#1-goals-and-non-goals)
2. [Package shape](#2-package-shape)
3. [The `Gid` URI](#3-the-gid-uri)
4. [`GlobalId`](#4-globalid)
5. [Locating models](#5-locating-models)
6. [`SignedGlobalId`](#6-signedglobalid)
7. [Locating many](#7-locating-many)
8. [Locating `#[morph]` enums](#8-locating-morph-enums)
9. [Custom app locators](#9-custom-app-locators)
10. [Errors](#10-errors)
11. [Testing](#11-testing)
12. [Delivery plan](#12-delivery-plan)
13. [Later](#13-later)

---

## 1. Goals and non-goals

**Goals**

- It's a Laravel Rust package, built by following the [package development guide](https://laravel.com/rust/docs/packages).
  It's tied to Laravel and isn't framework-agnostic.
- The API reads like idiomatic Rust: typed builders instead of options arrays, extension traits, `Result` and `Option`
  instead of exceptions and `null`. There are no facades, no global helpers and no mutable statics.
- Names stay close to the PHP package where that helps people move between the two, such as `to_global_id()`,
  `to_sgid()` and `locate_many()`.
- Signed Global IDs are **byte-compatible** with the PHP package: a Rust app and a PHP app that share an `APP_KEY` verify
  each other's SGIDs. Rich text content stored by a PHP app keeps working.

**Kept from the PHP package**

| Area | PHP | Here |
| --- | --- | --- |
| URI | `URI\GID::parse(..)`, `GID::create(..)` | `globalid::Gid::parse(..)`, `Gid::new(..)` |
| Creating | `$post->toGlobalId()`, `$post->toGid()` | `post.to_global_id()`, `post.to_gid()` |
| Signing | `$post->toSignedGlobalId(['for' => 'x'])`, `toSgid()` | `post.to_signed_global_id().for_purpose("x")`, `to_sgid()` |
| Parsing | `GlobalId::parse($gid)` | `GlobalId::parse(&raw)` → `Result` |
| Locating | `GlobalId::find($gid)`, `Locator::locate($gid)` | `GlobalId::find::<Post>(&raw)`, `gid.locate::<Post>()` |
| Signed locating | `SignedGlobalId::find($sgid, ['for' => 'x'])` | `SignedGlobalId::find::<Post>(&raw).for_purpose("x")` |
| Many | `Locator::locateMany($gids)`, `locateManySigned(..)` | `GlobalId::locate_many::<T>(..)`, `SignedGlobalId::locate_many::<T>(..)` |
| Polymorphic | `Relation::getMorphedModel(..)` | `#[globalid::locatable]` on a `#[morph]` enum |
| Custom locators | `Locator::use('app', $locator)` | `Locator<T>` registered for an app |
| Config | `config/globalid.php` | `GlobalIdConfig` section |

**Dropped (for now)**

- The `Locator` facade and the stub `globalid-laravel` command.
- `GlobalId::useAppName()` and `SignedGlobalId::useExpirationResolver()`. The [config section](#22-configuration)
  replaces both.
- The `only` option. The type parameter of `locate::<T>()` already says which models are accepted.
- `verifier` as a per-call option. Signing always uses the application's keys.
- Comparing a `SignedGlobalId` to a plain `GlobalId`. Compare `sgid.global_id()` instead.

---

## 2. Package shape

### 2.1 Crate

- Package `globalid-laravel`, `[lib] name = "globalid"`, so code writes `use globalid::…`.
- Depends on `laravel-rust` with `default-features = false, features = ["database"]`. Tests add `database-sqlite`.
- A `globalid-laravel-macros` proc-macro crate joins the workspace in [PR 7](#12-delivery-plan) for
  `#[globalid::locatable]`, the same way turbo has `turbo-laravel-macros`.
- Crypto comes from the RustCrypto crates the framework already pulls in (`hmac`, `sha2`, `pbkdf2`) and `base64`.

Public surface, once the stack has landed:

```rust
pub use globalid::{
    Gid,                    // §3
    GlobalId,               // §4
    GlobalIdentification,   // §4.1, the extension trait on every model
    Locate,                 // §5
    SignedGlobalId,         // §6
    Locator, Locators,      // §9
    GlobalIdConfig,         // §2.2
    GlobalIdServiceProvider,
    Error,                  // §10
    locatable,              // §8, the attribute
};
```

### 2.2 Configuration

```rust
#[derive(Debug, Clone, Section)]
pub struct GlobalIdConfig {
    /// The app name in new Global IDs, the URI's host. Falls back to `APP_NAME`.
    #[env("GLOBALID_APP_NAME")]
    pub app_name: Option<String>,

    /// How long new Signed Global IDs live. `None` means they never expire. Defaults to one month.
    pub expires_in: Option<Span>,
}
```

- The app name is resolved as `GLOBALID_APP_NAME`, then `config.app.name` (`APP_NAME`, which defaults to `Laravel`).
  It's turned into an ASCII slug (`"Rich Text Laravel"` → `rich-text-laravel`, using `.ascii().slug()` so it matches
  PHP's `Str::slug`).
- Applications change either field in `with_config` with `config.section_mut::<GlobalIdConfig>()`.
- `expires_in` is a calendar `Span`, so "one month" means the same thing PHP's `addMonth()` does.

### 2.3 Service provider

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(globalid::GlobalIdServiceProvider);
    });
```

- `config`: `config.discover(env!("CARGO_CRATE_NAME"), env)`.
- `register`: registers the `Locators` singleton ([§9](#9-custom-app-locators)).
- `boot`: **validates the resolved app name** ([§3.2](#32-app-names)) and fails the boot with a message that names the
  bad value, so a misconfigured app name surfaces at deploy time instead of on the first `to_global_id()`.

### 2.4 Module layout

```
src/
  lib.rs          re-exports, crate docs
  config.rs       GlobalIdConfig
  provider.rs     GlobalIdServiceProvider
  gid.rs          Gid, URI parsing and formatting, PHP-compatible url encoding
  global_id.rs    GlobalId, GlobalIdentification
  locate.rs       Locate, the impl for every Model, key parsing
  signed.rs       SignedGlobalId
  verifier.rs     the message verifier (private)
  many.rs         locate_many
  locator.rs      Locator<T>, Locators
  error.rs        Error
macros/           globalid-laravel-macros (#[globalid::locatable])
```

---

## 3. The `Gid` URI

`Gid` is the parsed URI: `gid://{app}/{model_name}/{model_id}?{params}`. It knows nothing about models or config.

```rust
let gid = Gid::parse("gid://my-app/post/1?tenant=acme")?;

gid.app();              // "my-app"
gid.model_name();       // "post"
gid.model_id();         // "1"
gid.param("tenant");    // Some("acme")
gid.to_string();        // "gid://my-app/post/1?tenant=acme"

let gid = Gid::new("my-app", "post", "1")?.with_param("tenant", "acme");
```

### 3.1 Parsing

These rules mirror the PHP package's `GID::parse`, and each failure has its own `GidError` variant:

| Input | Result |
| --- | --- |
| A scheme other than `gid` (`http://`, `gyd://`, `//laravel/…`) | `GidError::BadUri` |
| A missing host, or one that isn't `[a-zA-Z0-9-]+` | `GidError::InvalidHost` |
| A missing model name (`gid://laravel/`) | `GidError::MissingPath` |
| No model id, or more than one segment after it (`gid://laravel/Person/1/2`) | `GidError::MissingModelId` |

- The model name and id are url-decoded (`+` is a space, as with PHP's `urldecode`).
- The query string is parsed like PHP's `parse_str`. A key with several values (`multi[]=one&multi[]=two`) keeps the
  last one, which matches the PHP and Rails behavior. Param names are kept as they are: PHP's `parse_str` turns spaces
  and dots in names into `_`, which would break round-tripping, so that isn't copied.
- Params keep their insertion order, because equality compares the URI strings ([§3.3](#33-formatting-and-equality)).

### 3.2 App names

- An app name is valid when `Gid::parse("gid://{app}/Model/1")` succeeds: ASCII letters, digits and `-`. There are no
  underscores.
- `Gid::validate_app(&str) -> Result<&str, Error>` is the shared check, used by `Gid::new`, the boot check and custom
  locator registration.
- App names compare **case-insensitively** when picking a locator ([§9](#9-custom-app-locators)), as in PHP.

### 3.3 Formatting and equality

- `Display` writes `gid://{app}/{urlencode(model_name)}/{urlencode(model_id)}`, then `?{query}` when there are params.
- `urlencode` is PHP's: `A-Z a-z 0-9 - _ .` stay as they are, a space becomes `+`, and every other byte becomes `%XX`
  in uppercase. The query is written like PHP's `http_build_query`, with the same encoding. This is a small private
  function, not `form_urlencoded`, because that one keeps `*`.
- `Gid` implements `PartialEq` by comparing the formatted strings, like PHP's `equalsTo`.

---

## 4. `GlobalId`

`GlobalId` wraps a `Gid` and adds the model-facing API: creating one from a model, base64 params and locating.

```rust
let gid = GlobalId::parse("gid://my-app/post/1")?;   // also accepts the base64 form
let gid = GlobalId::parse(&gid.to_param())?;

gid.app();           // "my-app"
gid.model_name();    // "post"
gid.model_id();      // "1"
gid.param("tenant"); // Option<&str>
gid.gid();           // &Gid
gid.to_string();     // "gid://my-app/post/1"
gid.to_param();      // "Z2lkOi8vbXktYXBwL3Bvc3QvMQ", the URI in base64 without trailing `=`
```

- `parse` tries the URI first, then the base64 form. If neither parses, it returns the URI's `GidError`.
- `to_param` is standard base64 (PHP's `base64_encode`) with the trailing `=` removed. Parsing accepts it with or
  without padding. (PHP's `repadGid` never actually pads, so PHP relies on a lenient decoder. We decode unpadded input
  on purpose.)
- `GlobalId` implements `Display`, `PartialEq`, `Eq`, `Hash`, `Clone` and `Debug`.

### 4.1 Creating one from a model

```rust
use globalid::GlobalIdentification;

let gid = post.to_global_id();                         // gid://my-app/post/1
let gid = post.to_gid();                               // alias
let gid = post.to_global_id().with_param("tenant", "acme");
let gid = post.to_global_id().with_app("billing")?;    // Result: the app name is validated
```

- `GlobalIdentification` has a blanket impl for every `M: Model`, like turbo's `DomId`.
- The model name is the model's **morph name**, `M::META.morph` (`post` for `Post`, set with `#[model(morph = "..")]`).
  The id is `M::META.key.get(self).to_string()`.
- PHP writes `getMorphClass()`, which is `App\Models\Post` unless the PHP app has a morph map. GIDs made by a PHP app
  only resolve in Rust if that app used a morph map with the same aliases. The docs call this out.
- The app comes from [the config](#22-configuration), read with `laravel::config()`, so creating one is synchronous.
  `GlobalId::app_name()` returns it, like PHP's `GlobalId::appName()`. `to_global_id()` panics outside the
  application, and for a model whose key is empty. The boot check rules out an invalid app name.
- `to_gid()` and `to_sgid()` are default methods that call the full names. Their rustdoc says they're aliases.

---

## 5. Locating models

```rust
let post: Option<Post> = gid.locate::<Post>().await?;
let post: Option<Post> = GlobalId::find::<Post>(&raw).await?;   // parse + locate
```

### 5.1 The `Locate` trait

```rust
pub trait Locate: Sized + Send + 'static {
    /// Whether a Global ID with this model name can hold a `Self`.
    fn accepts(model_name: &str) -> bool;

    /// Loads the value the Global ID points to.
    fn locate(gid: &GlobalId) -> impl Future<Output = laravel::Result<Option<Self>>> + Send;

    /// Loads many at once, in the order given. Defaults to calling `locate` for each one.
    fn locate_many(gids: &[&GlobalId]) -> impl Future<Output = laravel::Result<Vec<Option<Self>>>> + Send { .. }
}
```

- It has a blanket impl for every `M: Model`. `accepts` compares against `M::META.morph`, `locate` calls `M::find(key)`,
  and `locate_many` makes one `M::find_many(keys)` call. A generic `M: Model` has no `query()` (the `#[model]` macro
  generates it on each struct), so the impl calls `laravel::model::__query::<M>()`, the hidden function every
  generated `query()` calls.
- `#[globalid::locatable]` implements it for `#[morph]` enums ([§8](#8-locating-morph-enums)).
- **Key parsing:** the id in the URI is a string, and `ModelKey` has no `FromStr`. The id is deserialized as a JSON
  string first (`"abc"` → `String`, `Uuid`, `Ulid`), then parsed as a JSON number (`1` → `i64`). A number only counts
  when it formats back to the same id, so `01` and ` 1` don't find the model whose key is `1`. An id that parses as
  neither means the GID can't point at a `Self`, so the result is `Ok(None)`.

### 5.2 What `locate` returns

| Situation | Result |
| --- | --- |
| The record exists | `Ok(Some(model))` |
| The record doesn't exist | `Ok(None)` |
| The GID's model name isn't one `T` accepts | `Ok(None)` (this replaces PHP's `only`) |
| The raw string doesn't parse (`find` only) | `Ok(None)` |
| The GID's app isn't ours and has no locator ([§9](#9-custom-app-locators)) | `Err(Error::UnknownApp)` |
| The database fails | `Err(..)` |

Input that comes from users, such as an id in a form, ends up as `None`, never as a 500. Only configuration mistakes
and infrastructure failures are errors.

---

## 6. `SignedGlobalId`

A Global ID signed with the application's key, carrying a purpose and an optional expiration.

```rust
let sgid = post.to_signed_global_id();                   // purpose "default", expires per config
let sgid = post.to_sgid()
    .for_purpose("rich-text")
    .expires_in(7.days());                               // or .expires_at(ts), .never_expires()
let sgid = SignedGlobalId::new(gid);                     // sign a GlobalId you already have
let raw = sgid.to_string();                              // "eyJzZ2lkIjoi…--3f2a…"

let sgid = SignedGlobalId::parse(&raw)?;                 // purpose "default"
let sgid = SignedGlobalId::parse_for(&raw, "rich-text")?;

let post = sgid.locate::<Post>().await?;
let post = SignedGlobalId::find::<Post>(&raw).for_purpose("rich-text").await?;

sgid.global_id();     // &GlobalId
sgid.purpose();       // "rich-text"
sgid.expiration();    // Option<Timestamp>
```

- The builder methods (`for_purpose`, `expires_in`, `expires_at`, `never_expires`, plus `with_param` and `with_app`
  from `GlobalId`) take `self` and return `Self`. The setter is `for_purpose` (PHP's option is `for`) and the getters
  are `purpose()` and `expiration()`, because a Rust method can't be both a setter and a getter. `expires_in` works out the timestamp when it's called, from
  `laravel::now()`, as PHP does at construction.
- `to_param()` is the same as `to_string()`. The signed form is already URL-friendly enough for PHP's users, and
  staying byte-compatible matters more than base64url.
- `PartialEq` compares the GID and the purpose, as PHP's `equalsTo` does between two SGIDs.
- `find` returns `Find<T>`, a small builder that implements `IntoFuture`. Its only modifier is `.for_purpose(..)`. A missing, forged,
  expired or wrong-purpose SGID gives `Ok(None)`, as in [§5.2](#52-what-locate-returns).
- `parse` and `parse_for` return the precise reason (`InvalidSignature`, `Expired`, `WrongPurpose`, `Gid(..)`) for
  callers that need it.
- Signing happens in `Display`, so `to_string()` stays infallible. It panics when `APP_KEY` isn't set, the way
  `to_global_id()` panics outside the application. Verifying without any key gives `InvalidSignature`.

### 6.1 Wire format (PHP compatible)

```
base64(json) + "--" + hex(hmac_sha256(base64(json), key = signing_key + "signed_global_ids"))
```

- **JSON payload:** `{"sgid":"gid:\/\/my-app\/post\/1","purpose":"default","expires_at":"2026-12-04T12:00:00Z"}`.
  - The keys are in this order. `expires_at` is `null` when the SGID never expires.
  - It's encoded like PHP's `json_encode` with default flags: `/` is escaped as `\/`, and non-ASCII characters are
    written as `\uXXXX` (UTF-16 surrogate pairs past the BMP). This only matters for generating identical bytes.
    Verification signs the base64 string as received, so any valid JSON is accepted on the way in.
  - `expires_at` is UTC in `%Y-%m-%dT%H:%M:%SZ` (Carbon's `toIso8601ZuluString`). Parsing accepts any RFC 3339 timestamp.
- **base64:** standard alphabet with padding (PHP's `base64_encode`).
- **Splitting:** the token must split on `--` into exactly two parts, or it's an `InvalidSignature`.
- **Signing key:** PBKDF2-HMAC-SHA256 of the app key with salt `signed_global_ids`, 100 iterations, 64 hex characters
  of output (PHP's `hash_pbkdf2(.., 64)` without raw output, so 32 bytes, hex-encoded, used as text). A `base64:`
  prefix on `APP_KEY` is decoded first.
- **HMAC key:** the hex signing key followed by `signed_global_ids`, as text. The signature is lowercase hex.
- **Comparison:** constant time (`Mac::verify_slice` on the decoded signature).
- **Key rotation:** verification tries `config.app.key`, then each of `config.app.previous_keys` (`APP_PREVIOUS_KEYS`),
  deriving each previous key lazily, only when the current key fails. Signing always uses the current key.
- **Expiration:** an SGID whose `expires_at` is in the past (compared with `laravel::now()`, so tests can travel in
  time) is `Expired`.
- The verifier is a private type. Nothing outside the crate builds one.

---

## 7. Locating many

```rust
let posts: Vec<Post> = GlobalId::locate_many::<Post>(&gids).await?;
let posts: Vec<Post> = GlobalId::locate_many::<Post>(&gids).ignore_missing().await?;
let items: Vec<Attachable> = SignedGlobalId::locate_many::<Attachable>(&raws).for_purpose("rich-text").await?;
```

- It takes any iterator of `ToString` items: `GlobalId`s, `SignedGlobalId`s, or strings, by value or by reference.
  Each one is parsed from its string (signed: verified for the purpose, as PHP's `locateManySigned` does). Strings
  that don't parse, or SGIDs that don't verify, are skipped. This keeps the signatures to one type parameter
  (`locate_many::<Post>(&gids)`) and lets borrowed inputs be awaited.
- GIDs whose model name `T` doesn't accept are **skipped silently** (this replaces PHP's `only`).
- The results come back **in input order**.
- Lookups are grouped by **app**, and each group goes to that app's locator ([§9](#9-custom-app-locators)). The PHP
  package used the first GID's locator for all of them. Within our own app, `T::locate_many` makes one query per model.
- **Missing records:** by default, any GID whose record is missing fails the whole call with `Error::ModelNotFound`.
  With `.ignore_missing()`, missing records are left out, so the `Vec` is shorter. The PHP package returned `null`
  entries instead. A `Vec<T>` with no holes reads better in Rust.
- The builders, `LocateMany<T>` and `LocateManySigned<T>`, implement `IntoFuture`. Their modifiers are `.ignore_missing()` and, for signed IDs, `.for_purpose(..)`.

---

## 8. Locating `#[morph]` enums

Rich Text attachments can be any of several models. The `#[morph]` enum that already lists them becomes the target type:

```rust
#[morph]
#[globalid::locatable]
pub enum Attachable {
    Post(Post),
    Image(Image),
}

let attachable = SignedGlobalId::find::<Attachable>(&raw).for_purpose("rich-text").await?;
```

- `#[globalid::locatable]` reads the enum's variants and generates `impl Locate for Attachable`:
  - `accepts` matches any variant model's `META.morph`.
  - `locate` dispatches on the model name, calls that model's `Locate::locate`, and wraps the result in the variant.
  - `locate_many` groups by model name, makes one `find_many` per model, and puts the results back in input order.
- It works whichever order the two attributes appear in. Every variant must hold exactly one model.
- The generated code stays small: each variant is one call to hidden helpers in `globalid::__private`, which group the
  Global IDs by model and put the results back in place.
- **Why our own attribute:** the framework has no public way to load a `#[morph]` enum's variant from a morph name and a
  key. The only loader is the hidden `Morph::__VARIANTS[..].load(..)`, which needs internal connection types. If the
  framework ever adds a public loader (for example `MorphKey::<E>::find()`), the attribute can turn into a blanket
  `impl<E: Morph> Locate for E` and be deprecated.

---

## 9. Custom app locators

A GID whose app isn't ours, such as `gid://billing/customer/42`, needs a locator that knows where that app's records live.

```rust
pub trait Locator<T: Send + 'static>: Send + Sync + 'static {
    fn locate(&self, gid: &GlobalId) -> impl Future<Output = laravel::Result<Option<T>>> + Send;

    /// Defaults to calling `locate` for each GID.
    fn locate_many(&self, gids: &[&GlobalId]) -> impl Future<Output = laravel::Result<Vec<Option<T>>>> + Send;
}

struct BillingLocator { client: BillingClient }

impl Locator<Customer> for BillingLocator {
    async fn locate(&self, gid: &GlobalId) -> laravel::Result<Option<Customer>> {
        self.client.customer(gid.model_id()).await
    }
}
```

- Locators are stored in `Locators`, a singleton the provider registers, keyed by **(app, target type)**: the
  lowercased app name and `TypeId::of::<T>()`. Internally each one is boxed behind an object-safe adapter. Users never
  see `BoxFuture`.
- Applications register theirs by replacing the service in `with_services` (an application's services register after
  every package's, so this replaces the empty `Locators` the provider registers):

  ```rust
  .with_services(|app| {
      app.instance(globalid::Locators::new().add::<Customer>("billing", BillingLocator::new()));
  })
  ```

  `add` validates the app name and panics with a clear message on an invalid one, like a bad route definition.
- **Resolution** for `gid.locate::<T>()` and each `locate_many` group:
  0. If `T` doesn't accept the GID's model name, the result is `None` (in `locate_many`, the GID is skipped).
  1. If a locator is registered for `(gid.app(), T)`, use it. This works even for our own app, as in PHP.
  2. Otherwise, if `gid.app()` is our app, use `T: Locate`.
  3. Otherwise, return `Err(Error::UnknownApp(app))`.
- Because of (2), `locate::<T>()` requires `T: Locate` only when it falls through to the base locator. In practice the
  bound is `T: Locate` on the method. A target type that only ever comes from a custom locator can implement `Locate`
  with `accepts` returning `true` and `locate` returning `Ok(None)`. A small `globalid::remote!`-style helper can be
  added later if that turns out to be common.

---

## 10. Errors

```rust
#[derive(Debug, thiserror::Error, Status)]
#[non_exhaustive]
pub enum Error {
    #[error("Invalid GlobalID: {0}")]       Gid(#[from] GidError),
    #[error("Invalid app name \"{0}\". Must be alphanumeric and not contain underscores.")]
                                            InvalidApp(String),
    #[error("The signed GlobalID's signature is invalid.")]   InvalidSignature,
    #[error("The signed GlobalID has expired.")]              Expired,
    #[error("The signed GlobalID is for another purpose.")]   WrongPurpose,
    #[error("No locator is registered for the app \"{0}\".")] UnknownApp(String),
    #[status(404)]
    #[error("Couldn't find every model passed to locate_many.")] ModelNotFound,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum GidError { BadUri, InvalidHost, MissingPath, MissingModelId }
```

- `Error` converts into `laravel::Error` with `?`. `ModelNotFound` renders as a 404, like `find_or_fail`. Everything
  else is a 500, because it's a bug or a configuration problem, not bad input ([§5.2](#52-what-locate-returns)).

---

## 11. Testing

- Integration tests under `tests/`, one file per area, with a shared `tests/common/mod.rs` that has `configure()` and
  `create()` per the [package testing guide](https://laravel.com/rust/docs/packages#testing-packages), SQLite, and
  migrations for the test models (`people`, `people_uuid`, `posts`, `images`).
- The PHP test suites that cover kept features are ported. Each Rust test names the PHP test it ports in a comment
  when the names differ:
  - `URI/*` → `tests/gid.rs`
  - `GlobalIdTest`, `GlobalIdCreationTest`, `GlobalIdentificationTest` → `tests/global_id.rs`
  - `GlobalLocatorTest` → `tests/locate.rs`, `tests/locate_many.rs`, `tests/locators.rs`
  - `SignedGlobalId*Test`, `Verifier*Test` → `tests/signed.rs`
- **Compatibility fixtures:** SGIDs and GIDs generated by the PHP package with a fixed `APP_KEY`, previous keys and
  frozen time, checked into `tests/fixtures/`. Rust must verify them, and must produce byte-identical output for the
  same inputs. The script that generated them is committed next to them.
- Time-dependent tests use the framework's clock helpers, never `sleep`.

---

## 12. Delivery plan

The work lands as a **stack of pull requests** managed with `gh stack`, rooted on `0.x`. Each PR builds on the one
below it, is reviewable alone, and passes `cargo fmt --check`, `cargo clippy --all-targets -D warnings` and
`cargo test` on its own. Each PR description lists the SPEC sections it implements.

| # | Branch | Delivers | Sections |
| --- | --- | --- | --- |
| 1 | `spec` | Library scaffold, CI, license, this document | 1, 2.1, 12 |
| 2 | `gid` | `Gid`: parsing, formatting, params, app-name validation, PHP url encoding, `GidError` | 3, 10 (partial) |
| 3 | `global-id` | `GlobalIdConfig`, `GlobalIdServiceProvider` with the boot check, `GlobalId`, `GlobalIdentification` (`to_global_id`, `to_gid`), base64 `to_param` | 2.2, 2.3, 4 |
| 4 | `locate` | `Locate` with the `Model` impl, key parsing, `locate`, `GlobalId::find` | 5 |
| 5 | `signed-global-id` | Verifier, PBKDF2, `SignedGlobalId`, purpose, expiration, key rotation, `to_signed_global_id`, `to_sgid`, PHP fixtures | 6 |
| 6 | `locate-many` | `locate_many` and `.ignore_missing()`, plain and signed | 7 |
| 7 | `locatable` | `globalid-laravel-macros`, `#[globalid::locatable]` | 8 |
| 8 | `locators` | `Locator<T>`, `Locators`, app resolution, `UnknownApp` | 9 |
| 9 | `docs` | README and `docs/`, compiled as doctests | — |

When a later PR shows that an earlier decision was wrong, the fix goes into the PR that owns the code (navigate down,
commit, `gh stack rebase --upstack`), and this document is updated in the same commit.

---

## 13. Later

Not needed for Rich Text, and left out until something asks for them:

- `Serialize`/`Deserialize` for `GlobalId` and `SignedGlobalId` (for queued jobs).
- Template helpers (`{{ sgid(post) }}`).
- Route model binding from an SGID.
- A public `Model::query()` (or `find`) upstream in the framework, so the `Model` impl of `Locate` stops calling the
  hidden `__query` ([§5.1](#51-the-locate-trait)).
- A public morph loader upstream in the framework, which would retire `#[globalid::locatable]` ([§8](#8-locating-morph-enums)).
