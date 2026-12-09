use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("drawing_versions", |table| {
            table.id();
            table.foreign_id("drawing_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.string("reason");
            table.long_text("scene");
            table.timestamps();
        })
        .await
}
