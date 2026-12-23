#[cfg(test)]
mod tests {
    use vivuko_diag::Diagnostic;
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
    fn a_changing_server_function_without_auth_is_found() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(
            "src/routes/archive.rs",
            r#"use vivuko::prelude::*;

#[server]
async fn hide(id: PostId, db: Db) -> Result<()> {
    query!("UPDATE posts SET hidden = true WHERE id = $1", id).execute(&db).await?;
    Ok(())
}

#[server]
async fn rename(id: PostId, auth: String, db: Db) -> Result<()> {
    query!("update posts set title = $2 where id = $1", id, auth).execute(&db).await?;
    Ok(())
}

#[server]
async fn delete_post(id: PostId, db: Db) -> Result<()> {
    query!("delete from posts where id = $1", id).execute(&db).await?;
    Ok(())
}

#[server]
async fn delete_draft(id: PostId, db: Db) -> Result<()> {
    db.posts().delete(id).await
}
"#,
        )?;
        let run = app.run(&["check", "--json"])?;
        assert_eq!(run.exit_code(), 1);
        assert_eq!(
            findings(&app)?,
            [
                "G4-FN-NO-AUTH src/routes/archive.rs:4",
                "G4-FN-NO-AUTH src/routes/archive.rs:10",
                "G4-FN-NO-AUTH src/routes/archive.rs:16",
                "G4-FN-NO-AUTH src/routes/archive.rs:22",
            ]
        );
        Ok(())
    }

    #[test]
    fn a_function_that_says_who_may_call_it_passes() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(
            "src/routes/archive.rs",
            r#"use vivuko::prelude::*;

#[server]
async fn hide(id: PostId, _user: Auth, db: Db) -> Result<()> {
    query!("update posts set hidden = true where id = $1", id).execute(&db).await?;
    Ok(())
}

#[server]
#[require(can = "posts:update")]
async fn show(id: PostId, db: Db) -> Result<()> {
    query!("update posts set hidden = false where id = $1", id).execute(&db).await?;
    Ok(())
}

#[server]
#[public]
async fn count_visit(id: PostId, db: Db) -> Result<()> {
    query!("update posts set visits = visits + 1 where id = $1", id).execute(&db).await?;
    Ok(())
}

#[server]
async fn last_update(id: PostId, db: Db) -> Result<Option<Timestamp>> {
    query!("select updated_at from posts where id = $1", id).fetch_optional(&db).await
}
"#,
        )?;
        assert_eq!(findings(&app)?, Vec::<String>::new());
        Ok(())
    }

    #[test]
    fn a_secret_written_in_the_code_is_found_and_not_repeated() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(
            "src/services/newsletter.rs",
            r#"const API_KEY: &str = "9f8b2c7e4d1a6053b7e2c41d";
const KEY_HELP: &str = "Set the API key in Vivuko.toml";

pub fn sign_in() -> (&'static str, &'static str) {
    let password = "correct-horse-battery-42";
    (API_KEY, password)
}

pub fn help() -> &'static str {
    KEY_HELP
}
"#,
        )?;
        let run = app.run(&["check", "--json"])?;
        assert_eq!(run.exit_code(), 1);
        assert_eq!(
            findings(&app)?,
            [
                "G4-SECRET-LITERAL src/services/newsletter.rs:1",
                "G4-SECRET-LITERAL src/services/newsletter.rs:5",
            ]
        );
        assert!(!run.stdout().contains("9f8b2c7e4d1a6053b7e2c41d"));
        assert!(!run.stdout().contains("correct-horse-battery-42"));
        Ok(())
    }

    #[test]
    fn a_loader_that_writes_is_found_on_the_line_that_writes() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(
            "src/routes/archive.rs",
            r#"use vivuko::prelude::*;

#[server]
async fn hide(id: PostId, _user: Auth, db: Db) -> Result<()> {
    query!("update posts set hidden = true where id = $1", id).execute(&db).await?;
    Ok(())
}

#[loader]
async fn load(id: PostId, user: Auth, db: Db) -> Result<()> {
    query!("insert into visits (post_id) values ($1)", id).execute(&db).await?;
    query!("update posts set likes = 0 where id = $1", id).execute(&db).await?;
    query!("delete from posts where id = $1", id).execute(&db).await?;
    db.posts().update(id).await?;
    db.posts().delete(id).await?;
    hide(id, user, db).await
}
"#,
        )?;
        assert_eq!(
            findings(&app)?,
            [
                "G4-LOADER-WRITES src/routes/archive.rs:11",
                "G4-LOADER-WRITES src/routes/archive.rs:12",
                "G4-LOADER-WRITES src/routes/archive.rs:13",
                "G4-LOADER-WRITES src/routes/archive.rs:14",
                "G4-LOADER-WRITES src/routes/archive.rs:15",
                "G4-LOADER-WRITES src/routes/archive.rs:16",
            ]
        );
        Ok(())
    }

    #[test]
    fn a_loader_that_only_reads_passes() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(
            "src/routes/archive.rs",
            r#"use vivuko::prelude::*;

#[loader]
async fn load(db: Db) -> Result<Vec<String>> {
    query!("select title from posts where title <> 'delete from posts' limit 20")
        .fetch_all(&db)
        .await
}
"#,
        )?;
        assert_eq!(findings(&app)?, Vec::<String>::new());
        Ok(())
    }
}
