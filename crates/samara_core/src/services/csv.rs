pub fn safe_cell(value: &str) -> String {
    let formula_like = value
        .trim_start_matches(char::is_whitespace)
        .starts_with(['=', '+', '-', '@']);
    let value = if formula_like {
        format!("'{value}")
    } else {
        value.to_owned()
    };
    format!("\"{}\"", value.replace('"', "\"\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_fields_and_neutralizes_formulas() {
        assert_eq!(safe_cell("ordinary, value"), "\"ordinary, value\"");
        assert_eq!(safe_cell("=1+1"), "\"'=1+1\"");
        assert_eq!(safe_cell("  @SUM(A1:A2)"), "\"'  @SUM(A1:A2)\"");
        assert_eq!(safe_cell("say \"hi\""), "\"say \"\"hi\"\"\"");
    }
}
