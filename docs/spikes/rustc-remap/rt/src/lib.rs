use std::fmt::Write as _;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

pub use macros::{loader, page, view};

pub mod auth;

pub mod prelude {
    pub use crate::{Db, Link, Result, View, loader, page, view};
}

#[derive(Debug)]
pub struct Error(String);

impl Error {
    pub fn not_found(path: &str) -> Self {
        Self(format!("no route matches {path}"))
    }

    fn missing_param(name: &str) -> Self {
        Self(format!("the route has no param {name}"))
    }

    fn bad_param(text: &str) -> Self {
        Self(format!("{text} is not a valid param"))
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

pub type Result<T> = core::result::Result<T, Error>;

pub struct Cx {
    params: Vec<(String, String)>,
}

impl Cx {
    pub fn matching(pattern: &str, path: &str) -> Option<Self> {
        let mut params = Vec::new();
        let mut wanted = pattern.split('/');
        let mut given = path.split('/');
        loop {
            match (wanted.next(), given.next()) {
                (None, None) => return Some(Self { params }),
                (Some(want), Some(got)) => match param_name(want) {
                    Some(name) if !got.is_empty() => params.push((name.to_owned(), got.to_owned())),
                    None if want == got => {}
                    _ => return None,
                },
                _ => return None,
            }
        }
    }

    pub fn param(&self, name: &str) -> Result<&str> {
        self.params
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, text)| text.as_str())
            .ok_or_else(|| Error::missing_param(name))
    }
}

fn param_name(segment: &str) -> Option<&str> {
    segment.strip_prefix('{')?.strip_suffix('}')
}

#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be a loader argument",
    label = "this type cannot be taken from the request",
    note = "a loader argument is a route param or an extractor such as `Db`"
)]
pub trait Arg: Sized {
    fn take(cx: &Cx, name: &str) -> Result<Self>;
}

#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be a route param",
    label = "this type cannot be read from a URL segment"
)]
pub trait Param: Sized {
    fn parse(text: &str) -> Result<Self>;
    fn write(&self, url: &mut String);
}

impl<T: Param> Arg for T {
    fn take(cx: &Cx, name: &str) -> Result<Self> {
        T::parse(cx.param(name)?)
    }
}

impl Param for String {
    fn parse(text: &str) -> Result<Self> {
        Ok(text.to_owned())
    }

    fn write(&self, url: &mut String) {
        url.push_str(self);
    }
}

impl Param for u32 {
    fn parse(text: &str) -> Result<Self> {
        text.parse().map_err(|_| Error::bad_param(text))
    }

    fn write(&self, url: &mut String) {
        let _ = write!(url, "{self}");
    }
}

pub struct Db;

impl Arg for Db {
    fn take(_cx: &Cx, _name: &str) -> Result<Self> {
        Ok(Self)
    }
}

impl Db {
    pub async fn visits(&self) -> Result<u32> {
        Ok(42)
    }

    pub async fn user_name(&self, id: u32) -> Result<String> {
        Ok(format!("user {id}"))
    }

    pub async fn post_title(&self, slug: &str) -> Result<String> {
        Ok(format!("Post {slug}"))
    }
}

pub struct View(String);

impl View {
    pub fn new(html: String) -> Self {
        Self(html)
    }

    pub fn empty() -> Self {
        Self(String::new())
    }

    pub fn html(&self) -> &str {
        &self.0
    }
}

#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be shown in a template",
    label = "this value has no HTML form"
)]
pub trait Render {
    fn render(&self, html: &mut String);
}

impl<T: Render + ?Sized> Render for &T {
    fn render(&self, html: &mut String) {
        (**self).render(html);
    }
}

impl Render for str {
    fn render(&self, html: &mut String) {
        for character in self.chars() {
            match character {
                '&' => html.push_str("&amp;"),
                '<' => html.push_str("&lt;"),
                '>' => html.push_str("&gt;"),
                '"' => html.push_str("&quot;"),
                other => html.push(other),
            }
        }
    }
}

impl Render for String {
    fn render(&self, html: &mut String) {
        self.as_str().render(html);
    }
}

impl Render for u32 {
    fn render(&self, html: &mut String) {
        let _ = write!(html, "{self}");
    }
}

impl Render for View {
    fn render(&self, html: &mut String) {
        html.push_str(&self.0);
    }
}

pub struct Link(String);

impl Link {
    pub fn root() -> Self {
        Self(String::new())
    }

    #[must_use]
    pub fn segment(mut self, name: &str) -> Self {
        self.0.push('/');
        self.0.push_str(name);
        self
    }

    #[must_use]
    pub fn param<P: Param>(mut self, value: &P) -> Self {
        self.0.push('/');
        value.write(&mut self.0);
        self
    }
}

impl Render for Link {
    fn render(&self, html: &mut String) {
        if self.0.is_empty() {
            html.push('/');
        } else {
            self.0.as_str().render(html);
        }
    }
}

pub fn send<F: Future + Send>(future: F) -> F {
    future
}

pub fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return output;
        }
    }
}
