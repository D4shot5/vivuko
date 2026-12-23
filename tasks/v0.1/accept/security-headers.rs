#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{HeaderMap, Request, StatusCode};
    use axum::{Router, routing::get};
    use tower::ServiceExt;
    use vivuko_server::SecurityHeaders;

    const THEME: &str = "document.documentElement.dataset.theme='dark'";
    const THEME_HASH: &str = "'sha256-4GCtlRIa5/po6BIm3cLw/p4RvTTtjKhicVUkjPlNp/s='";

    async fn headers(security: SecurityHeaders, path: &str) -> HeaderMap {
        let app = Router::new()
            .route("/", get(|| async { "home" }))
            .route(
                "/broken",
                get(|| async { StatusCode::INTERNAL_SERVER_ERROR }),
            )
            .route(
                "/loose",
                get(|| async {
                    [
                        ("content-security-policy", "script-src * 'unsafe-inline'"),
                        ("x-frame-options", "ALLOWALL"),
                    ]
                }),
            )
            .layer(security);
        let request = Request::get(path).body(Body::empty()).unwrap();
        app.oneshot(request).await.unwrap().headers().clone()
    }

    fn all<'a>(headers: &'a HeaderMap, name: &str) -> Vec<&'a str> {
        headers
            .get_all(name)
            .iter()
            .map(|value| value.to_str().unwrap())
            .collect()
    }

    fn directive(headers: &HeaderMap, name: &str) -> Vec<String> {
        let policies = all(headers, "content-security-policy");
        assert_eq!(policies.len(), 1);
        policies[0]
            .split(';')
            .map(str::split_whitespace)
            .find_map(|mut words| (words.next() == Some(name)).then(|| words))
            .unwrap()
            .map(ToOwned::to_owned)
            .collect()
    }

    #[tokio::test]
    async fn every_answer_has_the_secure_headers_even_when_it_is_an_error() {
        for path in ["/", "/broken", "/no-such-page"] {
            let headers = headers(SecurityHeaders::new(), path).await;
            for (name, value) in [
                ("x-content-type-options", "nosniff"),
                ("referrer-policy", "strict-origin-when-cross-origin"),
                ("x-frame-options", "DENY"),
                ("cross-origin-opener-policy", "same-origin"),
            ] {
                assert_eq!(all(&headers, name), [value], "{path} {name}");
            }
            for (name, value) in [
                ("default-src", "'self'"),
                ("script-src", "'self'"),
                ("style-src", "'self'"),
                ("object-src", "'none'"),
                ("base-uri", "'self'"),
                ("frame-ancestors", "'none'"),
            ] {
                assert_eq!(directive(&headers, name), [value], "{path} {name}");
            }
        }
    }

    #[tokio::test]
    async fn an_inline_script_is_allowed_by_the_hash_of_exactly_its_text() {
        let security = SecurityHeaders::new().inline_script(THEME);
        let allowed = headers(security, "/").await;
        assert_eq!(directive(&allowed, "script-src"), ["'self'", THEME_HASH]);

        let edited = THEME.replace("dark", "Dark");
        let security = SecurityHeaders::new().inline_script(&edited);
        let other = directive(&headers(security, "/").await, "script-src");
        assert_eq!(other.len(), 2);
        assert_ne!(other[1], THEME_HASH);
    }

    #[tokio::test]
    async fn a_page_can_not_loosen_the_policy_for_itself() {
        let headers = headers(SecurityHeaders::new(), "/loose").await;
        assert_eq!(directive(&headers, "script-src"), ["'self'"]);
        assert_eq!(all(&headers, "x-frame-options"), ["DENY"]);
    }

    #[tokio::test]
    async fn the_policy_is_the_same_on_every_answer_so_a_cached_page_keeps_working() {
        let security = || SecurityHeaders::new().inline_script(THEME);
        let first = headers(security(), "/").await;
        let second = headers(security(), "/").await;
        assert_eq!(
            all(&first, "content-security-policy"),
            all(&second, "content-security-policy")
        );
    }
}
