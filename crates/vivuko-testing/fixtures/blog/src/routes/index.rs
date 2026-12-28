use vivuko::prelude::*;

#[page]
fn page() -> View {
    view! {
        <h1>"Blog"</h1>
        <a href=routes::posts::index()>"All posts"</a>
    }
}
