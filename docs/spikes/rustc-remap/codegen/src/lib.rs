use std::collections::BTreeSet;
use std::fmt;
use std::path::Path;

use serde_json::json;

mod output;
mod scan;

use output::{Origin, Output};
use scan::{Argument, RouteFile, param_name, rust_name};

pub struct Generated {
    pub code: String,
    pub map: String,
}

#[derive(Debug)]
pub struct Error(String);

impl Error {
    fn at(path: &Path, cause: &dyn fmt::Display) -> Self {
        Self(format!("{}: {cause}", path.display()))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

pub fn generate(app: &Path) -> Result<Generated, Error> {
    let files = scan::scan(app)?;
    let mut output = Output::new();
    modules(&mut output, app, &files);
    links(&mut output, &files);
    param_checks(&mut output, &files);
    for route in files.iter().filter(|file| !file.layout) {
        handler(&mut output, &files, route)?;
    }
    serve(&mut output, &files);
    Ok(output.finish())
}

fn modules(output: &mut Output, app: &Path, files: &[RouteFile]) {
    for file in files {
        let path = file
            .file
            .split('/')
            .fold(app.to_path_buf(), |path, part| path.join(part));
        output.line(&format!("#[path = {:?}]", path.display().to_string()));
        output.line(&format!("mod {};", file.module));
    }
    output.line("");
}

fn chain<'a>(files: &'a [RouteFile], route: &'a RouteFile) -> Vec<&'a RouteFile> {
    let mut layouts: Vec<&RouteFile> = files
        .iter()
        .filter(|file| file.layout && route.segments.starts_with(&file.segments))
        .collect();
    layouts.sort_by_key(|layout| layout.segments.len());
    layouts.push(route);
    layouts
}

fn declarations<'a>(
    files: &'a [RouteFile],
    route: &'a RouteFile,
    param: &str,
) -> Vec<(&'a RouteFile, &'a Argument)> {
    chain(files, route)
        .into_iter()
        .filter_map(|file| {
            let loader = file.loader.as_ref()?;
            let argument = loader
                .arguments
                .iter()
                .find(|argument| argument.name == param)?;
            Some((file, argument))
        })
        .collect()
}

fn links(output: &mut Output, files: &[RouteFile]) {
    output.line("pub mod routes {");
    let mut open: Vec<String> = Vec::new();
    for route in files.iter().filter(|file| !file.layout) {
        let mut modules: Vec<String> = route
            .segments
            .iter()
            .map(|segment| rust_name(segment))
            .collect();
        let function = modules.pop().unwrap_or_else(|| "index".to_owned());
        let shared = open
            .iter()
            .zip(&modules)
            .take_while(|(open, wanted)| open == wanted)
            .count();
        while open.len() > shared {
            open.pop();
            output.line(&format!("{}}}", indent(open.len() + 1)));
        }
        for module in modules.iter().skip(shared) {
            output.line(&format!("{}pub mod {module} {{", indent(open.len() + 1)));
            open.push(module.clone());
        }
        link(output, files, route, &function, open.len() + 1);
    }
    while open.pop().is_some() {
        output.line(&format!("{}}}", indent(open.len() + 1)));
    }
    output.line("}");
    output.line("");
}

fn indent(depth: usize) -> String {
    "    ".repeat(depth)
}

fn link(output: &mut Output, files: &[RouteFile], route: &RouteFile, function: &str, depth: usize) {
    let pad = indent(depth);
    output.plain(&format!("{pad}pub fn "));
    output.mapped(
        function,
        &Origin::new(
            &route.file,
            route.anchor(),
            "this route file makes the link",
        ),
    );
    output.plain("(");
    for (index, param) in route.params().enumerate() {
        if index > 0 {
            output.plain(", ");
        }
        match param_origin(files, route, param) {
            Some((origin, ty)) => output.mapped(&format!("{param}: {ty}"), &origin),
            None => output.plain(&format!("{param}: String")),
        }
    }
    output.line(") -> ::rt::Link {");
    output.plain(&format!("{pad}    ::rt::Link::root()"));
    for segment in &route.segments {
        match param_name(segment) {
            Some(param) => {
                output.plain(".param(");
                match param_origin(files, route, param) {
                    Some((origin, _)) => output.mapped(&format!("&{param}"), &origin),
                    None => output.plain(&format!("&{param}")),
                }
                output.plain(")");
            }
            None => output.plain(&format!(".segment({segment:?})")),
        }
    }
    output.line("");
    output.line(&format!("{pad}}}"));
}

fn param_origin<'a>(
    files: &'a [RouteFile],
    route: &'a RouteFile,
    param: &str,
) -> Option<(Origin, &'a str)> {
    let (file, argument) = declarations(files, route, param).into_iter().next()?;
    let origin = Origin::new(
        &file.file,
        argument.ty_at,
        format!("the type of route param `{param}`"),
    );
    Some((origin, &argument.ty))
}

