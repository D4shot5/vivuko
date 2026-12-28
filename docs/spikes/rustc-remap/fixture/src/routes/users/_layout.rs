use rt::prelude::*;

#[loader]
async fn load(id: u32) -> Result<u32> {
    Ok(id)
}
