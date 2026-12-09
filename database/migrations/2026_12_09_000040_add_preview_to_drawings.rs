use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("drawings", |table| {
            table.long_text("preview").nullable();
        })
        .await
}