fn param_checks(output: &mut Output, files: &[RouteFile]) {
    let mut checked = BTreeSet::new();
    for route in files.iter().filter(|file| !file.layout) {
        for param in route.params() {
            let declared = declarations(files, route, param);
            let Some(((first_file, first), later)) = declared.split_first() else {
                continue;
            };
            for (file, argument) in later {
                if !checked.insert((file.file.as_str(), param)) {
                    continue;
                }
                let mut origin = Origin::new(
                    &file.file,
                    argument.name_at,
                    format!(
                        "route param `{param}` is `{}` in {}",
                        first.ty, first_file.file
                    ),
                );
                origin.code = Some("S0107");
                origin.evidence = Some(json!({
                    "expected": first.ty,
                    "found": argument.ty,
                    "declared_by": format!("{}:{}", first_file.file, first.name_at.line),
                }));
                output.mapped(
                    &format!(
                        "const _: fn({}) -> {} = |param| param;",
                        argument.ty, first.ty
                    ),
                    &origin,
                );
                output.line("");
            }
        }
    }
    output.line("");
}

fn handler(output: &mut Output, files: &[RouteFile], route: &RouteFile) -> Result<(), Error> {
    let layouts: Vec<&RouteFile> = chain(files, route)
        .into_iter()
        .filter(|file| file.layout && file.loader.is_some())
        .collect();
    let takes_data = route
        .page
        .as_ref()
        .and_then(|page| page.arguments.first())
        .map(|argument| argument.name_at);
    if takes_data.is_some() && route.loader.is_none() {
        return Err(Error(format!(
            "{}: the page takes data but the file has no loader",
            route.file
        )));
    }
    let cx = if layouts.is_empty() && route.loader.is_none() {
        "_cx"
    } else {
        "cx"
    };
    output.line(&format!(
        "async fn serve_{}({cx}: &::rt::Cx) -> ::rt::Result<::rt::View> {{",
        route.module
    ));
    for layout in layouts {
        output.line(&format!("    {}::route_loader(cx).await?;", layout.module));
    }
    let module = &route.module;
    match (&route.loader, &route.page, takes_data) {
        (Some(loader), Some(_), Some(page_argument)) => {
            output.line(&format!(
                "    let data = {module}::route_loader(cx).await?;"
            ));
            output.plain(&format!("    Ok({module}::route_page("));
            output.mapped(
                "data",
                &Origin::new(
                    &route.file,
                    page_argument,
                    format!(
                        "the page takes what the loader on line {} returns",
                        loader.at.line
                    ),
                ),
            );
            output.line("))");
        }
        (loader, page, _) => {
            if loader.is_some() {
                output.line(&format!("    {module}::route_loader(cx).await?;"));
            }
            if page.is_some() {
                output.line(&format!("    Ok({module}::route_page())"));
            } else {
                output.line("    Ok(::rt::View::empty())");
            }
        }
    }
    output.line("}");
    output.line("");
    Ok(())
}

fn serve(output: &mut Output, files: &[RouteFile]) {
    output.line("pub async fn serve(path: &str) -> ::rt::Result<::rt::View> {");
    for route in files.iter().filter(|file| !file.layout) {
        output.line(&format!(
            "    if let Some(cx) = ::rt::Cx::matching({:?}, path) {{",
            route.pattern()
        ));
        output.line(&format!(
            "        return serve_{}(&cx).await;",
            route.module
        ));
        output.line("    }");
    }
    output.line("    Err(::rt::Error::not_found(path))");
    output.line("}");
}
