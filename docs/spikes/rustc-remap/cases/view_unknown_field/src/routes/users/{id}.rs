use crate::routes;
use rt::prelude::*;

pub struct User {
    pub id: u32,
    pub name: String,
}

#[loader]
async fn load(id: u32, db: Db) -> Result<User> {
    let name = db.user_name(id).await?;
    Ok(User { id, name })
}

#[page]
fn page(user: User) -> View {
    view! {
        <main>
            <h1>"♥ " {&user.§title}</h1>
            <a href={routes::users::by_id(user.id + 1)}>"Next"</a>
        </main>
    }
}
