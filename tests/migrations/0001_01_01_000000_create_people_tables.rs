use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("people", |table| {
            table.id();
            table.string("name");
        })
        .await?;

    tx.schema()
        .create("people_uuid", |table| {
            table.uuid("id").primary();
            table.string("name");
        })
        .await?;

    tx.schema()
        .create("people_handle", |table| {
            table.string("id").primary();
            table.string("name");
        })
        .await
}
