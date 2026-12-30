const STARTS_A_FORMULA: [char; 6] = ['=', '+', '-', '@', '\t', '\r'];

#[must_use]
pub fn defused(cell: &str) -> String {
    if cell.starts_with(STARTS_A_FORMULA) && cell.parse::<f64>().is_err() {
        format!("'{cell}")
    } else {
        cell.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::defused;

    #[test]
    fn cells_that_a_spreadsheet_would_run_as_a_formula_are_defused() {
        for text in ["=1+1", "+cmd", "-2+3", "@SUM(A1)", "\tx", "\rx"] {
            assert!(defused(text).starts_with('\''), "{text}");
        }
        for text in ["alice", "a=b", "-2", "+4.5", ""] {
            assert_eq!(defused(text), text);
        }
    }
}
