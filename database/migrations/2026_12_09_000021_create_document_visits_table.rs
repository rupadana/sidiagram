use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("document_visits", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("workspace_id").constrained().cascade_on_delete();
            table.string("kind");
            table.big_integer("document_id").unsigned();
            table.timestamp("opened_at").index();
            table.timestamps();

            table.unique(["user_id", "kind", "document_id"]);
        })
        .await
}
