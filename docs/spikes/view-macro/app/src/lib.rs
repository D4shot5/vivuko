extern crate self as app;
pub use view_macro::view;
pub mod rt {
    #[derive(Debug, PartialEq, Clone)]
    pub struct View(pub String);
    #[diagnostic::on_unimplemented(
        message = "`{Self}` can't be shown in a template",
        label = "not displayable here"
    )]
    pub trait Render {
        fn render(&self, o: &mut String);
    }
    pub fn esc(s: &str, o: &mut String) {
        for c in s.chars() {
            match c {
                '&' => o.push_str("&amp;"),
                '<' => o.push_str("&lt;"),
                '>' => o.push_str("&gt;"),
                '"' => o.push_str("&quot;"),
                c => o.push(c),
            }
        }
    }
    impl Render for View {
        fn render(&self, o: &mut String) {
            o.push_str(&self.0)
        }
    }
    impl Render for String {
        fn render(&self, o: &mut String) {
            esc(self, o)
        }
    }
    impl Render for str {
        fn render(&self, o: &mut String) {
            esc(self, o)
        }
    }
    macro_rules! num { ($($t:ty)*) => { $(impl Render for $t { fn render(&self, o: &mut String) { o.push_str(&self.to_string()) } })* } }
    num!(i32 i64 u32 u64 usize f64);
    impl<T: Render + ?Sized> Render for &T {
        fn render(&self, o: &mut String) {
            (**self).render(o)
        }
    }
    impl<T: Render> Render for Option<T> {
        fn render(&self, o: &mut String) {
            if let Some(v) = self {
                v.render(o)
            }
        }
    }
    impl<T: Render> Render for Vec<T> {
        fn render(&self, o: &mut String) {
            for v in self {
                v.render(o)
            }
        }
    }
    #[diagnostic::on_unimplemented(
        message = "`{Self}` can't be an attribute value",
        label = "not an attribute value"
    )]
    pub trait Attr {
        fn attr(&self, k: &str, o: &mut String);
    }
    impl Attr for bool {
        fn attr(&self, k: &str, o: &mut String) {
            if *self {
                o.push(' ');
                o.push_str(k)
            }
        }
    }
    macro_rules! at { ($($t:ty)*) => { $(impl Attr for $t { fn attr(&self, k: &str, o: &mut String) { o.push(' '); o.push_str(k); o.push_str("=\""); esc(&self.to_string(), o); o.push('"') } })* } }
    at!(String str i32 i64 u32 u64 usize);
    impl<T: Attr + ?Sized> Attr for &T {
        fn attr(&self, k: &str, o: &mut String) {
            (**self).attr(k, o)
        }
    }
    impl<T: Attr> Attr for Option<T> {
        fn attr(&self, k: &str, o: &mut String) {
            if let Some(v) = self {
                v.attr(k, o)
            }
        }
    }
    pub trait Spread {
        fn spread(&self, o: &mut String);
    }
    impl Spread for Vec<(&'static str, String)> {
        fn spread(&self, o: &mut String) {
            for (k, v) in self {
                v.attr(k, o)
            }
        }
    }
    pub trait Component {
        fn view(self) -> View;
    }
}
