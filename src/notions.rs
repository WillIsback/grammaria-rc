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

    /// The notion of a match: its rule's, unless the one word that the
    /// suggestion changes and its replacement are two forms of the same
    /// declared pair (`PAIRE:a/à`), whatever rule found the confusion.
    pub fn of_match(
        &self,
        rule_id: &str,
        category_id: &str,
        words: &str,
        suggestions: &[String],
    ) -> &str {
        let norm = |s: &str| s.trim().to_lowercase().replace('’', "'");
        let words = norm(words);
        let changed = |s: &String| {
            let s = norm(s);
            let (a, b): (Vec<&str>, Vec<&str>) = (
                words.split_whitespace().collect(),
                s.split_whitespace().collect(),
            );
            let diff: Vec<(&str, &str)> = a
                .iter()
                .zip(&b)
                .filter(|(x, y)| x != y)
                .map(|(x, y)| (*x, *y))
                .collect();
            match diff[..] {
                [(x, y)] if a.len() == b.len() => (x.to_string(), y.to_string()),
                _ => (words.clone(), s),
            }
        };
        // `c'` → `s'` names the pair `c'est / s'est`: same ending after both.
        let same_pair = |forms: &[&str], (w, s): &(String, String)| {
            w != s
                && forms.iter().any(|f| {
                    f.strip_prefix(w.as_str())
                        .filter(|r| r.is_empty() || w.ends_with('\''))
                        .is_some_and(|rest| {
                            forms
                                .iter()
                                .any(|g| g.strip_prefix(s.as_str()) == Some(rest))
                        })
                })
        };
        let changes: Vec<(String, String)> = suggestions.iter().map(changed).collect();
        let pair = self.labels.keys().find(|n| {
            n.strip_prefix("PAIRE:").is_some_and(|forms| {
                let forms: Vec<&str> = forms.split('/').collect();
                changes.iter().any(|c| same_pair(&forms, c))
            })
        });
        pair.map_or_else(|| self.of(rule_id, category_id), String::as_str)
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
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(
            n.of_match("SONT_SON", "X", "Sont", &s(&["son"])),
            "PAIRE:son/sont"
        );
        assert_eq!(
            n.of_match("CE_SE", "X", "c’est", &s(&["s'est"])),
            "PAIRE:c'est/s'est"
        );
        assert_eq!(n.of_match("ON_ONT", "X", "on", &s(&["en"])), "PAIRE:on/ont");
    }
}
