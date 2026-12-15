#[cfg(feature = "dynamic")]
extern crate fw_dylib as _;
mod routes;
fn main() {
    fw::tokio::runtime::Runtime::new().unwrap().block_on(async {
        let db = fw::sqlx::postgres::PgPoolOptions::new()
            .connect_lazy("postgres://127.0.0.1:1/none")
            .unwrap();
        fw::serve(routes::router().with_state(db)).await;
    });
}
