use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // Tokens made before scopes existed keep the full access they always had.
    tx.schema()
        .alter("api_tokens", |table| {
            table.string("diagrams_access").default("edit");
            table.string("drawings_access").default("edit");
        })
        .await
}
