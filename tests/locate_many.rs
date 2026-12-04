//! Ports the `locateMany` and `locateManySigned` cases of the PHP package's `GlobalLocatorTest`.
//! Mixed models come with `#[globalid::locatable]`, and are tested there.

mod common;

use globalid::{Error, GlobalId, GlobalIdentification, Locate, SignedGlobalId};
use laravel::model::{create, model};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

#[model(table = "people")]
pub struct Person {
    pub id: i64,
    pub name: String,
}

#[model(table = "people", morph = "member")]
pub struct Member {
    pub id: i64,
    pub name: String,
}

async fn people() -> (Person, Person) {
    (
        create!(Person { name: "Taylor" }).await.unwrap(),
        create!(Person { name: "Jess" }).await.unwrap(),
    )
}

fn ids(people: &[Person]) -> Vec<i64> {
    people.iter().map(|person| person.id).collect()
}

#[laravel::test(app = common::create)]
async fn by_many_gids_of_one_class(_app: Application) {
    let (taylor, jess) = people().await;

    let found = GlobalId::locate_many::<Person>([taylor.to_global_id(), jess.to_global_id()])
        .await
        .unwrap();

    assert_eq!(ids(&found), [taylor.id, jess.id]);
}

#[laravel::test(app = common::create)]
async fn keeps_the_order_given(_app: Application) {
    let (taylor, jess) = people().await;
    let gids = [jess.to_global_id(), taylor.to_global_id(), jess.to_global_id()];

    let found = GlobalId::locate_many::<Person>(&gids).await.unwrap();

    assert_eq!(ids(&found), [jess.id, taylor.id, jess.id]);
}

#[laravel::test(app = common::create)]
async fn by_many_strings(_app: Application) {
    let (taylor, jess) = people().await;
    let gids = [
        taylor.to_global_id().to_string(),
        "not a gid".to_owned(),
        jess.to_global_id().to_param(),
    ];

    let found = GlobalId::locate_many::<Person>(&gids).await.unwrap();

    assert_eq!(ids(&found), [taylor.id, jess.id]);
}

#[laravel::test(app = common::create)]
async fn skips_global_ids_of_other_models(_app: Application) {
    let (taylor, jess) = people().await;
    let member = create!(Member { name: "Abigail" }).await.unwrap();

    let found = GlobalId::locate_many::<Person>([taylor.to_global_id(), member.to_global_id(), jess.to_global_id()])
        .await
        .unwrap();

    assert_eq!(ids(&found), [taylor.id, jess.id]);
}

#[laravel::test(app = common::create)]
async fn by_many_with_one_record_missing(_app: Application) {
    let (taylor, _) = people().await;
    let gids = [taylor.to_global_id().to_string(), "gid://laravel/person/404".to_owned()];

    let error = GlobalId::locate_many::<Person>(&gids).await.unwrap_err();

    assert!(
        matches!(error.downcast_ref::<Error>(), Some(Error::ModelNotFound)),
        "{error}"
    );
}

#[laravel::test(app = common::create)]
async fn by_many_with_one_record_missing_can_ignore(_app: Application) {
    let (taylor, jess) = people().await;
    let gids = [
        taylor.to_global_id().to_string(),
        "gid://laravel/person/404".to_owned(),
        jess.to_global_id().to_string(),
    ];

    let found = GlobalId::locate_many::<Person>(&gids).ignore_missing().await.unwrap();

    assert_eq!(ids(&found), [taylor.id, jess.id]);
}

#[laravel::test(app = common::create)]
async fn nothing_to_locate(_app: Application) {
    let none: [GlobalId; 0] = [];

    assert!(GlobalId::locate_many::<Person>(none).await.unwrap().is_empty());
    assert!(GlobalId::locate_many::<Person>(["nope"]).await.unwrap().is_empty());
}

