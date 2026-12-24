use vivuko::prelude::*;

#[page]
fn page() -> View {
    view! {
        <h1>"New post"</h1>
        <a href=routes::posts::index()>"All posts"</a>
    }
}
