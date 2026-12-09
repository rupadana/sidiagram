use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("drawings", |table| {
            table.id();
            table.foreign_id("workspace_id").constrained().cascade_on_delete();
            table.foreign_id("created_by").references("users").cascade_on_delete();
            table.string("name");
            table.long_text("scene");
            table.timestamps();
        })
        .await
}
