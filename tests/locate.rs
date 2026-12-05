//! Ports the single-ID parts of the PHP package's `GlobalLocatorTest`. The `only` option became the
//! type parameter of `locate::<T>()`.

mod common;

use globalid::{Error, GlobalId, GlobalIdentification};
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

#[model(table = "people_handle")]
pub struct PersonHandle {
    pub id: String,
    pub name: String,
}

#[model(table = "people", morph = "member")]
pub struct Member {
    pub id: i64,
    pub name: String,
}

async fn person() -> Person {
    create!(Person { name: "Taylor" }).await.unwrap()
}

#[laravel::test(app = common::create)]
async fn by_gid(_app: Application) {
    let person = person().await;

    let found: Person = person.to_global_id().locate().await.unwrap().unwrap();

    assert_eq!(found.id, person.id);
}

#[laravel::test(app = common::create)]
async fn by_gid_of_another_model_returns_none(_app: Application) {
    let gid = person().await.to_global_id();

    assert!(gid.locate::<PersonUuid>().await.unwrap().is_none());
    assert!(gid.locate::<Member>().await.unwrap().is_none());
}

#[laravel::test(app = common::create)]
async fn by_gid_with_custom_morph_name(_app: Application) {
    let member = create!(Member { name: "Taylor" }).await.unwrap();
    let gid = member.to_global_id();

    assert_eq!(gid.to_string(), format!("gid://laravel/member/{}", member.id));
    assert_eq!(gid.locate::<Member>().await.unwrap().unwrap().id, member.id);
    assert!(gid.locate::<Person>().await.unwrap().is_none());
}

#[laravel::test(app = common::create)]
async fn by_gid_with_uuid_and_string_keys(_app: Application) {
    let uuid = create!(PersonUuid { name: "Taylor" }).await.unwrap();
    let handle = create!(PersonHandle {
        id: "Taylor Otwell/1",
        name: "Taylor",
    })
    .await
    .unwrap();

    let found: PersonUuid = uuid.to_global_id().locate().await.unwrap().unwrap();
    assert_eq!(found.id, uuid.id);

    let gid = handle.to_global_id();
    assert_eq!(gid.to_string(), "gid://laravel/person_handle/Taylor+Otwell%2F1");

    let found: PersonHandle = gid.locate().await.unwrap().unwrap();
    assert_eq!(found.id, handle.id);
}

#[laravel::test(app = common::create)]
async fn by_gid_string(_app: Application) {
    let person = person().await;

    let found = GlobalId::find::<Person>(&person.to_global_id().to_string())
        .await
        .unwrap();

    assert_eq!(found.unwrap().id, person.id);
}

#[laravel::test(app = common::create)]
async fn by_to_param(_app: Application) {
    let person = person().await;

    let found = GlobalId::find::<Person>(&person.to_global_id().to_param())
        .await
        .unwrap();

    assert_eq!(found.unwrap().id, person.id);
}

#[laravel::test(app = common::create)]
async fn by_non_gid_returns_none(_app: Application) {
    assert!(GlobalId::find::<Person>("This is not a GID").await.unwrap().is_none());
}

#[laravel::test(app = common::create)]
async fn by_invalid_gid_uri_returns_none(_app: Application) {
    for gid in [
        "http://app/Person/1",
        "gid://Person/1",
        "gid://app/Person",
        "gid://app/Person/1/2",
    ] {
        assert!(GlobalId::find::<Person>(gid).await.unwrap().is_none(), "{gid}");
    }
}

#[laravel::test(app = common::create)]
async fn missing_records_return_none(_app: Application) {
    assert!(
        GlobalId::find::<Person>("gid://laravel/person/404")
            .await
            .unwrap()
            .is_none()
    );
}

#[laravel::test(app = common::create)]
async fn model_ids_that_cant_be_keys_return_none(_app: Application) {
    person().await;

    for gid in [
        "gid://laravel/person/abc",
        "gid://laravel/person/01",
        "gid://laravel/person_uuid/1",
    ] {
        assert!(GlobalId::find::<Person>(gid).await.unwrap().is_none(), "{gid}");
        assert!(GlobalId::find::<PersonUuid>(gid).await.unwrap().is_none(), "{gid}");
    }
}

#[laravel::test(app = common::create)]
async fn locating_gid_with_unknown_app_fails(_app: Application) {
    let gid = GlobalId::parse("gid://foo/person/1").unwrap();

    let error = gid.locate::<Person>().await.unwrap_err();

    assert!(error.is::<Error>(), "{error}");
    assert!(matches!(error.downcast_ref::<Error>(), Some(Error::UnknownApp(app)) if app == "foo"));
    assert!(GlobalId::find::<Person>("gid://foo/person/1").await.is_err());
}

#[laravel::test(app = common::create)]
async fn locating_gid_with_current_app_is_case_insensitive(_app: Application) {
    let person = person().await;

    let found = GlobalId::find::<Person>(&format!("gid://LaRaVeL/person/{}", person.id))
        .await
        .unwrap();

    assert_eq!(found.unwrap().id, person.id);
}
