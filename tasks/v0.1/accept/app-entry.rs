#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::net::SocketAddr;
    use std::process::Command;
    use std::sync::Arc;

    use vivuko::axum::routing::get;
    use vivuko::tokio::io::{AsyncReadExt, AsyncWriteExt};
    use vivuko::tokio::net::{TcpListener, TcpStream};
    use vivuko::tokio::sync::Notify;
    use vivuko_testing::compile;

    const ROUTE_FILE: &str = "use vivuko::prelude::*;

#[derive(Clone, Serialize)]
pub struct Post {
    title: String,
}

#[loader]
async fn load(id: u32) -> Result<Post> {
    if id == 0 {
        return Err(vivuko::not_found());
    }
    Ok(Post { title: id.to_string() })
}

#[page]
fn page(post: Post) -> View {
    View::text(post.title)
}
";

    const MAIN: &str = "#[vivuko::main]
async fn main() -> vivuko::Result<()> {
    vivuko::serve(vivuko::app!()).await
}
";

    async fn open(address: SocketAddr, path: &str) -> String {
        let mut stream = TcpStream::connect(address).await.unwrap();
        let request =
            format!("GET {path} HTTP/1.1\r\nhost: {address}\r\nconnection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await.unwrap();
        answer
    }

    fn crates_with(features: &[&str]) -> BTreeSet<String> {
        let output = Command::new(env!("CARGO"))
            .args(["tree", "--offline", "--package", "vivuko"])
            .args(["--edges", "normal", "--prefix", "none", "--format", "{p}"])
            .args(features)
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .filter_map(|line| line.split(' ').next())
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn an_app_with_one_line_in_main_serves_its_routes() -> vivuko::Result<()> {
        #[vivuko::main]
        async fn run() -> vivuko::Result<()> {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let app = vivuko::app!().route("/ping", get(|| async { "pong" }));
            vivuko::tokio::select! {
                ended = vivuko::serve_on(listener, app, std::future::pending()) => ended,
                answer = open(address, "/ping") => {
                    assert!(answer.starts_with("HTTP/1.1 200 OK\r\n"), "{answer}");
                    assert!(answer.ends_with("\r\n\r\npong"), "{answer}");
                    Ok(())
                }
            }
        }
        run()?;

        let main = compile(MAIN)?;
        assert!(main.passes(), "{}", main.message());
        Ok(())
    }

    #[test]
    fn a_request_that_is_running_gets_its_answer_before_the_app_stops() -> vivuko::Result<()> {
        #[vivuko::main]
        async fn run() -> vivuko::Result<()> {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let (entered, open_gate) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
            let stop = Arc::new(Notify::new());
            let handler = {
                let (entered, open_gate) = (Arc::clone(&entered), Arc::clone(&open_gate));
                move || async move {
                    entered.notify_one();
                    open_gate.notified().await;
                    "done"
                }
            };
            let app = vivuko::app!().route("/slow", get(handler));

            let (served, answer, ()) = vivuko::tokio::join!(
                vivuko::serve_on(listener, app, stop.notified()),
                open(address, "/slow"),
                async {
                    entered.notified().await;
                    stop.notify_one();
                    vivuko::tokio::task::yield_now().await;
                    open_gate.notify_one();
                }
            );

            assert!(answer.ends_with("\r\n\r\ndone"), "{answer}");
            assert!(TcpStream::connect(address).await.is_err());
            served
        }
        run()
    }

    #[test]
    fn the_prelude_is_the_only_import_a_route_file_needs() -> vivuko::Result<()> {
        let complete = compile(ROUTE_FILE)?;
        assert!(complete.passes(), "{}", complete.message());

        let bare = compile(&ROUTE_FILE.replace("use vivuko::prelude::*;", ""))?;
        assert!(!bare.passes());
        Ok(())
    }

    #[test]
    fn an_app_uses_tokio_axum_and_serde_through_vivuko() -> vivuko::Result<()> {
        let source = "use vivuko::axum::routing::get;
use vivuko::serde::Serialize;

#[derive(Serialize)]
#[serde(crate = \"vivuko::serde\")]
pub struct Health {
    pub ready: bool,
}

#[vivuko::main]
async fn main() -> vivuko::Result<()> {
    vivuko::tokio::task::yield_now().await;
    let app = vivuko::app!().route(\"/ready\", get(|| async { \"yes\" }));
    vivuko::serve(app).await
}
";
        let compiled = compile(source)?;
        assert!(compiled.passes(), "{}", compiled.message());
        Ok(())
    }

    #[test]
    fn the_minimal_features_leave_the_database_and_the_agent_layer_out() {
        let minimal = crates_with(&["--no-default-features", "--features", "ssr,router,security"]);
        assert!(minimal.contains("axum"));
        for left_out in ["sqlx", "vivuko-db", "vivuko-agent"] {
            assert!(!minimal.contains(left_out), "{left_out}");
        }

        let default = crates_with(&[]);
        assert!(default.contains("sqlx"));
        assert!(default.contains("vivuko-db"));
    }
}
