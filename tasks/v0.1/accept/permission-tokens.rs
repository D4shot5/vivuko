#[cfg(test)]
mod tests {
    use vivuko::db::{Db, query, repo};
    use vivuko::types::{Id, Uuid};
    use vivuko_policy::{Actor, Auth, Can, Permission, Policy};
    use vivuko_testing::{TestDb, compile, signed_in};

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Id)]
    struct PostId(Uuid);

    struct Post {
        id: PostId,
    }

    #[derive(Permission)]
    #[permission(name = "posts:update", on = Post)]
    struct EditPost;

    #[repo(table = "posts", read = "public")]
    impl Posts {
        pub async fn rename(&self, can: Can<EditPost>, title: &str) -> vivuko::Result<()> {
            query!(
                "update posts set title = $1 where id = $2",
                title,
                can.target()
            )
            .execute(self.db())
            .await?;
            Ok(())
        }
    }

    const REPO: &str = r#"use vivuko::db::{query, repo};
use vivuko::types::{Id, Uuid};
use vivuko_policy::{Auth, Can, Permission};

#[derive(Clone, Copy, Id)]
pub struct PostId(Uuid);

pub struct Post {
    pub id: PostId,
}

#[derive(Permission)]
#[permission(name = "posts:update", on = Post)]
pub struct EditPost;

#[derive(Permission)]
#[permission(name = "posts:delete", on = Post)]
pub struct DeletePost;

#[repo(table = "posts", read = "public")]
impl Posts {
    pub async fn clear(&self, can: Can<EditPost>) -> vivuko::Result<()> {
        query!("update posts set title = '' where id = $1", can.target()).execute(self.db()).await?;
        Ok(())
    }
}

pub fn permit(user: &Auth, post: &Post) -> vivuko::Result<Can<EditPost>> {
    user.can::<EditPost>(post)
}
"#;

    fn user(role: &str) -> vivuko::Result<Auth> {
        let policy = Policy::builder()
            .role("editor", &["posts:update"])
            .role("reader", &["posts:read"])
            .build()?;
        Ok(signed_in(Actor::user("ana", &[role]), &policy))
    }

    fn post(last: u8) -> Post {
        Post {
            id: format!("0190163d-8694-739b-aea5-9660000000{last:02}")
                .parse()
                .unwrap(),
        }
    }

    async fn titles(db: &Db) -> vivuko::Result<Vec<String>> {
        let rows = query!("select title from posts order by id limit 10")
            .fetch_all(db)
            .await?;
        Ok(rows.into_iter().map(|row| row.title).collect())
    }

    #[tokio::test]
    async fn only_the_row_that_was_allowed_changes() -> vivuko::Result<()> {
        let database = TestDb::new().await?;
        let db = database.db();
        for (post, title) in [(post(1), "First"), (post(2), "Second")] {
            query!(
                "insert into posts (id, title, summary, likes) values ($1, $2, '', 0)",
                post.id,
                title
            )
            .execute(db)
            .await?;
        }

        let can = user("editor")?.can::<EditPost>(&post(2))?;
        db.posts().rename(can, "Changed").await?;

        assert_eq!(titles(db).await?, ["First", "Changed"]);
        Ok(())
    }

    #[test]
    fn a_user_without_the_permission_gets_a_403_instead_of_a_token() -> vivuko::Result<()> {
        for role in ["reader", "unknown", ""] {
            let refused = user(role)?.can::<EditPost>(&post(1)).err().unwrap();
            assert_eq!(refused.code(), "R3001", "{role:?}");
            assert_eq!(refused.status().as_u16(), 403, "{role:?}");
        }
        Ok(())
    }

    #[test]
    fn a_change_that_takes_no_permission_does_not_compile() -> vivuko::Result<()> {
        let complete = compile(REPO)?;
        assert!(complete.passes(), "{}", complete.message());

        for statement in [
            "update posts set title = '' where id = $1",
            "delete from posts where id = $1",
            "with gone as (delete from posts where id = $1 returning id) select id from gone",
        ] {
            let source = REPO
                .replace("can: Can<EditPost>", "id: PostId")
                .replace("can.target()", "id")
                .replace("update posts set title = '' where id = $1", statement);
            let refused = compile(&source)?;
            assert!(!refused.passes(), "{statement} compiled");
            assert_eq!(refused.code(), Some("S0612"), "{statement}");
            assert_eq!(refused.line(), Some(22), "{statement}");
        }
        Ok(())
    }

    #[test]
    fn a_permission_can_not_be_made_by_hand() -> vivuko::Result<()> {
        const PRIVATE: &[Option<&str>] = &[
            None,
            Some("E0451"),
            Some("E0560"),
            Some("E0423"),
            Some("E0603"),
        ];
        let by_hand: [(&str, &[Option<&str>]); 9] = [
            ("Ok(Default::default())", &[Some("E0277")]),
            ("Ok(post.into())", &[Some("E0277")]),
            ("Ok(Can { target: post.id })", PRIVATE),
            ("Ok(Can(post.id))", PRIVATE),
            ("Ok(Can::new(user, post))", &[Some("E0599"), Some("E0624")]),
            (
                "Auth { actor: vivuko_policy::Actor::anonymous() }.can::<EditPost>(post)",
                PRIVATE,
            ),
            (
                "Auth(vivuko_policy::Actor::anonymous()).can::<EditPost>(post)",
                PRIVATE,
            ),
            (
                "Auth::new(vivuko_policy::Actor::anonymous()).can::<EditPost>(post)",
                &[Some("E0599"), Some("E0624")],
            ),
            (
                "<Auth as Default>::default().can::<EditPost>(post)",
                &[Some("E0277")],
            ),
        ];
        for (body, codes) in by_hand {
            let source = REPO.replace("user.can::<EditPost>(post)", body);
            assert_ne!(source, REPO);
            let refused = compile(&source)?;
            assert!(!refused.passes(), "{body} compiled");
            assert!(
                codes.contains(&refused.code()),
                "{body}: {}",
                refused.message()
            );
            assert_eq!(refused.line(), Some(29), "{body}");
        }
        Ok(())
    }

    #[test]
    fn a_checked_repo_compiles_when_every_read_takes_a_permission() -> vivuko::Result<()> {
        let read = r#"    pub async fn title(&self, can: Can<EditPost>) -> vivuko::Result<String> {
        let row = query!("select title from posts where id = $1", can.target()).fetch_one(self.db()).await?;
        Ok(row.title)
    }

    pub async fn clear"#;
        let source = REPO
            .replace(r#"read = "public""#, r#"read = "checked""#)
            .replace("    pub async fn clear", read);
        let checked = compile(&source)?;
        assert!(checked.passes(), "{}", checked.message());

        let open = source
            .replace(
                "title(&self, can: Can<EditPost>)",
                "title(&self, id: PostId)",
            )
            .replace(
                "where id = $1\", can.target()).fetch_one",
                "where id = $1\", id).fetch_one",
            );
        let refused = compile(&open)?;
        assert!(!refused.passes());
        assert_eq!(refused.code(), Some("S0614"));
        assert_eq!(refused.line(), Some(22));
        Ok(())
    }

    #[test]
    fn a_permission_for_one_action_is_refused_for_another() -> vivuko::Result<()> {
        let refused = compile(&REPO.replace("user.can::<EditPost>", "user.can::<DeletePost>"))?;
        assert!(!refused.passes());
        assert_eq!(refused.code(), Some("E0308"));
        assert_eq!(refused.line(), Some(29));
        Ok(())
    }
}
