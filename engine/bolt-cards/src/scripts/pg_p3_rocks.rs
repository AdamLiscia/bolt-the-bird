//! Part 3 (lane PD): Signets, Spheres, Lockets, Cluestones, Keyrunes and Monuments. Card text:
//! assets/CMD_oracle.json. Tests: tests/pg_p3_rocks.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPdEffect;

fn lane(e: LpPdEffect) -> Effect {
    Effect::LaneLpPd(e)
}

fn mana(d: &mut CardDef, colors: &[Color]) {
    d.mana = Some(ManaSource::of(colors));
}

/// "{cost}, {T}, Sacrifice this artifact: Draw N cards." (Lockets: two, Cluestones: one)
fn sac_draw(d: &mut CardDef, cost: &str, n: u8) {
    let i = activated(d, cost, true, vec![], vec![draw(n)]);
    d.activated[i].sacrifice_self = true;
}

/// A Keyrune's "{cost}: This artifact becomes a P/T [colors] [type] artifact creature [with
/// keywords] until end of turn."
fn keyrune(
    d: &mut CardDef,
    cost: &str,
    pt: (i32, i32),
    colors: [bool; 5],
    subtypes: &'static [&'static str],
    keywords: Keywords,
) {
    let animate = Effect::BecomeCreatureUntilEotWith {
        power: pt.0,
        toughness: pt.1,
        subtypes,
        keywords,
        colors: Some(colors),
        artifact: true,
        all_creature_types: false,
    };
    activated(d, cost, false, vec![], vec![animate]);
}

const WU: [bool; 5] = [true, true, false, false, false];
const UB: [bool; 5] = [false, true, true, false, false];
const BR: [bool; 5] = [false, false, true, true, false];
const RW: [bool; 5] = [true, false, false, true, false];
const GU: [bool; 5] = [false, true, false, false, true];
const RG: [bool; 5] = [false, false, false, true, true];

