//! End-to-end tests of the public API on the shipped assets.

#![allow(deprecated)] // the engine's internal modules, deprecated for other crates
use std::path::PathBuf;
use std::sync::OnceLock;

use grammaria::api::{CheckOptions, Engine, Match, OffsetUnit};

fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let dir = std::env::var("GRAMMARIA_DATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/fr"));
        Engine::load(&dir).expect("the shipped assets load")
    })
}

fn check(text: &str) -> Vec<Match> {
    engine().check(text, true)
}

fn found<'a>(matches: &'a [Match], rule: &str) -> Option<&'a Match> {
    matches.iter().find(|m| m.rule_id == rule)
}

#[test]
fn subject_verb_agreement_is_found_with_its_correction() {
    let text = "Les enfants mange des pommes.";
    let matches = check(text);
    let m = found(&matches, "ACCORD_SUJET_VERBE").expect("agreement error");
    assert_eq!(&text[m.offset..m.offset + m.length], "mange");
    assert_eq!(m.suggestions, ["mangent"]);
    assert_eq!(m.sentence, text);
}

#[test]
fn infinitive_after_auxiliary_is_found() {
    let matches = check("Elle a manger trois pommes.");
    let m = found(&matches, "R_VAVOIR_VINF").expect("participle expected");
    assert_eq!(m.suggestions, ["mangé"]);
}

#[test]
fn correct_text_is_clean() {
    for text in [
        "Les enfants mangent des pommes.",
        "Elle a mangé trois pommes hier soir.",
        "Nous sommes arrivés à la gare avant le départ du train.",
        "Il faut que tu viennes demain, car la réunion est importante.",
    ] {
        let matches = check(text);
        assert!(
            matches.is_empty(),
            "{text}: {:?}",
            matches.iter().map(|m| &m.full_rule_id).collect::<Vec<_>>()
        );
    }
}

#[test]
fn offsets_are_bytes_and_utf16_units_on_request() {
    let text = "Été comme hiver, les enfants mange des pommes.";
    let matches = check(text);
    let m = found(&matches, "ACCORD_SUJET_VERBE").expect("agreement error");
    assert_eq!(m.offset, text.find("mange").unwrap());
    let json = engine().check_json(text, true, OffsetUnit::Utf16);
    // "Été" is 5 bytes and 3 UTF-16 units.
    assert!(
        json.contains(&format!("\"offset\":{}", m.offset - 2)),
        "{json}"
    );
}

#[test]
fn typographic_apostrophes_do_not_shift_positions() {
    let text = "Aujourd’hui, les enfants mange des pommes.";
    let matches = check(text);
    let m = found(&matches, "ACCORD_SUJET_VERBE").expect("agreement error");
    assert_eq!(&text[m.offset..m.offset + m.length], "mange");
}

#[test]
fn analysis_tags_a_simple_sentence() {
    let sentences = engine().analyze("Le chat dort.");
    assert_eq!(sentences.len(), 1);
    let words: Vec<(&str, Vec<&str>)> = sentences[0]
        .tokens
        .iter()
        .filter(|t| !t.is_whitespace)
        .map(|t| {
            (
                &*t.token,
                t.readings.iter().filter_map(|r| r.pos()).collect(),
            )
        })
        .collect();
    let tags = |word: &str| &words.iter().find(|w| w.0 == word).expect("token").1;
    assert!(tags("Le").contains(&"D m s"), "{words:?}");
    assert!(tags("chat").contains(&"N m s"), "{words:?}");
    assert!(tags("dort").contains(&"V ind pres 3 s"), "{words:?}");
}

#[test]
fn engine_serves_framed_requests_with_utf16_offsets() {
    let text = "Les enfants mange.";
    let input = format!("7 {}\n{}", text.len(), text);
    let mut out = Vec::new();
    engine().serve(input.as_bytes(), &mut out, true).unwrap();
    let out = String::from_utf8(out).unwrap();
    let mut lines = out.lines();
    assert_eq!(lines.next(), Some("{\"ready\":true}"));
    let answer = lines.next().unwrap();
    assert!(answer.starts_with("{\"id\":7,\"matches\":["), "{answer}");
    assert!(answer.contains("ACCORD_SUJET_VERBE"), "{answer}");
}

