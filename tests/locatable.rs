//! `#[globalid::locatable]` on `#[morph]` enums. Ports the mixed-model cases of the PHP package's
//! `GlobalLocatorTest`, which relied on `Relation::getMorphedModel`.

mod common;

use globalid::{GlobalId, GlobalIdentification, Locate, SignedGlobalId};
use laravel::model::{create, model, morph};
use laravel::testing::prelude::*;

#[model(table = "people")]
pub struct Person {
    pub id: i64,
    pub name: String,
}

#[model]
pub struct Post {
    pub id: i64,
    pub title: String,
}

#[model(table = "people", morph = "member")]
pub struct Member {
    pub id: i64,
    pub name: String,
}

#[morph]
#[globalid::locatable]
pub enum Attachable {
    Person(Person),
    Post(Post),
}

/// The attribute also works below `#[morph]`.
#[globalid::locatable]
#[morph]
pub enum Publishable {
    Post(Post),
}

async fn records() -> (Person, Post, Post) {
    (
        create!(Person { name: "Taylor" }).await.unwrap(),
        create!(Post { title: "Hello" }).await.unwrap(),
        create!(Post { title: "World" }).await.unwrap(),
    )
}

fn names(attachables: &[Attachable]) -> Vec<String> {
    attachables
        .iter()
        .map(|attachable| match attachable {
            Attachable::Person(person) => format!("person {}", person.name),
            Attachable::Post(post) => format!("post {}", post.title),
        })
        .collect()
}

#[test]
fn accepts_the_morph_names_of_its_variants() {
    assert!(Attachable::accepts("person"));
    assert!(Attachable::accepts("post"));
    assert!(!Attachable::accepts("member"));
    assert!(Publishable::accepts("post"));
    assert!(!Publishable::accepts("person"));
}

#[laravel::test(app = common::create)]
async fn by_gid(_app: Application) {
    let (person, post, _) = records().await;

    let found = person.to_global_id().locate::<Attachable>().await.unwrap();
    assert!(matches!(found, Some(Attachable::Person(found)) if found.id == person.id));

    let found = GlobalId::find::<Attachable>(&post.to_global_id().to_string())
        .await
        .unwrap();
    assert!(matches!(found, Some(Attachable::Post(found)) if found.id == post.id));
}

#[laravel::test(app = common::create)]
async fn by_sgid(_app: Application) {
    let (_, post, _) = records().await;
    let token = post.to_signed_global_id().for_purpose("attachable").to_string();

    let found = SignedGlobalId::find::<Attachable>(&token)
        .for_purpose("attachable")
        .await
        .unwrap();
    assert!(matches!(found, Some(Attachable::Post(found)) if found.id == post.id));

    let found = SignedGlobalId::find::<Publishable>(&token)
        .for_purpose("attachable")
        .await
        .unwrap();
    assert!(matches!(found, Some(Publishable::Post(found)) if found.id == post.id));
}

#[laravel::test(app = common::create)]
async fn models_the_enum_doesnt_list_return_none(_app: Application) {
    let (person, _, _) = records().await;
    let member = create!(Member { name: "Abigail" }).await.unwrap();

    assert!(member.to_global_id().locate::<Attachable>().await.unwrap().is_none());
    assert!(person.to_global_id().locate::<Publishable>().await.unwrap().is_none());
    assert!(
        GlobalId::find::<Attachable>("gid://laravel/post/404")
            .await
            .unwrap()
            .is_none()
    );
}

#[laravel::test(app = common::create)]
async fn by_many_gids_of_mixed_classes(_app: Application) {
    let (person, hello, world) = records().await;
    let member = create!(Member { name: "Abigail" }).await.unwrap();
    let gids = [
        world.to_global_id(),
        person.to_global_id(),
        member.to_global_id(),
        hello.to_global_id(),
        world.to_global_id(),
    ];

    let found = GlobalId::locate_many::<Attachable>(&gids).await.unwrap();

    assert_eq!(
        names(&found),
        ["post World", "person Taylor", "post Hello", "post World"]
    );
}

#[laravel::test(app = common::create)]
async fn by_many_sgids_of_mixed_classes(_app: Application) {
    let (person, hello, _) = records().await;
    let sgids = [hello.to_signed_global_id(), person.to_signed_global_id()];

    let found = SignedGlobalId::locate_many::<Attachable>(&sgids).await.unwrap();

    assert_eq!(names(&found), ["post Hello", "person Taylor"]);
}

#[laravel::test(app = common::create)]
async fn by_many_of_mixed_classes_with_missing_records(_app: Application) {
    let (person, hello, _) = records().await;
    let gids = [
        hello.to_global_id().to_string(),
        "gid://laravel/person/404".to_owned(),
        person.to_global_id().to_string(),
    ];

    assert!(GlobalId::locate_many::<Attachable>(&gids).await.is_err());

    let found = GlobalId::locate_many::<Attachable>(&gids)
        .ignore_missing()
        .await
        .unwrap();
    assert_eq!(names(&found), ["post Hello", "person Taylor"]);
}
