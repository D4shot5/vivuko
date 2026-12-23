#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use serde_json::{Value, json};
    use vivuko_render::PageState;

    const OPEN: &str = r#"<script type="vivuko/state;v=1">"#;

    fn json_in(script: &str) -> Value {
        let inner = script
            .strip_prefix(OPEN)
            .and_then(|rest| rest.strip_suffix("</script>"))
            .unwrap();
        serde_json::from_str(inner).unwrap()
    }

    #[test]
    fn the_state_of_a_page_is_one_versioned_script_with_two_sections() -> vivuko::Result<()> {
        let state = PageState::new()
            .signal("likes", 3)?
            .signal("title", "First")?
            .extension("motion", json!({ "reduced": true }))?;

        let expected =
            r#"{"ext":{"motion":{"reduced":true}},"signals":{"likes":3,"title":"First"}}"#;
        assert_eq!(state.to_script(), format!("{OPEN}{expected}</script>"));

        let example = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../schemas/fixtures/state.v1/valid/page.json");
        let example: Value = serde_json::from_str(&fs::read_to_string(example).unwrap()).unwrap();
        assert_eq!(json_in(&state.to_script()), example);
        Ok(())
    }

    #[test]
    fn the_same_state_gives_the_same_bytes_in_any_order() -> vivuko::Result<()> {
        let one = PageState::new()
            .signal("title", "First")?
            .extension("x3d", 1)?
            .signal("likes", 3)?
            .extension("motion", 2)?;
        let other = PageState::new()
            .extension("motion", 2)?
            .extension("x3d", 1)?
            .signal("likes", 3)?
            .signal("title", "First")?;
        assert_eq!(one.to_script(), other.to_script());
        Ok(())
    }

    #[test]
    fn an_extension_can_not_touch_the_signals_of_the_app() -> vivuko::Result<()> {
        let state = PageState::new()
            .signal("likes", 3)?
            .signal("ext", "mine")?
            .extension("signals", json!({ "likes": 99 }))?
            .extension("likes", 100)?;
        assert_eq!(
            json_in(&state.to_script()),
            json!({
                "ext": { "signals": { "likes": 99 }, "likes": 100 },
                "signals": { "likes": 3, "ext": "mine" },
            })
        );
        Ok(())
    }

    #[test]
    fn a_name_that_is_taken_or_broken_is_refused_by_name() -> vivuko::Result<()> {
        let state = || PageState::new().signal("likes", 3)?.extension("motion", 1);
        let refused = [
            state()?.signal("likes", 4).err(),
            state()?.extension("motion", 2).err(),
            state()?.signal("two words", 4).err(),
            state()?.extension("Motion.Play", 2).err(),
        ];
        for (error, name) in
            refused
                .into_iter()
                .zip(["likes", "motion", "two words", "Motion.Play"])
        {
            let error = error.unwrap();
            assert_eq!(error.code(), "S0402", "{name}");
            assert!(error.message().contains(name), "{}", error.message());
        }
        for empty in [
            PageState::new().signal("", 1).err(),
            PageState::new().extension("", 1).err(),
        ] {
            assert_eq!(empty.unwrap().code(), "S0402");
        }
        Ok(())
    }
}
