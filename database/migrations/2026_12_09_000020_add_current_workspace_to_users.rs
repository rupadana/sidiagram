use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table
                .foreign_id("current_workspace_id")
                .nullable()
                .references("workspaces")
                .null_on_delete();
        })
        .await
}
