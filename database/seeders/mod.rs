use laravel::db::seeder;
use laravel::model::create;

use crate::models::{Diagram, DiagramKind, User, Workspace};

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    // Local test login: test@example.com / password (the factory's default password)...
    let user = create!(User::factory() {
        name: "Test User",
        email: "test@example.com",
    })
    .await?;

    let workspace = Workspace::create_for(&user, "Test workspace").await?;
    Diagram::create_in(&workspace, &user, "Sample schema", DiagramKind::Dbml).await?;

    Ok(())
}
