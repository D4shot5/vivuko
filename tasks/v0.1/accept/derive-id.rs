#[cfg(test)]
mod tests {
    use serde_json::json;
    use vivuko::db::query;
    use vivuko::types::{Id, Uuid};
    use vivuko_testing::{TestDb, compile};

    const PLAIN: &str = "0190163d-8694-739b-aea5-966c26f8ad91";

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Id)]
    struct PostId(Uuid);

    const TWO_IDS: &str = r"use vivuko::types::{Id, Uuid};

#[derive(Clone, Copy, Id)]
pub struct PostId(Uuid);

#[derive(Clone, Copy, Id)]
pub struct UserId(Uuid);

pub fn open(_post: PostId) {}

pub fn show(post: PostId, user: UserId) {
    open(post);
    let _ = user;
}
";

    #[test]
    fn a_user_id_is_refused_where_a_post_id_belongs() -> vivuko::Result<()> {
        let right = compile(TWO_IDS)?;
        assert!(right.passes(), "{}", right.message());

        let mixed_up = compile(&TWO_IDS.replace("open(post)", "open(user)"))?;
        assert!(!mixed_up.passes());
        assert_eq!(mixed_up.code(), Some("E0308"));
        assert_eq!(mixed_up.line(), Some(12));
        Ok(())
    }

    #[test]
    fn an_id_is_the_plain_text_in_json_and_in_a_url() {
        let id: PostId = PLAIN.parse().unwrap();

        assert_eq!(serde_json::to_value(id).unwrap(), json!(PLAIN));
        assert_eq!(serde_json::from_value::<PostId>(json!(PLAIN)).unwrap(), id);
        assert_eq!(format!("/posts/{id}"), format!("/posts/{PLAIN}"));
    }

    #[test]
    fn text_that_is_no_id_is_refused_in_json_and_in_a_url() {
        let too_long = format!("{PLAIN}0");
        let with_path = format!("{PLAIN}/edit");
        for text in ["", "42", "../admin", &too_long, &with_path] {
            assert!(text.parse::<PostId>().is_err(), "{text:?} was read");
            assert!(
                serde_json::from_value::<PostId>(json!(text)).is_err(),
                "{text:?} was read from JSON"
            );
        }
        assert!(serde_json::from_value::<PostId>(json!({ "id": PLAIN })).is_err());
        assert!(serde_json::from_value::<PostId>(json!([PLAIN])).is_err());
    }

    #[tokio::test]
    async fn an_id_is_written_and_read_as_a_plain_uuid_in_the_database() -> vivuko::Result<()> {
        let database = TestDb::new().await?;
        let id: PostId = PLAIN.parse().unwrap();

        let written = query!(r#"select ($1::uuid)::text as "text!""#, id)
            .fetch_one(database.db())
            .await?;
        assert_eq!(written.text, PLAIN);

        let read =
            query!(r#"select '0190163d-8694-739b-aea5-966c26f8ad91'::uuid as "id!: PostId""#)
                .fetch_one(database.db())
                .await?;
        assert_eq!(read.id, id);
        Ok(())
    }
}
