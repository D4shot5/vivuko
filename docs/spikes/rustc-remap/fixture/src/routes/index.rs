use crate::routes;
use rt::prelude::*;

#[page]
fn page() -> View {
    view! {
        <main>
            <h1>"Home"</h1>
            <a href={routes::about()}>"About"</a>
            <a href={routes::users::by_id(7)}>"User 7"</a>
        </main>
    }
}
