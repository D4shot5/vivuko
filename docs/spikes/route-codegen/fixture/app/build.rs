fn main() -> std::io::Result<()> {
    codegen::build_app(std::path::Path::new("src/routes"))
}
