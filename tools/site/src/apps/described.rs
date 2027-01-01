use serde::Serialize;

const POINT: &str = "- ";

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Block {
    Text(String),
    List(Vec<String>),
}

pub fn blocks(text: &str) -> Vec<Block> {
    let mut found: Vec<Block> = Vec::new();
    let mut is_open = false;
    for line in text.lines().map(str::trim) {
        if line.is_empty() {
            is_open = false;
            continue;
        }
        let last = found.last_mut().filter(|_| is_open);
        match (line.strip_prefix(POINT), last) {
            (Some(point), Some(Block::List(points))) => points.push(point.to_owned()),
            (Some(point), _) => found.push(Block::List(vec![point.to_owned()])),
            (None, Some(Block::Text(text))) => continued(text, line),
            (None, Some(Block::List(points))) => {
                points
                    .iter_mut()
                    .last()
                    .into_iter()
                    .for_each(|point| continued(point, line));
            }
            (None, None) => found.push(Block::Text(line.to_owned())),
        }
        is_open = true;
    }
    found
}

fn continued(text: &mut String, line: &str) {
    text.push(' ');
    text.push_str(line);
}

#[cfg(test)]
mod tests {
    use super::{Block, blocks};

    #[test]
    fn a_description_is_paragraphs_and_lists_and_everything_else_is_text() {
        let list =
            |points: &[&str]| Block::List(points.iter().map(|one| (*one).to_owned()).collect());

        let found = blocks("One\ntwo\n\n- a\n- b\n  c\n\n<b>x</b> [y](z)");

        let text = |text: &str| Block::Text(text.to_owned());
        assert_eq!(
            found,
            [
                text("One two"),
                list(&["a", "b c"]),
                text("<b>x</b> [y](z)")
            ]
        );
    }
}
