use std::env;
use std::error::Error;
use std::fs;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn Error>> {
    let app = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    let out = PathBuf::from(env::var("OUT_DIR")?);
    println!("cargo::rerun-if-changed=src/routes");
    let generated = codegen::generate(&app)?;
    fs::write(out.join("routes.rs"), generated.code)?;
    fs::write(out.join("routes.rs.map.json"), generated.map)?;
    Ok(())
}
