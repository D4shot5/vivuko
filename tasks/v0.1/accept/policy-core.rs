#[cfg(test)]
mod tests {
    use proptest::prelude::{prop_assert, prop_assume, proptest};
    use vivuko_policy::{Actor, Policy};

    fn blog() -> vivuko::Result<Policy> {
        Policy::builder()
            .role("editor", &["posts:read", "posts:write"])
            .role("reader", &["posts:read"])
            .build()
    }

    #[test]
    fn nobody_may_do_anything_that_no_rule_allows() -> vivuko::Result<()> {
        let policy = blog()?;
        let actors = [
            Actor::anonymous(),
            Actor::user("ana", &[]),
            Actor::user("ana", &["owner"]),
            Actor::user("editor", &[]),
            Actor::agent("editor", &[]),
        ];
        for actor in &actors {
            for action in ["posts:read", "posts:write", ""] {
                assert!(!policy.allows(actor, action), "{action}");
            }
        }

        let empty = Policy::builder().build()?;
        assert!(!empty.allows(&Actor::user("ana", &["editor"]), "posts:read"));
        Ok(())
    }

    #[test]
    fn a_role_allows_the_actions_it_names_and_no_others() -> vivuko::Result<()> {
        let policy = blog()?;
        let reader = Actor::user("ana", &["reader"]);
        let both = Actor::user("ben", &["reader", "editor"]);

        assert!(policy.allows(&reader, "posts:read"));
        assert!(!policy.allows(&reader, "posts:write"));
        assert!(policy.allows(&both, "posts:read"));
        assert!(policy.allows(&both, "posts:write"));
        for near in [
            "posts:delete",
            "posts:writeall",
            "posts:writ",
            "posts",
            "POSTS:WRITE",
            "posts:write ",
            "users:write",
        ] {
            assert!(!policy.allows(&both, near), "{near:?}");
        }
        Ok(())
    }

    #[test]
    fn an_agent_gets_its_scopes_and_never_the_roles_of_a_user() -> vivuko::Result<()> {
        let policy = blog()?;
        let writer = Actor::agent("editor", &["posts:write"]);
        assert!(policy.allows(&writer, "posts:write"));
        assert!(!policy.allows(&writer, "posts:read"));

        for scope in ["*", "posts:*", "posts", "posts:", ":write", "editor", ""] {
            let agent = Actor::agent("bot", &[scope]);
            for action in ["posts:read", "posts:write"] {
                assert!(
                    !policy.allows(&agent, action),
                    "{scope:?} allowed {action:?}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn a_role_with_a_wildcard_or_a_broken_action_name_is_refused() {
        for action in ["*", "posts:*", "posts", "Posts:Write", "posts:write now"] {
            let refused = Policy::builder()
                .role("editor", &["posts:read", action])
                .build()
                .err()
                .unwrap();
            assert_eq!(refused.code(), "S0907", "{action:?}");
            assert!(refused.message().contains(action), "{}", refused.message());
            assert!(
                refused.message().contains("editor"),
                "{}",
                refused.message()
            );
        }
    }

    proptest! {
        #[test]
        fn a_scope_never_allows_an_action_with_another_name(
            scope in "[a-z*]{1,6}:[a-z*]{1,6}",
            action in "[a-z]{1,6}:[a-z]{1,6}",
        ) {
            prop_assume!(scope != action);
            let policy = Policy::builder().role("editor", &[&action]).build().unwrap();
            prop_assert!(!policy.allows(&Actor::agent("bot", &[&scope]), &action));
        }
    }
}
