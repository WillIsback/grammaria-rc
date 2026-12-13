//! Pedagogical notions: every rule is attached to a stable notion
//! (`assets/fr/grammaria/notions.tsv`), which a host application can follow
//! over time even when rule ids change.

use std::collections::HashMap;
use std::path::Path;

/// Notion of the rules that the table does not attach anywhere.
pub const OTHER: &str = "AUTRE";

/// The notions table: labels, then rule id, pattern and category lookups.
#[derive(Default, Debug)]
pub struct Notions {
    labels: HashMap<String, String>,
    exact: HashMap<String, String>,
    /// (`PREFIX*` or `*SUFFIX` pattern, notion), longest pattern first.
    patterns: Vec<(String, String)>,
    categories: HashMap<String, String>,
}

impl Notions {
    /// Parse the table: `= ID<TAB>label` declares a notion; other lines map
    /// a rule id, `PREFIX*`, `*SUFFIX` or `cat:CATEGORY` to a declared notion.
    pub fn parse(text: &str) -> Result<Notions, String> {
        let mut n = Notions::default();
        for (i, line) in text.lines().enumerate() {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, value) = line
                .trim_start_matches("= ")
                .split_once('\t')
                .ok_or_else(|| format!("notions.tsv:{}: missing tab", i + 1))?;
            if line.starts_with("= ") {
                n.labels.insert(key.into(), value.into());
                continue;
            }
            if !n.labels.contains_key(value) {
                return Err(format!("notions.tsv:{}: unknown notion {value}", i + 1));
            }
            if let Some(cat) = key.strip_prefix("cat:") {
                n.categories.insert(cat.into(), value.into());
            } else if key.starts_with('*') || key.ends_with('*') {
                n.patterns.push((key.into(), value.into()));
            } else {
                n.exact.insert(key.into(), value.into());
            }
        }
        n.patterns.sort_by_key(|p| std::cmp::Reverse(p.0.len()));
        Ok(n)
    }

    /// Load `dir/notions.tsv`; an empty table when the file is missing.
    pub fn load(dir: &Path) -> std::io::Result<Notions> {
        match std::fs::read_to_string(dir.join("notions.tsv")) {
            Ok(text) => Notions::parse(&text)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Notions::default()),
            Err(e) => Err(e),
        }
    }

    /// Notion of a rule: exact id, longest pattern, category, then `AUTRE`;
    /// empty when no table is loaded.
    pub fn of(&self, rule_id: &str, category_id: &str) -> &str {
        if self.labels.is_empty() {
            return "";
        }
        let matches = |p: &str| match (p.strip_prefix('*'), p.strip_suffix('*')) {
            (Some(suffix), _) => rule_id.ends_with(suffix),
            (_, Some(prefix)) => rule_id.starts_with(prefix),
            _ => false,
        };
        self.exact
            .get(rule_id)
            .or_else(|| {
                self.patterns
                    .iter()
                    .find(|(p, _)| matches(p))
                    .map(|(_, n)| n)
            })
            .or_else(|| self.categories.get(category_id))
            .map_or(OTHER, String::as_str)
    }

    /// Label of a notion.
    pub fn label(&self, notion: &str) -> Option<&str> {
        self.labels.get(notion).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_order_is_exact_pattern_category_other() {
        let n =
            Notions::parse("= A\ta\n= B\tb\n= AUTRE\tautre\nX_Y\tA\nX_*\tB\n*_Y\tA\ncat:C\tB\n")
                .unwrap();
        assert_eq!(n.of("X_Y", "C"), "A");
        assert_eq!(n.of("X_Z", "D"), "B");
        assert_eq!(n.of("Z_Y", "D"), "A");
        assert_eq!(n.of("Z", "C"), "B");
        assert_eq!(n.of("Z", "D"), OTHER);
        assert_eq!(n.label("A"), Some("a"));
        assert!(Notions::parse("X\tNOPE\n").is_err());
        assert_eq!(Notions::default().of("X", "C"), "");
    }

    #[test]
    fn the_shipped_table_parses_and_declares_other() {
        let text = include_str!("../assets/fr/grammaria/notions.tsv");
        let n = Notions::parse(text).unwrap();
        assert_eq!(n.label(OTHER), Some("Autre"));
        assert_eq!(n.of("ON_ONT", "CAT_HOMONYMES_PARONYMES"), "PAIRE:on/ont");
    }
}
