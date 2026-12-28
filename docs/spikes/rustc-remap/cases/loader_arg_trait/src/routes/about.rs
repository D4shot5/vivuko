use rt::prelude::*;

pub struct Clipboard;

#[loader]
async fn load(clipboard: §Clipboard) -> Result<u32> {
    drop(clipboard);
    Ok(1)
}

#[page]
fn page(visits: u32) -> View {
    view! {
        <p>"Visits: " {visits}</p>
    }
}
