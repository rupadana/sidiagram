use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("diagrams", |table| {
            table.id();
            table.foreign_id("workspace_id").constrained().cascade_on_delete();
            table.foreign_id("created_by").references("users").cascade_on_delete();
            table.string("name");
            table.long_text("state");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("diagram_members", |table| {
            table.id();
            table.foreign_id("diagram_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("role");
            table.timestamps();

            table.unique(["diagram_id", "user_id"]);
        })
        .await
}
