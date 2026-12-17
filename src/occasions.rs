//! Occasions: the agreements the engine checked in a text, right or wrong,
//! so that a host application can see a rule being used and not only broken.
//!
//! Subject-verb agreement: a conjugated verb (every reading indicative,
//! subjunctive, conditional, or imperative which a subject rules out) whose subject stands just before it, past the
//! object pronouns and the negation: a subject pronoun, a noun, a proper
//! noun or the relative « qui ». Narrow on purpose: an occasion must be one.

use crate::api::{Match, Occasion};
use crate::engine::token::{Readings, Sentence};

pub const SUBJECT_VERB: &str = "ACCORD_SUJET_VERBE";

/// Words that may stand between a subject and its verb.
const BETWEEN: &[&str] = &[
    "ne", "n'", "me", "m'", "te", "t'", "se", "s'", "le", "la", "les", "l'", "lui", "leur", "y",
    "en", "nous", "vous",
];

fn tags(t: &Readings) -> impl Iterator<Item = &'static str> + '_ {
    t.readings.iter().filter_map(|r| r.pos())
}

fn is_conjugated(t: &Readings) -> bool {
    let mut any = false;
    for tag in tags(t) {
        let finite =
            tag.starts_with("V ") && [" ind ", " sub ", " con "].iter().any(|m| tag.contains(m));
        // An imperative reading is no verb form with a subject before it.
        if !finite && !tag.starts_with("V imp ") && !matches!(tag, "SENT_END" | "PARA_END") {
            return false;
        }
        any |= finite;
    }
    any
}

fn is_subject(t: &Readings) -> bool {
    let word = t.token.to_lowercase();
    word == "qui"
        || matches!(word.as_str(), "ce" | "c'" | "cela" | "ça")
        || tags(t)
            .any(|g| g.starts_with("R pers suj") || g.starts_with("N ") || g.starts_with("Z "))
}

/// The words before a verb end with its subject, past the words that may
/// stand between them; failing that, « nous » or « vous » among those words
/// is the subject (« les commandes que nous avons »).
fn has_subject(before: &[&Readings]) -> bool {
    let lower = |t: &Readings| t.token.to_lowercase();
    let k = before
        .iter()
        .rposition(|t| !BETWEEN.contains(&lower(t).as_str()));
    k.is_some_and(|k| is_subject(before[k]))
        || before[k.map_or(0, |k| k + 1)..]
            .iter()
            .any(|t| matches!(lower(t).as_str(), "nous" | "vous"))
}

/// Subject-verb occasions of the analysed `sentences` (each starting at the
/// byte offset given in `starts`), marked wrong where a match of that notion
/// touches the verb; such matches with no occasion found are added as wrong.
pub fn subject_verb(sentences: &[Sentence], starts: &[usize], matches: &[Match]) -> Vec<Occasion> {
    let wrong: Vec<&Match> = matches
        .iter()
        .filter(|m| m.notion == SUBJECT_VERB)
        .collect();
    let touches = |m: &Match, a: usize, b: usize| m.offset < b && a < m.offset + m.length.max(1);
    let mut out = Vec::new();
    for (s, &start) in sentences.iter().zip(starts) {
        let words: Vec<&Readings> = s.non_ws.iter().map(|&i| &s.tokens[i]).collect();
        for (i, verb) in words.iter().enumerate().skip(1) {
            if !is_conjugated(verb) {
                continue;
            }
            if !has_subject(&words[1..i]) {
                continue;
            }
            let (a, b) = (start + verb.start_pos, start + verb.end_pos());
            let ok = !wrong.iter().any(|m| touches(m, a, b));
            out.push(Occasion {
                notion: SUBJECT_VERB.into(),
                offset: a,
                length: b - a,
                ok,
            });
        }
    }
    for m in wrong {
        if !out
            .iter()
            .any(|o| touches(m, o.offset, o.offset + o.length))
        {
            out.push(Occasion {
                notion: SUBJECT_VERB.into(),
                offset: m.offset,
                length: m.length,
                ok: false,
            });
        }
    }
    out.sort_by_key(|o| o.offset);
    out
}
