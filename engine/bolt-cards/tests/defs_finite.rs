//! Every card definition can be formatted and compared. A script whose effects refer to themselves
//! (Hoarder's Greed's "repeat this process", 12-23) made Debug and equality recurse forever, which
//! crashed the effect-tag build and pytest; a repeat must go through an opaque wrapper such as
//! lane G's `W3cGAgain`.

#[test]
fn every_card_definition_formats_and_compares_with_itself() {
    for code in ["FDN", "TDM", "BLC", "CMD"] {
        let cs = bolt_cards::set(code).unwrap();
        for d in cs.defs.iter() {
            assert!(!format!("{d:?}").is_empty(), "{code} {}", d.name);
            assert!(d.spell == d.spell, "{code} {}", d.name);
        }
    }
}

#[test]
fn hoarders_greed_repeats_through_the_opaque_wrapper() {
    let cs = bolt_cards::set("CMD").unwrap();
    let d = cs.defs.iter().find(|d| d.name == "Hoarder's Greed").unwrap();
    let s = format!("{d:?}");
    assert!(
        s.contains("ClashRepeat") && s.contains("W3cGAgain(3 effects)"),
        "{s}"
    );
}
