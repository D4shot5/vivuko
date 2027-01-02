use rt::prelude::*;

fn first() -> u32 {
    §missing_one()
}

fn second() -> u32 {
    §missing_two()
}

#[loader]
async fn load() -> Result<u32> {
    Ok(first() + second())
}

#[page]
fn page(visits: u32) -> View {
    view! {
        <p>"Visits: " {visits}</p>
    }
}
