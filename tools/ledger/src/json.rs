//! The little of JSON that is written here.
pub fn text(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out += "\\\"",
            '\\' => out += "\\\\",
            c if (c as u32) < 0x20 => out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out + "\""
}

pub fn list<T>(items: impl IntoIterator<Item = T>, show: impl Fn(T) -> String) -> String {
    format!(
        "[{}]",
        items.into_iter().map(show).collect::<Vec<_>>().join(",")
    )
}

pub fn texts(items: &[String]) -> String {
    list(items, |s| text(s))
}
