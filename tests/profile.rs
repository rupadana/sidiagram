use app::models::{ApiToken, SectionAccess, User};
use laravel::testing::prelude::*;

#[laravel::test]
async fn users_update_their_profile_and_password(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.put("/settings/profile")
        .acting_as(&user)
        .form([("name", "New Name"), ("email", "NEW@example.test")])
        .await
        .assert_redirect();
    let user = User::find(user.id).await?.unwrap();
    assert_eq!(
        (user.name.as_str(), user.email.as_str()),
        ("New Name", "new@example.test")
    );

    app.put("/settings/password")
        .acting_as(&user)
        .form([
            ("current_password", "wrong"),
            ("password", "n3w-Passw0rd!x"),
            ("password_confirmation", "n3w-Passw0rd!x"),
        ])
        .await
        .assert_invalid(&["current_password"]);

    app.put("/settings/password")
        .acting_as(&user)
        .form([
            ("current_password", "password"),
            ("password", "n3w-Passw0rd!x"),
            ("password_confirmation", "n3w-Passw0rd!x"),
        ])
        .await
        .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn users_scope_and_revoke_their_api_tokens(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;
    let (token, _) = ApiToken::issue(&user, "laptop", SectionAccess::View, SectionAccess::View).await?;
    let url = format!("/settings/tokens/{}", token.id);

    app.put(&url)
        .acting_as(&user)
        .form([("diagrams_access", "none"), ("drawings_access", "edit")])
        .await
        .assert_redirect();
    let token = ApiToken::find_or_fail(token.id).await?;
    assert_eq!(
        (token.diagrams_access, token.drawings_access),
        (SectionAccess::None, SectionAccess::Edit)
    );

    app.delete(&url).acting_as(&other).await.assert_not_found();
    app.delete(&url).acting_as(&user).await.assert_redirect();
    assert!(ApiToken::find(token.id).await?.is_none());

    Ok(())
}
