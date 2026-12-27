use sqlformat::{FormatOptions, Indent, QueryParams};

pub fn format_sql(input: &str, indent_spaces: u8, uppercase_keywords: bool) -> String {
    let opts = FormatOptions {
        indent: Indent::Spaces(indent_spaces),
        uppercase: Some(uppercase_keywords),
        lines_between_queries: 2,
        ..Default::default()
    };
    sqlformat::format(input, &QueryParams::None, &opts)
}

#[derive(Debug, Clone)]
pub struct SqlInspection {
    pub statement_kind: String,
    pub clauses: Vec<&'static str>,
    pub warnings: Vec<String>,
}

pub fn inspect_sql(input: &str) -> SqlInspection {
    let upper = input.to_ascii_uppercase();
    let first_word = upper
        .split_whitespace()
        .next()
        .unwrap_or("UNKNOWN")
        .to_string();
    let mut clauses = Vec::new();
    for kw in [
        "SELECT", "FROM", "JOIN", "WHERE", "GROUP BY", "HAVING", "ORDER BY", "LIMIT", "OFFSET",
        "UNION", "WITH",
    ] {
        if upper.contains(kw) {
            clauses.push(kw);
        }
    }
    let mut warnings = Vec::new();
    if first_word == "SELECT" && upper.contains("SELECT *") {
        warnings
            .push("Uses SELECT *; explicit columns improve query stability and bandwidth.".into());
    }
    if matches!(first_word.as_str(), "DELETE" | "UPDATE") && !upper.contains("WHERE") {
        warnings.push(format!(
            "{first_word} statement has no WHERE clause and may affect every row."
        ));
    }
    SqlInspection {
        statement_kind: first_word,
        clauses,
        warnings,
    }
}
