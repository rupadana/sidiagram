use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("diagram_versions", |table| {
            table.id();
            table.foreign_id("diagram_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.string("reason");
            table.long_text("dbml");
            table.long_text("positions");
            table.timestamps();
        })
        .await
}
