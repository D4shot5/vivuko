use std::rc::Rc;

use rt::prelude::*;

#[loader]
async fn load(db: Db) -> Result<u32> {
    let §bonus = Rc::new(1);
    let visits = db.visits().await?;
    Ok(visits + *bonus)
}

#[page]
fn page(visits: u32) -> View {
    view! {
        <p>"Visits: " {visits}</p>
    }
}
