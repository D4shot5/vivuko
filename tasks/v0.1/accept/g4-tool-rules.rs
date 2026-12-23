#[cfg(test)]
mod tests {
    use vivuko_diag::{Confidence, Diagnostic};
    use vivuko_testing::FixtureApp;

    fn found_by_guard_rules(app: &FixtureApp) -> vivuko::Result<Vec<Diagnostic>> {
        let report = app.run(&["check", "--json"])?.report()?;
        Ok(report
            .diagnostics
            .into_iter()
            .filter(|found| found.code.starts_with("G4-"))
            .collect())
    }

    fn findings(app: &FixtureApp) -> vivuko::Result<Vec<String>> {
        Ok(found_by_guard_rules(app)?
            .into_iter()
            .map(|found| {
                let at = found.location.unwrap();
                format!("{} {}:{}", found.code, at.file, at.line)
            })
            .collect())
    }

    #[test]
    fn a_tool_without_a_description_is_found() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(
            "src/routes/archive.rs",
            r#"use vivuko::prelude::*;

#[server]
#[tool(scope = "posts:write")]
async fn hide(id: PostId, user: Auth, db: Db) -> Result<()> {
    archive::hide(id, user, db).await
}

///
#[server]
#[tool(scope = "posts:write")]
async fn show(id: PostId, user: Auth, db: Db) -> Result<()> {
    archive::show(id, user, db).await
}
"#,
        )?;
        assert_eq!(app.run(&["check", "--json"])?.exit_code(), 1);
        assert_eq!(
            findings(&app)?,
            [
                "G4-TOOL-NO-DOC src/routes/archive.rs:4",
                "G4-TOOL-NO-DOC src/routes/archive.rs:11",
            ]
        );
        Ok(())
    }

    #[test]
    fn a_tool_without_a_scope_is_found_and_no_scope_is_invented() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(
            "src/routes/archive.rs",
            r#"use vivuko::prelude::*;

/// Hide a post from the list.
#[server]
#[tool]
async fn hide(id: PostId, user: Auth, db: Db) -> Result<()> {
    archive::hide(id, user, db).await
}

/// Show a hidden post again.
#[server]
#[tool(scope = "")]
async fn show(id: PostId, user: Auth, db: Db) -> Result<()> {
    archive::show(id, user, db).await
}
"#,
        )?;
        assert_eq!(
            findings(&app)?,
            [
                "G4-TOOL-NO-SCOPE src/routes/archive.rs:5",
                "G4-TOOL-NO-SCOPE src/routes/archive.rs:12",
            ]
        );
        for found in found_by_guard_rules(&app)? {
            assert_ne!(found.fix.unwrap().confidence, Confidence::High);
        }
        Ok(())
    }

    #[test]
    fn a_tool_that_turns_off_safe_retries_is_found_unless_a_repeat_is_harmless()
    -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(
            "src/routes/archive.rs",
            r#"use vivuko::prelude::*;

/// Add one visit to a post.
#[server(idempotency = "off")]
#[tool(scope = "posts:write")]
async fn add_visit(id: PostId, _user: Auth, db: Db) -> Result<()> {
    query!("update posts set visits = visits + 1 where id = $1", id).execute(&db).await?;
    Ok(())
}

/// Hide a post from the list.
#[server(idempotency = "off")]
#[tool(scope = "posts:write")]
#[effect(idempotent)]
async fn hide(id: PostId, _user: Auth, db: Db) -> Result<()> {
    query!("update posts set hidden = true where id = $1", id).execute(&db).await?;
    Ok(())
}
"#,
        )?;
        assert_eq!(
            findings(&app)?,
            ["G4-TOOL-NOT-IDEMPOTENT src/routes/archive.rs:4"]
        );
        Ok(())
    }

    #[test]
    fn a_tool_with_a_destructive_name_is_found_when_nobody_marked_it() -> vivuko::Result<()> {
        for name in [
            "delete_post",
            "refund_order",
            "pay_invoice",
            "transfer_credit",
        ] {
            let app = FixtureApp::copy("blog")?;
            app.write(
                "src/routes/archive.rs",
                &format!(
                    r#"use vivuko::prelude::*;

/// Do what the name says.
#[server]
#[tool(scope = "posts:write")]
async fn {name}(id: PostId, user: Auth, db: Db) -> Result<()> {{
    archive::run(id, user, db).await
}}
"#
                ),
            )?;
            assert_eq!(
                findings(&app)?,
                ["G4-DESTRUCTIVE-NO-CONFIRM src/routes/archive.rs:6"],
                "{name}"
            );
        }
        Ok(())
    }

    #[test]
    fn a_complete_tool_and_a_destructive_function_that_is_no_tool_pass() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(
            "src/routes/archive.rs",
            r#"use vivuko::prelude::*;

/// Hide a post from the list.
#[server]
#[tool(scope = "posts:write")]
async fn hide(id: PostId, _user: Auth, db: Db) -> Result<()> {
    query!("update posts set hidden = true where id = $1", id).execute(&db).await?;
    Ok(())
}

#[server]
#[effect(destructive)]
async fn delete_hidden(_user: Auth, db: Db) -> Result<()> {
    query!("delete from posts where hidden").execute(&db).await?;
    Ok(())
}
"#,
        )?;
        assert_eq!(findings(&app)?, Vec::<String>::new());
        Ok(())
    }
}
