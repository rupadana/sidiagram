use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("workspace_members", |table| {
            table.string("diagrams_access").default("edit");
            table.string("drawings_access").default("edit");
        })
        .await?;

    // Viewers keep seeing what they saw before, and nothing more.
    tx.query("UPDATE workspace_members SET diagrams_access = 'view', drawings_access = 'view' WHERE role = 'viewer'")
        .statement()
        .await?;

    Ok(())
}
