use acloud_base::hidden::without_hidden;

pub(crate) fn one_line(text: &str) -> String {
    let spaced = text.replace(
        |c: char| c.is_control() || "\u{2028}\u{2029}".contains(c),
        " ",
    );
    let shown = without_hidden(&spaced);
    shown.split_whitespace().collect::<Vec<_>>().join(" ")
}
