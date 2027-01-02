include!(concat!(env!("OUT_DIR"), "/routes.rs"));

fn main() -> rt::Result<()> {
    for path in ["/", "/about", "/users/7", "/posts/hello"] {
        let page = rt::block_on(serve(path))?;
        println!("{path}\n{}\n", page.html());
    }
    Ok(())
}
