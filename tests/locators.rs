//! Custom locators for other apps. Ports the `Locator::use` cases of the PHP package's
//! `GlobalLocatorTest`.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use globalid::{Error, GlobalId, GlobalIdentification, Locate, Locator, Locators, SignedGlobalId};
use laravel::model::{create, model};
use laravel::testing::prelude::*;

#[model(table = "people")]
pub struct Person {
    pub id: i64,
    pub name: String,
}

/// A customer of another app, which only a locator can load.
#[derive(Debug, Clone, PartialEq)]
pub struct Customer {
    pub id: String,
}

impl Locate for Customer {
    fn accepts(model_name: &str) -> bool {
        model_name == "customer"
    }

    async fn locate(_: &GlobalId) -> laravel::Result<Option<Self>> {
        Ok(None)
    }
}

/// Finds the customers of the billing app, counting how many batches it was asked for.
#[derive(Clone, Default)]
pub struct BillingLocator {
    batches: Arc<AtomicUsize>,
}

impl Locator<Customer> for BillingLocator {
    async fn locate(&self, gid: &GlobalId) -> laravel::Result<Option<Customer>> {
        Ok((gid.model_id() != "404").then(|| Customer {
            id: gid.model_id().to_owned(),
        }))
    }

    async fn locate_many(&self, gids: &[&GlobalId]) -> laravel::Result<Vec<Option<Customer>>> {
        self.batches.fetch_add(1, Ordering::SeqCst);

        let mut located = Vec::new();
        for gid in gids {
            located.push(self.locate(gid).await?);
        }

        Ok(located)
    }
}

/// Finds every person as the one named "Located", to show which locator ran.
pub struct NamingLocator;

impl Locator<Person> for NamingLocator {
    async fn locate(&self, gid: &GlobalId) -> laravel::Result<Option<Person>> {
        let Ok(id) = gid.model_id().parse::<i64>() else {
            return Ok(None);
        };

        Ok(Person::find(id).await?.map(|person| Person {
            name: "Located".to_owned(),
            ..person
        }))
    }
}

fn with_locators(locators: fn() -> Locators) -> Application {
    common::configure()
        .with_services(move |app| {
            app.instance(locators());
        })
        .create()
}

fn billing() -> Application {
    with_locators(|| Locators::new().add::<Customer>("billing", BillingLocator::default()))
}

fn billing_in_capitals() -> Application {
    with_locators(|| Locators::new().add::<Customer>("BiLLinG", BillingLocator::default()))
}

fn people_elsewhere() -> Application {
    with_locators(|| Locators::new().add::<Person>("crm", NamingLocator))
}

fn people_here() -> Application {
    with_locators(|| Locators::new().add::<Person>("laravel", NamingLocator))
}

#[laravel::test(app = billing)]
async fn locating_gid_with_registered_app_works(_app: Application) {
    let found = GlobalId::find::<Customer>("gid://billing/customer/42").await.unwrap();

    assert_eq!(found, Some(Customer { id: "42".to_owned() }));
    assert_eq!(
        GlobalId::find::<Customer>("gid://billing/customer/404").await.unwrap(),
        None
    );
}

#[laravel::test(app = billing_in_capitals)]
async fn locator_apps_are_case_insensitive(_app: Application) {
    let found = GlobalId::find::<Customer>("gid://bilLING/customer/42").await.unwrap();

    assert_eq!(found, Some(Customer { id: "42".to_owned() }));
}

#[test]
#[should_panic(expected = "Invalid app name \"bil_ling\"")]
fn locator_apps_cant_have_underscores() {
    let _ = Locators::new().add::<Customer>("bil_ling", BillingLocator::default());
}

#[laravel::test(app = billing)]
async fn locators_are_for_one_type(_app: Application) {
    let error = GlobalId::find::<Person>("gid://billing/person/1").await.unwrap_err();

    assert!(matches!(error.downcast_ref::<Error>(), Some(Error::UnknownApp(app)) if app == "billing"));
}

#[laravel::test(app = billing)]
async fn the_model_name_still_has_to_match(_app: Application) {
    assert_eq!(
        GlobalId::find::<Customer>("gid://billing/invoice/42").await.unwrap(),
        None
    );
}

#[laravel::test(app = billing)]
async fn other_apps_still_fail(_app: Application) {
    let error = GlobalId::find::<Customer>("gid://shop/customer/42").await.unwrap_err();

    assert!(matches!(error.downcast_ref::<Error>(), Some(Error::UnknownApp(app)) if app == "shop"));
}

#[laravel::test(app = people_elsewhere)]
async fn locators_can_load_models(_app: Application) {
    let person = create!(Person { name: "Taylor" }).await.unwrap();

    let found = GlobalId::find::<Person>(&format!("gid://crm/person/{}", person.id))
        .await
        .unwrap();
    assert_eq!(found.unwrap().name, "Located");

    // This app's own Global IDs still use the model...
    assert_eq!(
        person.to_global_id().locate::<Person>().await.unwrap().unwrap().name,
        "Taylor"
    );
}

#[laravel::test(app = people_here)]
async fn a_locator_for_this_app_replaces_the_model(_app: Application) {
    let person = create!(Person { name: "Taylor" }).await.unwrap();

    assert_eq!(
        person.to_global_id().locate::<Person>().await.unwrap().unwrap().name,
        "Located"
    );
}

#[laravel::test(app = people_elsewhere)]
async fn signed_global_ids_of_other_apps_use_their_locator(_app: Application) {
    let person = create!(Person { name: "Taylor" }).await.unwrap();
    let token = person.to_signed_global_id().with_app("crm").unwrap().to_string();

    let found = SignedGlobalId::find::<Person>(token).await.unwrap();

    assert_eq!(found.unwrap().name, "Located");
}

#[laravel::test(app = people_elsewhere)]
async fn locate_many_sends_each_app_to_its_locator(_app: Application) {
    let taylor = create!(Person { name: "Taylor" }).await.unwrap();
    let jess = create!(Person { name: "Jess" }).await.unwrap();
    let gids = [
        format!("gid://crm/person/{}", jess.id),
        taylor.to_global_id().to_string(),
        format!("gid://CRM/person/{}", taylor.id),
    ];

    let found = GlobalId::locate_many::<Person>(&gids).await.unwrap();
    let names: Vec<&str> = found.iter().map(|person| person.name.as_str()).collect();

    assert_eq!(names, ["Located", "Taylor", "Located"]);
}

fn counting_billing() -> (Application, Arc<AtomicUsize>) {
    let locator = BillingLocator::default();
    let batches = locator.batches.clone();

    let app = common::configure()
        .with_services(move |app| {
            app.instance(Locators::new().add::<Customer>("billing", locator.clone()));
        })
        .create();

    (app, batches)
}

#[tokio::test]
async fn locate_many_calls_the_locator_once_per_app() {
    let (app, batches) = counting_billing();

    let found = app
        .scope(async || {
            GlobalId::locate_many::<Customer>([
                "gid://billing/customer/1",
                "gid://billing/customer/404",
                "gid://Billing/customer/2",
            ])
            .ignore_missing()
            .await
        })
        .await
        .unwrap();

    assert_eq!(
        found,
        [Customer { id: "1".to_owned() }, Customer { id: "2".to_owned() }]
    );
    assert_eq!(batches.load(Ordering::SeqCst), 1);
}
