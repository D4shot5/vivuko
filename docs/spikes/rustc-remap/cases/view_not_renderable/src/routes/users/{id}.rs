use crate::routes;
use rt::prelude::*;

pub struct Joined(pub u32);

pub struct User {
    pub id: u32,
    pub name: String,
    pub joined: Joined,
}

#[loader]
async fn load(id: u32, db: Db) -> Result<User> {
    let name = db.user_name(id).await?;
    Ok(User {
        id,
        name,
        joined: Joined(2026),
    })
}

#[page]
fn page(user: User) -> View {
    view! {
        <main>
            <h1>{&user.name}</h1>
            <p>"Joined in " {§&user.joined}</p>
            <a href={routes::users::by_id(user.id + 1)}>"Next"</a>
        </main>
    }
}