#[laravel::test(app = common::create)]
async fn locating_many_gids_with_unknown_app_fails(_app: Application) {
    let (taylor, _) = people().await;
    let gids = [taylor.to_global_id().to_string(), "gid://foo/person/1".to_owned()];

    let error = GlobalId::locate_many::<Person>(&gids).await.unwrap_err();

    assert!(matches!(error.downcast_ref::<Error>(), Some(Error::UnknownApp(app)) if app == "foo"));
}

// Signed

#[laravel::test(app = common::create)]
async fn by_many_sgids_of_one_class(_app: Application) {
    let (taylor, jess) = people().await;
    let sgids = [taylor.to_signed_global_id(), jess.to_signed_global_id()];

    let found = SignedGlobalId::locate_many::<Person>(&sgids).await.unwrap();

    assert_eq!(ids(&found), [taylor.id, jess.id]);
}

#[laravel::test(app = common::create)]
async fn by_many_sgid_strings_for_a_purpose(_app: Application) {
    let (taylor, jess) = people().await;
    let tokens = [
        taylor.to_signed_global_id().for_purpose("adoption").to_string(),
        jess.to_signed_global_id().to_string(),
        "not a token".to_owned(),
        jess.to_signed_global_id().for_purpose("adoption").to_string(),
    ];

    let found = SignedGlobalId::locate_many::<Person>(&tokens)
        .for_purpose("adoption")
        .await
        .unwrap();
    assert_eq!(ids(&found), [taylor.id, jess.id]);

    let found = SignedGlobalId::locate_many::<Person>(&tokens).await.unwrap();
    assert_eq!(ids(&found), [jess.id]);
}

#[laravel::test(app = common::create)]
async fn by_many_sgids_skips_expired_ones(app: Application) {
    let (taylor, jess) = people().await;
    let tokens = [
        taylor.to_signed_global_id().expires_in(1.hour()).to_string(),
        jess.to_signed_global_id().never_expires().to_string(),
    ];

    app.travel(2.hours());

    assert_eq!(
        ids(&SignedGlobalId::locate_many::<Person>(&tokens).await.unwrap()),
        [jess.id]
    );
}

#[laravel::test(app = common::create)]
async fn by_many_sgids_with_one_record_missing(_app: Application) {
    let (taylor, jess) = people().await;
    let missing = SignedGlobalId::new(GlobalId::parse("gid://laravel/person/404").unwrap());
    let sgids = [taylor.to_signed_global_id(), missing, jess.to_signed_global_id()];

    assert!(SignedGlobalId::locate_many::<Person>(&sgids).await.is_err());

    let found = SignedGlobalId::locate_many::<Person>(&sgids)
        .ignore_missing()
        .await
        .unwrap();
    assert_eq!(ids(&found), [taylor.id, jess.id]);
}

// Locating types that aren't models (`can_locate_many_non_models`)

#[derive(Debug, PartialEq)]
struct Weekday(u8);

impl Locate for Weekday {
    fn accepts(model_name: &str) -> bool {
        model_name == "weekday"
    }

    async fn locate(gid: &GlobalId) -> laravel::Result<Option<Self>> {
        Ok(gid
            .model_id()
            .parse()
            .ok()
            .filter(|day| (1..=7).contains(day))
            .map(Weekday))
    }
}

#[laravel::test(app = common::create)]
async fn can_locate_non_models(_app: Application) {
    assert_eq!(
        GlobalId::find::<Weekday>("gid://laravel/weekday/3").await.unwrap(),
        Some(Weekday(3))
    );
    assert_eq!(
        GlobalId::find::<Weekday>("gid://laravel/weekday/9").await.unwrap(),
        None
    );
}

#[laravel::test(app = common::create)]
async fn can_locate_many_non_models(_app: Application) {
    let gids = [
        "gid://laravel/weekday/1",
        "gid://laravel/weekday/9",
        "gid://laravel/weekday/7",
    ];

    assert!(GlobalId::locate_many::<Weekday>(gids).await.is_err());
    assert_eq!(
        GlobalId::locate_many::<Weekday>(gids).ignore_missing().await.unwrap(),
        [Weekday(1), Weekday(7)]
    );
}
