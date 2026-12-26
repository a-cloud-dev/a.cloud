use std::collections::HashMap;

use acloud_base::Result;
use sqlx::PgConnection;

use crate::Snippet;

const OPTIONS: &str = "StartSel=\u{1}, StopSel=\u{2}, MaxWords=28, MinWords=10, MaxFragments=1";
const SNIPPETS: &str = "SELECT c.id, ts_headline(
        CASE c.lang WHEN 'german' THEN 'search_german'::regconfig
                    WHEN 'english' THEN 'search_english'::regconfig
                    ELSE 'search_simple'::regconfig END,
        c.body,
        websearch_to_tsquery(
            CASE c.lang WHEN 'german' THEN 'search_german'::regconfig
                        WHEN 'english' THEN 'search_english'::regconfig
                        ELSE 'search_simple'::regconfig END, $2),
        $3) AS snippet
    FROM search_chunk c WHERE c.id = ANY($1)";

pub async fn snippets(
    c: &mut PgConnection,
    chunks: &[i64],
    text: &str,
) -> Result<HashMap<i64, Snippet>> {
    if chunks.is_empty() {
        return Ok(HashMap::new());
    }
    let rows: Vec<(i64, String)> = sqlx::query_as(SNIPPETS)
        .bind(chunks)
        .bind(text)
        .bind(OPTIONS)
        .fetch_all(c)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(chunk, marked)| (chunk, parsed(&marked)))
        .collect())
}

fn parsed(marked: &str) -> Snippet {
    let (mut text, mut marks) = (String::new(), Vec::new());
    let (mut count, mut start) = (0usize, None);
    for c in marked.chars() {
        match c {
            '\u{1}' => start = Some(count),
            '\u{2}' => marks.extend(start.take().map(|from| (from, count))),
            c => {
                text.push(c);
                count += 1;
            }
        }
    }
    Snippet { text, marks }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_count_letters_and_not_bytes() {
        let snippet = parsed("f\u{fc}r \u{1}\u{fc}ber\u{2} uns");

        assert_eq!(snippet.text, "f\u{fc}r \u{fc}ber uns");
        assert_eq!(snippet.marks, [(4, 8)]);
    }
}
