# Locating

## Locating a model

`locate` loads the model a Global ID points to. The type you ask for says which models you accept: a Global ID of
another model gives `None`, like a Global ID of a record that's gone.

```rust,no_run
# use laravel::model::model;
# #[model] pub struct Post { pub id: i64, pub title: String }
# async fn example(gid: globalid::GlobalId, raw: &str) -> laravel::Result<()> {
use globalid::GlobalId;

let post: Option<Post> = gid.locate::<Post>().await?;
let post: Option<Post> = GlobalId::find::<Post>(raw).await?;    // parses and locates
# Ok(()) }
```

`GlobalId::find` also gives `None` for a string that isn't a Global ID, so input from users never turns into an error.
What does return an error is a database failure, or a Global ID of another app with no [locator](#custom-app-locators).

## Locating many

`locate_many` loads many Global IDs at once, in the order given, with one query per model:

```rust,no_run
# use laravel::model::model;
# #[model] pub struct Post { pub id: i64, pub title: String }
# async fn example(gids: Vec<String>, tokens: Vec<String>) -> laravel::Result<()> {
use globalid::{GlobalId, SignedGlobalId};

let posts: Vec<Post> = GlobalId::locate_many::<Post>(&gids).await?;
let posts: Vec<Post> = SignedGlobalId::locate_many::<Post>(&tokens).for_purpose("sharing").await?;
# Ok(()) }
```

Strings that aren't Global IDs, tokens that don't verify, and Global IDs of other models are skipped. When a Global ID
points to a record that's gone, `locate_many` fails with `Error::ModelNotFound`, which responds with a `404`. Call
`ignore_missing()` to leave those out instead:

```rust,no_run
# use laravel::model::model;
# #[model] pub struct Post { pub id: i64, pub title: String }
# async fn example(gids: Vec<String>) -> laravel::Result<()> {
# use globalid::GlobalId;
let posts: Vec<Post> = GlobalId::locate_many::<Post>(&gids).ignore_missing().await?;
# Ok(()) }
```

## Locating any of several models

When a Global ID may point to any of several models, such as the attachments of rich text, list them in a
[`#[morph]` enum](https://laravel.com/rust/docs/model-relationships#polymorphic-relationships) and add
`#[globalid::locatable]`. The enum can then be the type you locate:

```rust,no_run
# use laravel::model::{model, morph};
# #[model] pub struct Post { pub id: i64, pub title: String }
# #[model] pub struct Image { pub id: i64, pub path: String }
# async fn example(token: &str, tokens: Vec<String>) -> laravel::Result<()> {
use globalid::SignedGlobalId;

#[morph]
#[globalid::locatable]
pub enum Attachable {
    Post(Post),
    Image(Image),
}

match SignedGlobalId::find::<Attachable>(token).for_purpose("attachable").await? {
    Some(Attachable::Post(post)) => { /* ... */ }
    Some(Attachable::Image(image)) => { /* ... */ }
    None => { /* the token doesn't verify, or the record is gone */ }
}

let attachables = SignedGlobalId::locate_many::<Attachable>(&tokens).for_purpose("attachable").await?;
# Ok(()) }
```

A Global ID points to the variant whose model's morph name it names. `locate_many` still makes one query per model.

## Locating types that aren't models

Anything can be located by implementing `Locate`:

```rust,no_run
use globalid::{GlobalId, Locate};

pub struct Weekday(u8);

impl Locate for Weekday {
    fn accepts(model_name: &str) -> bool {
        model_name == "weekday"
    }

    async fn locate(gid: &GlobalId) -> laravel::Result<Option<Self>> {
        Ok(gid.model_id().parse().ok().filter(|day| (1..=7).contains(day)).map(Weekday))
    }
}
```

`Locate::locate_many` locates one at a time unless you implement it too.

## Custom app locators

Global IDs of another app, such as `gid://billing/customer/42`, need a locator that knows where that app's records
live. Implement `Locator` for the type it loads:

```rust,no_run
# #[derive(Clone)] pub struct BillingClient;
# impl BillingClient { async fn customer(&self, _: &str) -> laravel::Result<Option<Customer>> { Ok(None) } }
# pub struct Customer;
# impl globalid::Locate for Customer {
#     fn accepts(name: &str) -> bool { name == "customer" }
#     async fn locate(_: &globalid::GlobalId) -> laravel::Result<Option<Self>> { Ok(None) }
# }
use globalid::{GlobalId, Locator};

pub struct BillingLocator {
    client: BillingClient,
}

impl Locator<Customer> for BillingLocator {
    async fn locate(&self, gid: &GlobalId) -> laravel::Result<Option<Customer>> {
        self.client.customer(gid.model_id()).await
    }
}
```

Then register it for the app in `src/app.rs`, replacing the empty `Locators` that the service provider registers:

```rust,no_run
# #[derive(Clone)] pub struct BillingClient;
# pub struct Customer;
# impl globalid::Locate for Customer {
#     fn accepts(name: &str) -> bool { name == "customer" }
#     async fn locate(_: &globalid::GlobalId) -> laravel::Result<Option<Self>> { Ok(None) }
# }
# pub struct BillingLocator { client: BillingClient }
# impl globalid::Locator<Customer> for BillingLocator {
#     async fn locate(&self, _: &globalid::GlobalId) -> laravel::Result<Option<Customer>> { Ok(None) }
# }
use globalid::Locators;
use laravel::Application;

Application::configure()
    .with_services(|app| {
        app.instance(Locators::new().add::<Customer>("billing", BillingLocator { client: BillingClient }));
    });
```

`locate`, `find` and `locate_many` use the locator registered for a Global ID's app and the type you ask for. App names
compare case-insensitively. `locate_many` sends each app's Global IDs to its locator in one `Locator::locate_many` call.
The type still has to accept the Global ID's model name, so a type that only comes from a locator implements `Locate`
with an `accepts` and a `locate` that returns `None`, as above.