pub fn script(name: &str) -> Option<Script> {
    use Color::{Black as B, Blue as U, Green as G, Red as R, White as W};
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Lockets ----
        "Izzet Locket" => s(&[
                "{T}: Add {U} or {R}.",
                "{U/R}{U/R}{U/R}{U/R}, {T}, Sacrifice this artifact: Draw two cards.",
            ], |d, _| {
            mana(d, &[U, R]);
            sac_draw(d, "{U/R}{U/R}{U/R}{U/R}", 2);
        }),
        "Azorius Locket" => s(&[
                "{T}: Add {W} or {U}.",
                "{W/U}{W/U}{W/U}{W/U}, {T}, Sacrifice this artifact: Draw two cards.",
            ], |d, _| {
            mana(d, &[W, U]);
            sac_draw(d, "{W/U}{W/U}{W/U}{W/U}", 2);
        }),
        "Simic Locket" => s(&[
                "{T}: Add {G} or {U}.",
                "{G/U}{G/U}{G/U}{G/U}, {T}, Sacrifice this artifact: Draw two cards.",
            ], |d, _| {
            mana(d, &[G, U]);
            sac_draw(d, "{G/U}{G/U}{G/U}{G/U}", 2);
        }),
        "Rakdos Locket" => s(&[
                "{T}: Add {B} or {R}.",
                "{B/R}{B/R}{B/R}{B/R}, {T}, Sacrifice this artifact: Draw two cards.",
            ], |d, _| {
            mana(d, &[B, R]);
            sac_draw(d, "{B/R}{B/R}{B/R}{B/R}", 2);
        }),
        "Orzhov Locket" => s(&[
                "{T}: Add {W} or {B}.",
                "{W/B}{W/B}{W/B}{W/B}, {T}, Sacrifice this artifact: Draw two cards.",
            ], |d, _| {
            mana(d, &[W, B]);
            sac_draw(d, "{W/B}{W/B}{W/B}{W/B}", 2);
        }),
        "Dimir Locket" => s(&[
                "{T}: Add {U} or {B}.",
                "{U/B}{U/B}{U/B}{U/B}, {T}, Sacrifice this artifact: Draw two cards.",
            ], |d, _| {
            mana(d, &[U, B]);
            sac_draw(d, "{U/B}{U/B}{U/B}{U/B}", 2);
        }),
        "Boros Locket" => s(&[
                "{T}: Add {R} or {W}.",
                "{R/W}{R/W}{R/W}{R/W}, {T}, Sacrifice this artifact: Draw two cards.",
            ], |d, _| {
            mana(d, &[R, W]);
            sac_draw(d, "{R/W}{R/W}{R/W}{R/W}", 2);
        }),
        // ---- Cluestones ----
        "Boros Cluestone" => s(&[
                "{T}: Add {R} or {W}.",
                "{R}{W}, {T}, Sacrifice this artifact: Draw a card.",
            ], |d, _| {
            mana(d, &[R, W]);
            sac_draw(d, "{R}{W}", 1);
        }),
        "Rakdos Cluestone" => s(&[
                "{T}: Add {B} or {R}.",
                "{B}{R}, {T}, Sacrifice this artifact: Draw a card.",
            ], |d, _| {
            mana(d, &[B, R]);
            sac_draw(d, "{B}{R}", 1);
        }),
        "Orzhov Cluestone" => s(&[
                "{T}: Add {W} or {B}.",
                "{W}{B}, {T}, Sacrifice this artifact: Draw a card.",
            ], |d, _| {
            mana(d, &[W, B]);
            sac_draw(d, "{W}{B}", 1);
        }),
        // ---- Keyrunes ----
        "Dimir Keyrune" => s(&[
                "{T}: Add {U} or {B}.",
                "{U}{B}: This artifact becomes a 2/2 blue and black Horror artifact creature until end of turn and can't be blocked this turn.",
            ], |d, _| {
            mana(d, &[U, B]);
            keyrune(d, "{U}{B}", (2, 2), UB, &["Horror"], Keywords::UNBLOCKABLE);
        }),
        "Boros Keyrune" => s(&[
                "{T}: Add {R} or {W}.",
                "{R}{W}: This artifact becomes a 1/1 red and white Soldier artifact creature with double strike until end of turn.",
            ], |d, _| {
            mana(d, &[R, W]);
            keyrune(d, "{R}{W}", (1, 1), RW, &["Soldier"], Keywords::DOUBLE_STRIKE);
        }),
        "Azorius Keyrune" => s(&[
                "{T}: Add {W} or {U}.",
                "{W}{U}: This artifact becomes a 2/2 white and blue Bird artifact creature with flying until end of turn.",
            ], |d, _| {
            mana(d, &[W, U]);
            keyrune(d, "{W}{U}", (2, 2), WU, &["Bird"], Keywords::FLYING);
        }),
        "Simic Keyrune" => s(&[
                "{T}: Add {G} or {U}.",
                "{G}{U}: This artifact becomes a 2/3 green and blue Crab artifact creature with hexproof until end of turn.",
            ], |d, _| {
            mana(d, &[G, U]);
            keyrune(d, "{G}{U}", (2, 3), GU, &["Crab"], Keywords::HEXPROOF);
        }),
        "Rakdos Keyrune" => s(&[
                "{T}: Add {B} or {R}.",
                "{B}{R}: This artifact becomes a 3/1 black and red Devil artifact creature with first strike until end of turn.",
            ], |d, _| {
            mana(d, &[B, R]);
            keyrune(d, "{B}{R}", (3, 1), BR, &["Devil"], Keywords::FIRST_STRIKE);
        }),
        "Atarka Monument" => s(&[
                "{T}: Add {R} or {G}.",
                "{4}{R}{G}: This artifact becomes a 4/4 red and green Dragon artifact creature with flying until end of turn.",
            ], |d, _| {
            mana(d, &[R, G]);
            keyrune(d, "{4}{R}{G}", (4, 4), RG, &["Dragon"], Keywords::FLYING);
        }),
        // ---- Monuments ----
        "Kefnet's Monument" => s(&[
                "Blue creature spells you cast cost {1} less to cast.",
                "Whenever you cast a creature spell, target creature an opponent controls doesn't untap during its controller's next untap step.",
            ], |d, _| {
            d.lp_pd.creature_spell_discount_color = Some(1);
            on(d, When::YouCastCreature, vec![OPP_CREATURE], vec![lane(LpPdEffect::SkipNextUntap(0))]);
        }),
        "Hazoret's Monument" => s(&[
                "Red creature spells you cast cost {1} less to cast.",
                "Whenever you cast a creature spell, you may discard a card. If you do, draw a card.",
            ], |d, _| {
            d.lp_pd.creature_spell_discount_color = Some(3);
            on(d, When::YouCastCreature, vec![], vec![Effect::MayDiscardToDraw]);
        }),
        "Rhonas's Monument" => s(&[
                "Green creature spells you cast cost {1} less to cast.",
                "Whenever you cast a creature spell, target creature you control gets +2/+2 and gains trample until end of turn.",
            ], |d, _| {
            d.lp_pd.creature_spell_discount_color = Some(4);
            let pump = Effect::Pump { slot: 0, power: 2, toughness: 2 };
            let trample = Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE };
            on(d, When::YouCastCreature, vec![YOUR_CREATURE], vec![pump, trample]);
        }),
        // ---- Spheres and the rest ----
        "Commander's Sphere" => s(&[
                "{T}: Add one mana of any color in your commander's color identity.",
                "Sacrifice this artifact: Draw a card.",
            ], |d, _| {
            d.mana_commander_identity = true;
            let n = activated(d, "", false, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Sapphire Medallion" => s(&[
                "Blue spells you cast cost {1} less to cast.",
            ], |d, _| {
            d.mana_ext.colored_spell_discount = Some(([false, true, false, false, false], 1));
        }),
        "Armillary Sphere" => s(&[
                "{2}, {T}, Sacrifice this artifact: Search your library for up to two basic land cards, reveal them, put them into your hand, then shuffle.",
            ], |d, _| {
            let two = Effect::Search { what: SearchFor::BasicLand, to: SearchTo::Hand, n: 2, kicked_n: None };
            let n = activated(d, "{2}", true, vec![], vec![two]);
            d.activated[n].sacrifice_self = true;
        }),
        "Mnemonic Sphere" => s(&[
                "{1}{U}, Sacrifice this artifact: Draw two cards.",
                "Channel — {U}, Discard this card: Draw a card.",
            ], |d, _| {
            let n = activated(d, "{1}{U}", false, vec![], vec![draw(2)]);
            d.activated[n].sacrifice_self = true;
            // Channel: "{U}, Discard this card: Draw a card." from your hand.
            let n = activated(d, "{U}", false, vec![], vec![draw(1)]);
            d.activated[n].from_hand_discard = true;
        }),
        "Keening Stone" => s(&[
                "{5}, {T}: Target player mills X cards, where X is the number of cards in that player's graveyard.",
            ], |d, _| {
            activated(d, "{5}", true, vec![Filter::PLAYER], vec![lane(LpPdEffect::MillPerGraveyard(0))]);
        }),
        "Borg Scout Sphere" => s(&[
                "When this Spacecraft enters, draw a card.",
                "Station",
                "6+ | Artifact creatures you control have flying.",
            ], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1)]);
            // Station: the player names the other creature to tap; its power in charge counters.
            let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
            d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
            d.activated[n].sorcery = true;
            d.activated[n].amount_from_victim_power = true;
            d.station_creature_at = 6;
            d.statics.push(Static {
                subtype: None,
                lose_abilities: false,
                base_pt: None,
                protection: [false; 5],
                scale: None,
                scope: Scope::YourArtifactCreatures,
                your_turn_only: false,
                condition: Some(StaticCondition::KindCountersAtLeast(6)),
                power: 0,
                toughness: 0,
                keywords: Keywords::FLYING,
                set_colors: None,
                becomes_land: false,
            });
        }),
        _ => None,
    }
}

/// Every card this module scripts (one lane per card: `scripts::tests`).
pub const PG_P3_ROCKS_SCRIPTED: &[&str] = &[
    "Izzet Locket",
    "Azorius Locket",
    "Simic Locket",
    "Rakdos Locket",
    "Orzhov Locket",
    "Dimir Locket",
    "Boros Locket",
    "Boros Cluestone",
    "Rakdos Cluestone",
    "Orzhov Cluestone",
    "Dimir Keyrune",
    "Boros Keyrune",
    "Azorius Keyrune",
    "Simic Keyrune",
    "Rakdos Keyrune",
    "Atarka Monument",
    "Kefnet's Monument",
    "Hazoret's Monument",
    "Rhonas's Monument",
    "Commander's Sphere",
    "Sapphire Medallion",
    "Armillary Sphere",
    "Mnemonic Sphere",
    "Keening Stone",
    "Borg Scout Sphere",
];
