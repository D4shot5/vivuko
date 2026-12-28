pub use {
    ammonia, axum, bytes, cookie, futures, garde, governor, http, hyper, jiff, moka, rand,
    schemars, serde, serde_json, serde_qs, sqlx, thiserror, tokio, tower, tower_http, tracing,
    tracing_subscriber, uuid,
};
#[cfg(feature = "full")]
pub use {
    argon2, genai, image, lettre, metrics_exporter_prometheus, oauth2, object_store, opentelemetry,
    opentelemetry_otlp, redis, tracing_opentelemetry,
};
pub type Db = sqlx::PgPool;
pub struct Error(pub axum::http::StatusCode, pub String);
impl axum::response::IntoResponse for Error {
    fn into_response(self) -> axum::response::Response {
        (self.0, self.1).into_response()
    }
}
impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        Error(axum::http::StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
    }
}
pub type Result<T> = std::result::Result<T, Error>;
pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
pub async fn serve(app: axum::Router) {
    let app = app
        .route("/healthz", axum::routing::get(|| async { "ok" }))
        .layer(tower_http::trace::TraceLayer::new_for_http())
        .layer(tower_http::compression::CompressionLayer::new());
    let l = tokio::net::TcpListener::bind((
        "127.0.0.1",
        std::env::var("PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(4517u16),
    ))
    .await
    .unwrap();
    axum::serve(l, app).await.unwrap();
}
pub struct Link(String);
impl Link {
    pub fn new(url: impl Into<String>) -> Self {
        Self(url.into())
    }
}
impl std::fmt::Display for Link {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(&self.0)
    }
}
pub fn encode(value: &impl std::fmt::Display) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for byte in value.to_string().bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}
