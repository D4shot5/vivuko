use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

pub struct Param {
    pub name: String,
    pub ty: String,
}

pub struct Route {
    pub id: String,
    pub file: String,
    pub module: String,
    pub url: String,
    pub params: Vec<Param>,
}

impl Route {
    pub fn group(&self) -> &str {
        self.id.split('/').next().unwrap_or_default()
    }
}

#[derive(Default)]
struct Node<'a> {
    links: Vec<(String, &'a Route)>,
    children: BTreeMap<String, Node<'a>>,
}

impl Node<'_> {
    fn has_params(&self) -> bool {
        self.links.iter().any(|(_, route)| !route.params.is_empty())
            || self.children.values().any(Node::has_params)
    }
}

fn param_name(segment: &str) -> Option<&str> {
    segment.strip_prefix('{')?.strip_suffix('}')
}

fn ident(segment: &str) -> String {
    match param_name(segment) {
        Some(name) => format!("by_{name}"),
        None => segment.replace('-', "_"),
    }
}

fn param_type(source: &str, name: &str) -> String {
    let arguments = source
        .split_once("fn load(")
        .and_then(|(_, rest)| rest.split_once(')'))
        .map_or("", |(arguments, _)| arguments);
    arguments
        .split(',')
        .filter_map(|argument| argument.split_once(':'))
        .find(|(found, _)| found.trim() == name)
        .map_or_else(|| "String".to_owned(), |(_, ty)| ty.trim().to_owned())
}

fn route(root: &Path, file: &Path) -> io::Result<Route> {
    let relative = file.strip_prefix(root).map_err(io::Error::other)?;
    let segments: Vec<String> = relative
        .with_extension("")
        .iter()
        .map(|part| part.to_string_lossy().into_owned())
        .collect();
    let source = fs::read_to_string(file)?;
    let pages = match segments.split_last() {
        Some((last, folders)) if last == "index" => folders,
        _ => segments.as_slice(),
    };
    let names: Vec<String> = segments.iter().map(|segment| ident(segment)).collect();
    Ok(Route {
        id: segments.join("/"),
        file: file.to_string_lossy().replace('\\', "/"),
        module: names.join("_"),
        url: format!("/{}", pages.join("/")),
        params: segments
            .iter()
            .filter_map(|segment| param_name(segment))
            .map(|name| Param {
                name: name.to_owned(),
                ty: param_type(&source, name),
            })
            .collect(),
    })
}

fn walk(folder: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            walk(&path, files)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    Ok(())
}

pub fn scan(routes: &Path, group: Option<&str>) -> io::Result<Vec<Route>> {
    let root = std::path::absolute(routes)?;
    let mut files = Vec::new();
    walk(&group.map_or_else(|| root.clone(), |name| root.join(name)), &mut files)?;
    let mut found = files
        .iter()
        .map(|file| route(&root, file))
        .collect::<io::Result<Vec<_>>>()?;
    found.sort_by(|left, right| left.id.cmp(&right.id));
    Ok(found)
}

pub fn modules(routes: &[Route]) -> String {
    let mut out = String::new();
    for route in routes {
        let _ = writeln!(out, "#[path = \"{}\"]\nmod {};", route.file, route.module);
    }
    out
}

pub fn router(routes: &[Route]) -> String {
    let mut out = String::from(
        "pub fn router() -> fw::axum::Router<app::db::Db> {\n    fw::axum::Router::new()\n",
    );
    for route in routes {
        let _ = writeln!(out, "        .route(\"{}\", {}::route())", route.url, route.module);
    }
    out.push_str("}\n");
    out
}

pub fn group_source(routes: &[Route]) -> String {
    format!("{}{}", modules(routes), router(routes))
}

fn link(out: &mut String, pad: &str, name: &str, route: &Route) {
    let arguments: Vec<String> = route
        .params
        .iter()
        .map(|param| format!("{}: {}", param.name, param.ty))
        .collect();
    let _ = writeln!(out, "{pad}pub fn {name}({}) -> fw::Link {{", arguments.join(", "));
    if route.params.is_empty() {
        let _ = writeln!(out, "{pad}    fw::Link::new(\"{}\")", route.url);
    } else {
        let encoded: Vec<String> = route
            .params
            .iter()
            .map(|param| format!("{0} = fw::encode(&{0})", param.name))
            .collect();
        let _ = writeln!(
            out,
            "{pad}    fw::Link::new(format!(\"{}\", {}))",
            route.url,
            encoded.join(", ")
        );
    }
    let _ = writeln!(out, "{pad}}}");
}

fn module(out: &mut String, name: &str, node: &Node<'_>, depth: usize) {
    let pad = "    ".repeat(depth);
    let _ = writeln!(out, "{pad}pub mod {name} {{");
    if node.has_params() {
        let _ = writeln!(out, "{pad}    use super::*;");
    }
    for (name, route) in &node.links {
        link(out, &format!("{pad}    "), name, route);
    }
    for (name, child) in &node.children {
        module(out, name, child, depth + 1);
    }
    let _ = writeln!(out, "{pad}}}");
}

pub fn links(routes: &[Route]) -> String {
    let mut root = Node::default();
    for route in routes {
        let segments: Vec<&str> = route.id.split('/').collect();
        if let Some((last, folders)) = segments.split_last() {
            let node = folders.iter().fold(&mut root, |node, folder| {
                node.children.entry(ident(folder)).or_default()
            });
            node.links.push((ident(last), route));
        }
    }
    let mut out = String::from("#[allow(dead_code)]\n");
    module(&mut out, "routes", &root, 0);
    out
}

pub fn write_if_changed(path: &Path, text: &str) -> io::Result<()> {
    if fs::read_to_string(path).is_ok_and(|old| old == text) {
        return Ok(());
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, text)
}

fn out_dir() -> io::Result<PathBuf> {
    env::var_os("OUT_DIR")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("OUT_DIR is not set"))
}

pub fn build_app(routes: &Path) -> io::Result<()> {
    println!("cargo:rerun-if-env-changed=VIVUKO_LINKS");
    if let Some(given) = env::var_os("VIVUKO_LINKS") {
        println!("cargo:rerun-if-changed={}", Path::new(&given).display());
        return write_if_changed(&out_dir()?.join("links.rs"), &fs::read_to_string(&given)?);
    }
    println!("cargo:rerun-if-changed={}", routes.display());
    let found = scan(routes, None)?;
    write_if_changed(&out_dir()?.join("links.rs"), &links(&found))?;
    write_if_changed(&out_dir()?.join("routes.rs"), &group_source(&found))
}

pub fn build_group(routes: &Path, group: &str) -> io::Result<()> {
    println!("cargo:rerun-if-changed={}", routes.join(group).display());
    write_if_changed(
        &out_dir()?.join("routes.rs"),
        &group_source(&scan(routes, Some(group))?),
    )
}
