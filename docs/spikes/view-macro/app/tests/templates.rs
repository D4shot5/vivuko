use app::{
    rt::{Component, View},
    view,
};
struct Card {
    title: String,
    wide: bool,
    children: View,
    footer: View,
}
impl Component for Card {
    fn view(self) -> View {
        let Card {
            title,
            wide,
            children,
            footer,
        } = self;
        view! { <section data-wide=wide><h3>{title}</h3>{children}<footer>{footer}</footer></section> }
    }
}
struct Badge {
    label: String,
}
impl Component for Badge {
    fn view(self) -> View {
        view! { <b>{self.label}</b> }
    }
}
struct Post {
    id: i64,
    title: String,
    tags: Vec<&'static str>,
    summary: Option<String>,
}
fn post() -> Post {
    Post {
        id: 7,
        title: "A <b> & c".into(),
        tags: vec!["rust", "web"],
        summary: None,
    }
}
enum State {
    Loading,
    Ready(i32),
    Failed { why: String },
}
#[test]
fn t01_text() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(view! { <p>"hi"</p> }.0, "<p>hi</p>");
}
#[test]
fn t02_escape() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(
        view! { <p>{&post.title}</p> }.0,
        "<p>A &lt;b&gt; &amp; c</p>"
    );
}
#[test]
fn t03_static_attr() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(
        view! { <a class="x y" id="z">"a"</a> }.0,
        r#"<a class="x y" id="z">a</a>"#
    );
}
#[test]
fn t04_dyn_attr() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(
        view! { <a href=format!("/p/{}", post.id)>"a"</a> }.0,
        r#"<a href="/p/7">a</a>"#
    );
}
#[test]
fn t05_attr_escape() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(
        view! { <a title=&post.title></a> }.0,
        r#"<a title="A &lt;b&gt; &amp; c"></a>"#
    );
}
#[test]
fn t06_void() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(
        view! { <p>"a"<br>"b"<img src="x.png" alt="x"></p> }.0,
        r#"<p>a<br>b<img src="x.png" alt="x"></p>"#
    );
}
#[test]
fn t07_void_selfclosed() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(
        view! { <input type="text" name="q" /> }.0,
        r#"<input type="text" name="q">"#
    );
}
#[test]
fn t08_bool_attr() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(
        view! { <button disabled=likes == 3 hidden=false>"x"</button> }.0,
        "<button disabled>x</button>"
    );
}
#[test]
fn t09_flag_attr() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(view! { <input required> }.0, "<input required>");
}
#[test]
fn t10_data_aria() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(
        view! { <div data-id=post.id aria-label="x"></div> }.0,
        r#"<div data-id="7" aria-label="x"></div>"#
    );
}
#[test]
fn t11_if() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(view! { @if likes == 3 { <b>"yes"</b> } }.0, "<b>yes</b>");
}
#[test]
fn t12_if_else() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(
        view! { @if likes == 4 { "a" } else if likes == 3 { "b" } else { "c" } }.0,
        "b"
    );
}
#[test]
fn t13_if_let() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(
        view! { @if let Some(s) = &post.summary { <p>{s}</p> } else { "none" } }.0,
        "none"
    );
}
#[test]
fn t14_for() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(
        view! { <ul>@for tag in &post.tags { <li>{tag}</li> }</ul> }.0,
        "<ul><li>rust</li><li>web</li></ul>"
    );
}
#[test]
fn t15_for_pattern() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(
        view! { @for (i, tag) in post.tags.iter().enumerate() { {i} ":" {tag} " " } }.0,
        "0:rust 1:web "
    );
}
#[test]
fn t16_match() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(view! { @match State::Ready(5) { State::Loading => { "…" } State::Ready(n) => { <b>{n}</b> } State::Failed { why } => { {why} } } }.0, "<b>5</b>");
}
#[test]
fn t17_match_commas() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(
        view! { @match likes { 1 | 2 => { "few" }, 3..=9 => { "some" }, _ => { "many" } } }.0,
        "some"
    );
}
#[test]
fn t18_nested() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(view! { @for t in &post.tags { @if *t == "rust" { @match likes { 3 => { <i>{t}</i> } _ => {} } } } }.0, "<i>rust</i>");
}
#[test]
fn t19_component() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(view! { <Badge label="new" /> }.0, "<b>new</b>");
}
#[test]
fn t20_component_children_slot() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(view! { <Card title="Plan" wide=true><p>"x"</p><Card:footer><button>"Save"</button></Card:footer></Card> }.0, "<section data-wide><h3>Plan</h3><p>x</p><footer><button>Save</button></footer></section>");
}
#[test]
fn t21_fragment() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(view! { <><p>"a"</p><p>"b"</p></> }.0, "<p>a</p><p>b</p>");
}
#[test]
fn t22_comment() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(view! { <p>"a"</p><!-- "note" --> }.0, "<p>a</p>");
}
#[test]
fn t23_doctype() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(
        view! { <!DOCTYPE html><html><head><title>{&post.title}</title></head></html> }.0,
        "<!doctype html><html><head><title>A &lt;b&gt; &amp; c</title></head></html>"
    );
}
#[test]
fn t24_option_vec() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(view! { {&post.summary}{&post.tags} }.0, "rustweb");
}
#[test]
fn t25_block_expr() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(view! { <p>{ let n = likes * 2; n }</p> }.0, "<p>6</p>");
}
#[test]
fn t26_event_names() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(
        view! { <button on:click="x" on:keydown.escape="y" use:animate="press">"b"</button> }.0,
        r#"<button on:click="x" on:keydown.escape="y" use:animate="press">b</button>"#
    );
}
#[test]
fn t27_custom_element() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(
        view! { <vivuko-outlet name="main"></vivuko-outlet> }.0,
        r#"<vivuko-outlet name="main"></vivuko-outlet>"#
    );
}
#[test]
fn t28_spread_braced() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(
        view! { <p {..vec![("id", "a".to_string())]}>"x"</p> }.0,
        r#"<p id="a">x</p>"#
    );
}
#[test]
fn t29_gt_in_braces() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(view! { <p hidden={likes > 2}>"x"</p> }.0, "<p hidden>x</p>");
}
#[test]
fn t30_table() {
    let post = post();
    let likes = 3;
    let _ = (&post, likes);
    assert_eq!(view! { <table><tbody>@for t in &post.tags { <tr><td>{t}</td><td class="n">{likes + 1}</td></tr> }</tbody></table> }.0, r#"<table><tbody><tr><td>rust</td><td class="n">4</td></tr><tr><td>web</td><td class="n">4</td></tr></tbody></table>"#);
}
#[test]
fn variants_used() {
    let _ = (State::Loading, State::Failed { why: String::new() });
}
