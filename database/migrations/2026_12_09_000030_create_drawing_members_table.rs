use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("drawing_members", |table| {
            table.id();
            table.foreign_id("drawing_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("role");
            table.timestamps();
            table.unique(["drawing_id", "user_id"]);
        })
        .await
}
