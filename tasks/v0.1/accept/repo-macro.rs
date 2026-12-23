#[cfg(test)]
mod tests {
    use vivuko::db::{Db, Page, query, query_as, repo};
    use vivuko::types::{Id, Uuid};
    use vivuko_testing::{TestDb, compile};

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Id)]
    struct PostId(Uuid);

    #[derive(Debug, PartialEq, Eq)]
    struct Post {
        id: PostId,
        title: String,
        summary: String,
        likes: i32,
    }

    #[repo(table = "posts", read = "public")]
    impl Posts {
        pub async fn find(&self, id: PostId) -> vivuko::Result<Option<Post>> {
            query_as!(
                Post,
                r#"select id as "id: PostId", title, summary, likes from posts where id = $1"#,
                id
            )
            .fetch_optional(self.db())
            .await
        }

        pub async fn by_title(&self, page: Page) -> vivuko::Result<Vec<Post>> {
            query_as!(
            Post,
            r#"select id as "id: PostId", title, summary, likes from posts order by title limit $1"#,
            page.limit()
        )
        .fetch_all(self.db())
        .await
        }
    }

    const REPO: &str = r##"use vivuko::db::{Page, query_as, repo};
use vivuko::types::{Id, Uuid};

#[derive(Id)]
pub struct PostId(Uuid);

pub struct Post {
    pub id: PostId,
    pub title: String,
}

#[repo(table = "posts", read = "public")]
impl Posts {
    pub async fn newest(&self) -> vivuko::Result<Vec<Post>> {
        query_as!(Post, r#"select id as "id: PostId", title from posts order by id desc limit 20"#)
            .fetch_all(self.db())
            .await
    }
}
"##;

    async fn add(db: &Db, id: PostId, title: &str) -> vivuko::Result<()> {
        query!(
            "insert into posts (id, title, summary, likes) values ($1, $2, 'Short', 3)",
            id,
            title
        )
        .execute(db)
        .await?;
        Ok(())
    }

    fn id(last: u8) -> PostId {
        format!("0190163d-8694-739b-aea5-9660000000{last:02}")
            .parse()
            .unwrap()
    }

    #[tokio::test]
    async fn the_queries_of_a_table_are_reached_through_its_name_on_the_database()
    -> vivuko::Result<()> {
        let database = TestDb::new().await?;
        let db = database.db();
        add(db, id(1), "First").await?;
        add(db, id(2), "Second").await?;

        let found = db.posts().find(id(2)).await?;
        assert_eq!(
            found,
            Some(Post {
                id: id(2),
                title: "Second".to_owned(),
                summary: "Short".to_owned(),
                likes: 3,
            })
        );
        assert_eq!(db.posts().find(id(3)).await?, None);
        Ok(())
    }

    #[tokio::test]
    async fn a_list_returns_no_more_rows_than_its_page_allows() -> vivuko::Result<()> {
        let database = TestDb::new().await?;
        let db = database.db();
        for (number, title) in [(1, "C"), (2, "A"), (3, "B")] {
            add(db, id(number), title).await?;
        }

        let page = db.posts().by_title(Page::first(2)).await?;
        let titles: Vec<&str> = page.iter().map(|post| post.title.as_str()).collect();
        assert_eq!(titles, ["A", "B"]);
        Ok(())
    }

    #[test]
    fn a_repo_that_does_not_say_who_may_read_does_not_compile() -> vivuko::Result<()> {
        let complete = compile(REPO)?;
        assert!(complete.passes(), "{}", complete.message());

        for attribute in [
            r#"#[repo(table = "posts")]"#,
            r#"#[repo(table = "posts", read = "")]"#,
            r#"#[repo(table = "posts", read = "everyone")]"#,
        ] {
            let source = REPO.replace(r#"#[repo(table = "posts", read = "public")]"#, attribute);
            let refused = compile(&source)?;
            assert!(!refused.passes(), "{attribute} compiled");
            assert_eq!(refused.code(), Some("S0614"), "{attribute}");
            assert_eq!(refused.line(), Some(12), "{attribute}");
        }
        Ok(())
    }

    #[test]
    fn a_list_without_a_limit_does_not_compile() -> vivuko::Result<()> {
        let unbounded = compile(&REPO.replace(" limit 20", ""))?;
        assert!(!unbounded.passes());
        assert_eq!(unbounded.code(), Some("S0615"));
        assert_eq!(unbounded.line(), Some(14));

        let only_a_word = compile(&REPO.replace(" limit 20", " -- limit 20"))?;
        assert!(!only_a_word.passes());
        assert_eq!(only_a_word.code(), Some("S0615"));

        let with_page = compile(
            &REPO
                .replace("newest(&self)", "newest(&self, page: Page)")
                .replace(r##"limit 20"#)"##, r##"limit $1"#, page.limit())"##),
        )?;
        assert!(with_page.passes(), "{}", with_page.message());
        Ok(())
    }

    #[test]
    fn a_repo_that_checks_reads_does_not_compile_without_a_permission_on_every_read()
    -> vivuko::Result<()> {
        let refused = compile(&REPO.replace(r#"read = "public""#, r#"read = "checked""#))?;
        assert!(!refused.passes());
        assert_eq!(refused.code(), Some("S0614"));
        assert_eq!(refused.line(), Some(14));
        Ok(())
    }
}
