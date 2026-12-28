use std::fs;
use std::path::{Path, PathBuf};

use proc_macro2::Span;
use quote::ToTokens;
use syn::spanned::Spanned;
use syn::{FnArg, Item, ItemFn, Pat};

use crate::Error;

#[derive(Clone, Copy)]
pub(crate) struct Place {
    pub(crate) line: usize,
    pub(crate) col: usize,
}

pub(crate) struct Argument {
    pub(crate) name: String,
    pub(crate) ty: String,
    pub(crate) name_at: Place,
    pub(crate) ty_at: Place,
}

pub(crate) struct Function {
    pub(crate) at: Place,
    pub(crate) arguments: Vec<Argument>,
}

pub(crate) struct RouteFile {
    pub(crate) file: String,
    pub(crate) module: String,
    pub(crate) segments: Vec<String>,
    pub(crate) layout: bool,
    pub(crate) loader: Option<Function>,
    pub(crate) page: Option<Function>,
}

impl RouteFile {
    pub(crate) fn params(&self) -> impl Iterator<Item = &str> {
        self.segments
            .iter()
            .filter_map(|segment| param_name(segment))
    }

    pub(crate) fn anchor(&self) -> Place {
        self.loader
            .as_ref()
            .or(self.page.as_ref())
            .map_or(Place { line: 1, col: 1 }, |function| function.at)
    }

    pub(crate) fn pattern(&self) -> String {
        format!("/{}", self.segments.join("/"))
    }
}

pub(crate) fn param_name(segment: &str) -> Option<&str> {
    segment.strip_prefix('{')?.strip_suffix('}')
}

pub(crate) fn rust_name(segment: &str) -> String {
    param_name(segment).map_or_else(|| segment.to_owned(), |param| format!("by_{param}"))
}

pub(crate) fn scan(app: &Path) -> Result<Vec<RouteFile>, Error> {
    let mut paths = Vec::new();
    walk(&app.join("src").join("routes"), &mut paths)?;
    paths.sort();
    paths.iter().map(|path| route_file(app, path)).collect()
}

fn walk(folder: &Path, found: &mut Vec<PathBuf>) -> Result<(), Error> {
    let entries = fs::read_dir(folder).map_err(|error| Error::at(folder, &error))?;
    for entry in entries {
        let path = entry.map_err(|error| Error::at(folder, &error))?.path();
        if path.is_dir() {
            walk(&path, found)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
    Ok(())
}

fn route_file(app: &Path, path: &Path) -> Result<RouteFile, Error> {
    let parts: Vec<String> = path
        .strip_prefix(app)
        .map_err(|error| Error::at(path, &error))?
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    let file = parts.join("/");
    let mut segments: Vec<String> = parts.iter().skip(2).cloned().collect();
    let stem = segments
        .pop()
        .and_then(|name| name.strip_suffix(".rs").map(str::to_owned))
        .unwrap_or_default();
    let layout = stem == "_layout";
    if !layout && stem != "index" {
        segments.push(stem);
    }
    let text = fs::read_to_string(path).map_err(|error| Error::at(path, &error))?;
    let parsed = syn::parse_file(&text).map_err(|error| Error::at(path, &error))?;
    Ok(RouteFile {
        module: module_name(&segments, layout),
        loader: function(&parsed, "loader"),
        page: function(&parsed, "page"),
        file,
        segments,
        layout,
    })
}

fn module_name(segments: &[String], layout: bool) -> String {
    let mut names: Vec<String> = segments.iter().map(|segment| rust_name(segment)).collect();
    if layout {
        names.push("layout".to_owned());
    }
    if names.is_empty() {
        names.push("index".to_owned());
    }
    names.join("_")
}

fn function(file: &syn::File, attribute: &str) -> Option<Function> {
    file.items.iter().find_map(|item| match item {
        Item::Fn(function) if has_attribute(function, attribute) => Some(describe(function)),
        _ => None,
    })
}

fn has_attribute(function: &ItemFn, name: &str) -> bool {
    function
        .attrs
        .iter()
        .any(|attribute| attribute.path().is_ident(name))
}

fn describe(function: &ItemFn) -> Function {
    let arguments = function
        .sig
        .inputs
        .iter()
        .filter_map(|input| match input {
            FnArg::Typed(typed) => match typed.pat.as_ref() {
                Pat::Ident(pattern) => Some(Argument {
                    name: pattern.ident.to_string(),
                    ty: typed
                        .ty
                        .span()
                        .source_text()
                        .unwrap_or_else(|| typed.ty.to_token_stream().to_string()),
                    name_at: place(pattern.ident.span()),
                    ty_at: place(typed.ty.span()),
                }),
                _ => None,
            },
            FnArg::Receiver(_) => None,
        })
        .collect();
    Function {
        at: place(function.sig.ident.span()),
        arguments,
    }
}

fn place(span: Span) -> Place {
    let start = span.start();
    Place {
        line: start.line,
        col: start.column + 1,
    }
}
