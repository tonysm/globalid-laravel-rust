//! Ports the parts of the PHP package's `GlobalIdTest`, `GlobalIdCreationTest` and
//! `GlobalIdentificationTest` that don't locate models.

mod common;

use globalid::{Error, GidError, GlobalId, GlobalIdConfig, GlobalIdentification};
use laravel::model::{create, model};
use laravel::str::Uuid;
use laravel::testing::prelude::*;

#[model(table = "people")]
pub struct Person {
    pub id: i64,
    pub name: String,
}

#[model(table = "people_uuid")]
pub struct PersonUuid {
    pub id: Uuid,
    pub name: String,
}

#[model(table = "people", morph = "person-with-alias")]
pub struct PersonWithAlias {
    pub id: i64,
    pub name: String,
}

const UUID: &str = "8d618861-964f-4fdd-a636-5af844fa92ee";

async fn person() -> Person {
    create!(Person { name: "Taylor" }).await.unwrap()
}

async fn person_uuid() -> PersonUuid {
    create!(PersonUuid {
        id: UUID.parse::<Uuid>().unwrap(),
        name: "Taylor",
    })
    .await
    .unwrap()
}

#[laravel::test(app = common::create)]
async fn to_string(_app: Application) {
    assert_eq!(person().await.to_global_id().to_string(), "gid://laravel/person/1");
    assert_eq!(
        person_uuid().await.to_global_id().to_string(),
        format!("gid://laravel/person_uuid/{UUID}")
    );
}

#[laravel::test(app = common::create)]
async fn to_params(_app: Application) {
    assert_eq!(
        person().await.to_global_id().to_param(),
        "Z2lkOi8vbGFyYXZlbC9wZXJzb24vMQ"
    );

    // The PHP package's `to_params`, whose model name is `Tonysm\GlobalId\Tests\Stubs\Models\Person`...
    let param = "Z2lkOi8vbGFyYXZlbC9Ub255c20lNUNHbG9iYWxJZCU1Q1Rlc3RzJTVDU3R1YnMlNUNNb2RlbHMlNUNQZXJzb24vMQ";
    let php = GlobalId::parse(param).unwrap();

    assert_eq!(php.model_name(), r"Tonysm\GlobalId\Tests\Stubs\Models\Person");
    assert_eq!(php.to_param(), param);
}

#[laravel::test(app = common::create)]
async fn model_id_and_name(_app: Application) {
    let person = person().await.to_global_id();
    let person_uuid = person_uuid().await.to_global_id();

    assert_eq!(person.model_id(), "1");
    assert_eq!(person.model_name(), "person");
    assert_eq!(person_uuid.model_id(), UUID);
    assert_eq!(person_uuid.model_name(), "person_uuid");
}

#[laravel::test(app = common::create)]
async fn uses_morph_names(_app: Application) {
    let person = create!(PersonWithAlias { name: "Taylor" }).await.unwrap();

    assert_eq!(person.to_global_id().to_string(), "gid://laravel/person-with-alias/1");
}

#[laravel::test(app = common::create)]
async fn app_option(_app: Application) {
    let person = person().await;

    assert_eq!(
        person.to_global_id().with_app("foo").unwrap().to_string(),
        "gid://foo/person/1"
    );
    assert!(matches!(
        person.to_global_id().with_app("foo_bar"),
        Err(Error::InvalidApp(app)) if app == "foo_bar"
    ));
}

#[laravel::test(app = common::create)]
async fn equality(_app: Application) {
    let taylor = person().await;
    let jess = create!(Person { name: "Jess" }).await.unwrap();

    assert_eq!(taylor.to_global_id(), taylor.to_global_id());
    assert_ne!(taylor.to_global_id(), jess.to_global_id());
    assert_eq!(
        GlobalId::parse("gid://app/model/id").unwrap(),
        GlobalId::parse("gid://app/model/id").unwrap()
    );
}

#[laravel::test(app = common::create)]
async fn param_parsing(_app: Application) {
    let gid = person().await.to_global_id();

    assert_eq!(GlobalId::parse(&gid.to_param()).unwrap(), gid);
    assert_eq!(gid.to_param().parse::<GlobalId>().unwrap(), gid);
}

#[test]
fn parses_padded_base64() {
    // PHP's `base64_encode` pads, and callers may pass that along...
    let gid = GlobalId::parse("Z2lkOi8vbGFyYXZlbC9wZXJzb24vMQ==").unwrap();

    assert_eq!(gid.to_string(), "gid://laravel/person/1");
}

#[test]
fn invalid_input_returns_the_uri_error() {
    assert_eq!(GlobalId::parse("not a gid"), Err(GidError::BadUri));
    assert_eq!(GlobalId::parse("gid://laravel/person"), Err(GidError::MissingModelId));
}

#[laravel::test(app = common::create)]
async fn custom_params(_app: Application) {
    let gid = person().await.to_global_id().with_param("hello", "world");

    assert_eq!(gid.param("hello"), Some("world"));
    assert_eq!(gid.param("app"), None);
    assert_eq!(
        GlobalId::parse("gid://laravel/person/1?hello=world")
            .unwrap()
            .param("hello"),
        Some("world")
    );
}

#[laravel::test(app = common::create)]
async fn creates_a_global_id_from_a_model(_app: Application) {
    let person = person().await;

    assert_eq!(person.to_global_id(), person.to_gid());
    assert_eq!(
        person.to_global_id().with_param("some", "param"),
        person.to_gid().with_param("some", "param")
    );
    assert_ne!(person.to_global_id(), person.to_global_id().with_param("some", "param"));
}

// The app name comes from GLOBALID_APP_NAME, then APP_NAME, as a slug...

fn rich_text_laravel() -> Application {
    common::configure()
        .with_env("GLOBALID_APP_NAME", "Rich Text Laravel")
        .create()
}

fn without_globalid_app_name() -> Application {
    common::configure()
        .with_config(|config, _| {
            config.section_mut::<GlobalIdConfig>().app_name = None;
            config.app.name = "My Café App".to_owned();
        })
        .create()
}

#[laravel::test(app = rich_text_laravel)]
async fn slugs_the_app_name(_app: Application) {
    assert_eq!(GlobalId::app_name(), "rich-text-laravel");
    assert_eq!(person().await.to_global_id().app(), "rich-text-laravel");
}

#[laravel::test(app = without_globalid_app_name)]
async fn falls_back_to_the_app_name(_app: Application) {
    assert_eq!(GlobalId::app_name(), "my-cafe-app");
}

#[tokio::test]
async fn an_invalid_app_name_fails_the_boot() {
    let app = common::configure().with_env("GLOBALID_APP_NAME", "!!!").create();

    let error = app.boot().await.unwrap_err();

    assert!(error.to_string().contains("Invalid app name"), "{error}");
}