#[test]
fn engine_serve_stops_on_a_malformed_header() {
    let mut out = Vec::new();
    assert!(engine()
        .serve("not a header\n".as_bytes(), &mut out, true)
        .is_err());
}

#[test]
fn own_rule_files_are_loaded() {
    let matches = check("Elle semble être totalement ruiné.");
    assert!(
        matches.iter().any(|m| m.rule_id.starts_with("GRM_")),
        "{:?}",
        matches.iter().map(|m| &m.full_rule_id).collect::<Vec<_>>()
    );
}

/// The engine keeps `<suggestion>` markup in its messages; none of it may
/// reach the JSON a display reads.
#[test]
fn json_messages_carry_no_markup() {
    let text = "Elle a manger trois pommes. Peut être qu'il viendra. Les enfants mange des pommes. Il faut que tu vient. Je vous serai grée de répondre.";
    let raw = check(text);
    assert!(
        raw.iter().any(|m| m.message.contains("<suggestion>")),
        "the sample must fire a rule whose message has markup"
    );
    let json = engine().check_json(text, true, OffsetUnit::Utf16);
    assert!(
        !json.contains("suggestion>"),
        "markup in the JSON output: {json}"
    );
    assert!(
        json.contains("«\u{a0}"),
        "suggestions are quoted for the reader"
    );
}

#[test]
fn every_rule_on_the_benches_has_a_notion_and_few_fall_in_other() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("eval/bench");
    let corpus = std::fs::read_to_string(root.join("corpus.txt")).unwrap();
    let gl = std::fs::read_to_string(root.join("gl.txt")).unwrap();
    let (mut total, mut other) = (0, Vec::new());
    for line in corpus.lines().chain(gl.lines().take(3000)) {
        for m in check(line) {
            assert!(
                engine().notions().label(&m.notion).is_some(),
                "{}",
                m.rule_id
            );
            total += 1;
            if m.notion == grammaria::notions::OTHER {
                other.push(m.rule_id);
            }
        }
    }
    assert!(total > 1000, "{total} matches");
    assert!(
        other.len() * 100 <= total * 5,
        "{} of {total} in AUTRE: {other:?}",
        other.len()
    );
    let m = check("Les enfants mange des pommes.");
    assert_eq!(
        found(&m, "ACCORD_SUJET_VERBE").unwrap().notion,
        "ACCORD_SUJET_VERBE"
    );
}

#[test]
fn occasions_mark_each_subject_verb_agreement_right_or_wrong() {
    let text = "Nous partons demain. Les résultats de l'enquête est bon.";
    let options = CheckOptions {
        style: false,
        occasions: true,
    };
    let (_, occasions) = engine().check_with(text, &options);
    let seen: Vec<(&str, bool)> = occasions
        .iter()
        .map(|o| (&text[o.offset..o.offset + o.length], o.ok))
        .collect();
    assert_eq!(seen, [("partons", true), ("est", false)]);
    assert!(occasions.iter().all(|o| o.notion == "ACCORD_SUJET_VERBE"));
    // Without the option, the output is the one of 0.2.
    assert_eq!(
        engine()
            .check_json_with(text, &CheckOptions::default(), OffsetUnit::Utf16)
            .chars()
            .next(),
        Some('[')
    );
    let json = engine().check_json_with("Ils partent.", &options, OffsetUnit::Utf16);
    assert!(
        json.ends_with(
            r#""occasions":[{"notion":"ACCORD_SUJET_VERBE","offset":4,"length":7,"ok":true}]}"#
        ),
        "{json}"
    );
    let mut out = Vec::new();
    engine()
        .serve("1 12 occasions\nIls partent.".as_bytes(), &mut out, false)
        .unwrap();
    assert!(String::from_utf8(out)
        .unwrap()
        .contains(r#"{"id":1,"matches":[],"occasions":[{"#));
}
