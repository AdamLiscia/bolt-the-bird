//! Cards push 4, core lane dietrig: checks on the engine's own source. The lane's behaviour tests
//! are in bolt-cards/tests/w4_c_dietrig.rs.

use std::path::{Path, PathBuf};

/// Every .rs file in `dir` and below.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.expect("entry").path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|e| e == "rs") {
            out.push(p);
        }
    }
}

/// The start of a range of trigger numbers declared on this line, as (name, value as written):
/// a `usize` constant that is a big power of two, or whose name ends in `_TRIGGERS`.
fn declares(line: &str) -> Option<(&str, &str)> {
    let line = line.split("//").next()?.trim();
    let (_, rest) = line.split_once("const ")?;
    let (name, rest) = rest.split_once(':')?;
    let (ty, value) = rest.split_once('=')?;
    let value = value.trim().trim_end_matches(';').trim();
    let big = shift(value).is_some_and(|n| n >= 20);
    // `MAX_...` counts triggers; it doesn't number them.
    let named = name.ends_with("_TRIGGERS") && !name.starts_with("MAX_");
    (ty.trim() == "usize" && (big || named)).then_some((name.trim(), value))
}

/// `n` of `1 << n`.
fn shift(value: &str) -> Option<u32> {
    let (one, n) = value.split_once("<<")?;
    (one.trim() == "1").then(|| n.trim().parse().ok()).flatten()
}

/// Lanes give triggers no card definition lists numbers of their own, far above any card's count,
/// with the ability in `Game::trigger_snapshots`. That is searched by source and number, so two
/// lanes with the same numbers would run each other's abilities (lanes F and p1 of the card pushes
/// both started at `1 << 25`; merging them gave no conflict).
///
/// NEW LANES: declare the start in your file as `const OWN_TRIGGERS: usize = 1 << n;` or
/// `const KEPT_TRIGGERS: usize = 1 << n;`, with an `n` from 24 that no other file has. Your range is
/// then `1 << n` up to `1 << (n + 1)`. This test finds it by itself: it reads every source file for
/// constants with a name ending in `_TRIGGERS`, or any `usize` constant of `1 << 20` or more.
#[test]
fn no_two_lanes_share_trigger_numbers() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&src, &mut files);
    // These keep a card's own trigger under its own number, so they have no range.
    let own_numbers = ["game.rs", "game/w3c_c.rs"];
    let mut found: Vec<(u32, String)> = Vec::new();
    for f in &files {
        let at = f
            .strip_prefix(&src)
            .expect("below src")
            .to_string_lossy()
            .replace('\\', "/");
        let text = std::fs::read_to_string(f).expect("source");
        let mut has_one = false;
        for (i, line) in text.lines().enumerate() {
            let Some((name, value)) = declares(line) else {
                continue;
            };
            let place = format!("{name} in {at}:{}", i + 1);
            let n = shift(value).unwrap_or_else(|| panic!("{place}: write it as `1 << n`, not `{value}`"));
            assert!(
                (24..=31).contains(&n),
                "{place}: 1 << {n}, but n must be 24 to 31"
            );
            found.push((n, place));
            has_one = true;
        }
        let keeps = text.contains("trigger_snapshots.push(") || text.contains("trigger_snapshots.extend(");
        assert!(
            has_one || !keeps || own_numbers.contains(&at.as_str()),
            "{at} pushes to trigger_snapshots without declaring OWN_TRIGGERS or KEPT_TRIGGERS"
        );
    }
    found.sort();
    for pair in found.windows(2) {
        assert!(
            pair[0].0 != pair[1].0,
            "the same trigger numbers (1 << {}): {} and {}",
            pair[0].0,
            pair[0].1,
            pair[1].1
        );
    }
    // The test would pass on nothing at all if it stopped finding them.
    for file in ["game/lp_p.rs", "game/w3c_f.rs", "game/w4c_p1.rs"] {
        assert!(
            found.iter().any(|f| f.1.contains(file)),
            "{file}'s wasn't found: {found:?}"
        );
    }
}

#[test]
fn trigger_number_constants_are_recognised() {
    assert_eq!(
        declares("const OWN_TRIGGERS: usize = 1 << 24;"),
        Some(("OWN_TRIGGERS", "1 << 24"))
    );
    let restricted = "pub(super) const KEPT_TRIGGERS: usize = 1 << 26; // mine";
    assert_eq!(declares(restricted), Some(("KEPT_TRIGGERS", "1 << 26")));
    assert_eq!(
        declares("const MY_NUMBERS: usize = 1 << 25;"),
        Some(("MY_NUMBERS", "1 << 25"))
    );
    assert_eq!(
        declares("const NEW_TRIGGERS: usize = 40_000_000;"),
        Some(("NEW_TRIGGERS", "40_000_000"))
    );
    assert_eq!(declares("/// const OWN_TRIGGERS: usize = 1 << 24;"), None);
    assert_eq!(declares("pub const MAX_OBJECTS: usize = 10_000;"), None);
    assert_eq!(declares("const SEEN: u32 = 1 << 25;"), None);
}
