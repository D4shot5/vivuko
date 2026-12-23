#[cfg(test)]
mod tests {
    use serde_json::json;
    use vivuko::prelude::*;
    use vivuko_testing::compile;

    /// Like a post. Returns new like count.
    #[server]
    #[tool(scope = "posts:write")]
    async fn like(id: u32, times: Option<u32>, _user: Auth) -> Result<u32> {
        Ok(id + times.unwrap_or(1))
    }

    /// Hide a post.
    #[server]
    async fn hidden(id: u32, _user: Auth) -> Result<u32> {
        Ok(id)
    }

    fn delete_with(attributes: &str) -> String {
        format!(
            "use vivuko::prelude::*;\n\n{attributes}\nasync fn delete(id: u32, _user: Auth) -> Result<u32> {{\n    Ok(id)\n}}\n"
        )
    }

    #[test]
    fn only_a_function_marked_as_a_tool_is_one_and_its_doc_comment_describes_it() {
        let function = like::function();
        let tool = function.tool().unwrap();

        assert_eq!(tool.name(), "like");
        assert_eq!(tool.description(), "Like a post. Returns new like count.");
        assert_eq!(tool.scope(), "posts:write");
        assert!(hidden::function().tool().is_none());
    }

    #[test]
    fn a_tool_asks_only_for_what_the_caller_must_send() {
        let function = like::function();
        let schema = function.tool().unwrap().input_schema();

        assert_eq!(schema["type"], "object");
        assert_eq!(schema["properties"]["id"]["type"], "integer");
        assert_eq!(
            schema["properties"]["times"]["type"],
            json!(["integer", "null"])
        );
        assert_eq!(schema["properties"].get("_user"), None);
        assert_eq!(schema["properties"].get("user"), None);

        let required = schema["required"].as_array().unwrap();
        assert!(required.contains(&json!("id")));
        assert!(!required.contains(&json!("times")));
    }

    #[test]
    fn a_destructive_function_cannot_be_a_tool() -> vivuko::Result<()> {
        let allowed = compile(&delete_with("#[server]\n#[effect(destructive)]"))?;
        assert!(allowed.passes(), "{}", allowed.message());

        let refused = compile(&delete_with(
            "#[server]\n#[tool(scope = \"posts:write\")]\n#[effect(destructive)]",
        ))?;
        assert_eq!(refused.code(), Some("S0304"));
        assert_eq!(refused.line(), Some(4));
        Ok(())
    }

    #[test]
    fn the_order_of_the_attributes_does_not_hide_a_destructive_tool() -> vivuko::Result<()> {
        let refused = compile(&delete_with(
            "#[server]\n#[effect(destructive)]\n#[tool(scope = \"posts:write\")]",
        ))?;

        assert_eq!(refused.code(), Some("S0304"));
        assert_eq!(refused.line(), Some(5));
        Ok(())
    }

    #[test]
    fn asking_for_confirm_does_not_let_a_destructive_tool_through() -> vivuko::Result<()> {
        let refused = compile(&delete_with(
            "#[server]\n#[tool(scope = \"posts:write\", confirm)]\n#[effect(destructive)]",
        ))?;

        assert_eq!(refused.code(), Some("S0304"));
        assert_eq!(refused.line(), Some(4));
        Ok(())
    }
}
