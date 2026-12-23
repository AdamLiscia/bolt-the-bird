//! Cards push 3, lane L7: NL league-deck and precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_l7.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPEffect, LpPbEffect, LpPdEffect};

const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

/// A modal DFC's land back that enters tapped (as w2_l3's `mdfc_land`).
fn tapped_mdfc_land(d: &mut CardDef, colors: &[Color]) {
    d.modal_back = true;
    let b = d.back.as_mut().expect("the land face");
    b.enters_tapped = true;
    b.mana = Some(ManaSource::of(colors));
}

/// A static on `scope` (as pre_rc's `anthem`).
fn anthem(d: &mut CardDef, scope: Scope, power: i32, toughness: i32) {
    static_on(d, scope, false, Keywords::NONE);
    let st = d.statics.last_mut().expect("just added");
    st.power = power;
    st.toughness = toughness;
}

/// "Sliver creatures you control get +P/+T": printed a Sliver, it and the other Slivers (as
/// Undead Warchief's Zombies, pre_rc).
fn sliver_lord(d: &mut CardDef, power: i32, toughness: i32) {
    anthem(d, Scope::This, power, toughness);
    anthem(d, Scope::OtherYourSubtype("Sliver"), power, toughness);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Bulk Up's doubling and Sure Strike's grant; the land back as w2_l3's.
        "Legion Leadership // Legion Stronghold" => s(
            &[
                "Until end of turn, double target creature's power and it gains first strike.",
                "Back: This land enters tapped.",
                "Back: {T}: Add {R} or {W}.",
            ],
            |d, _| {
                spell(d, vec![CREATURE], vec![Effect::DoublePower(0), Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE }]);
                tapped_mdfc_land(d, &[Color::Red, Color::White]);
            },
        ),
        // The free cast as Baral's Expertise's (week_wa).
        "Sram's Expertise" => s(
            &[
                "Create three 1/1 colorless Servo artifact creature tokens.",
                "You may cast a spell with mana value 3 or less from your hand without paying its mana cost.",
            ],
            |d, t| {
                let servos = Effect::CreateToken { who: Who::You, def: t.servo, n: 3 };
                spell(d, vec![], vec![servos, Effect::MayCastFromHandFree { max_mv: 3 }]);
            },
        ),
        // Partner with on the SlotPlayerSearches recipe (Timin, w3_d1). The
        // "during your turn" as an intervening condition (the trigger and its resolution share the
        // turn).
        "Chakram Retriever" => s(
            &["Partner with Chakram Slinger", "Whenever you cast a spell during your turn, untap target creature."],
            |d, _| {
                on(d, When::Enters, vec![Filter::PLAYER], vec![Effect::SlotPlayerSearches { slot: 0, what: SearchFor::Named(&["Chakram Slinger"]), to: SearchTo::Hand }]);
                let mut untap = Ability::new(vec![CREATURE], vec![Effect::UntapTarget(0)]);
                untap.condition = Some(Condition::YourTurn);
                d.triggers.push(Trigger { when: When::YouCast, ability: untap });
            },
        ),
        // The free cast, exiled after, as Diluvian Primordial's (pg_lp_p).
        "Goblin Dark-Dwellers" => s(
            &["When this creature enters, you may cast target instant or sorcery card with mana value 3 or less from your graveyard without paying its mana cost. If that spell would be put into your graveyard, exile it instead."],
            |d, _| {
                let card = Filter { instant_or_sorcery: true, max_mana_value: Some(3), ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::LaneLpP(LpPEffect::MayCastSlotFreeExiledAfter(0))]);
            },
        ),
        // As Ronom Unicorn (pre_qb).
        "Kami of Ancient Law" => s(&["Sacrifice this creature: Destroy target enchantment."], |d, _| {
            let n = activated(d, "", false, vec![ENCHANTMENT], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Mask of Avacyn" => s(&["Equipped creature gets +1/+2 and has hexproof.", "Equip {3}"], |d, _| {
            attached(d, false, 1, 2, Keywords::HEXPROOF);
            equip(d, "{3}");
        }),
        // Convoke as Clever Concealment's (pg_c).
        "Ephemeral Shields" => s(&["Convoke", "Target creature gains indestructible until end of turn."], |d, _| {
            d.mana_ext.convoke = true;
            spell(d, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE }]);
        }),
        // Any land card with a basic land type, untapped.
        "Spoils of Victory" => s(
            &["Search your library for a Plains, Island, Swamp, Mountain, or Forest card and put that card onto the battlefield. Then shuffle."],
            |d, _| {
                let land = SearchFor::LandTypes { types: [true; 5], basic: false };
                spell(d, vec![], vec![search(land, SearchTo::Battlefield { tapped: false })]);
            },
        ),
        "Cleaving Sliver" => s(&["Sliver creatures you control get +2/+0."], |d, _| sliver_lord(d, 2, 0)),
        "Megantic Sliver" => s(&["Sliver creatures you control get +3/+3."], |d, _| sliver_lord(d, 3, 3)),
        // As Ajani Goldmane's −1 counters.
        "Celestial Ancient" => s(
            &["Whenever you cast an enchantment spell, put a +1/+1 counter on each creature you control."],
            |d, _| on(d, When::YouCastEnchantment, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]),
        ),
        // Morph as Grim Haruspex's; the life as Olivia's Attendants' amount trigger.
        "Exalted Angel" => s(
            &["Whenever this creature deals damage, you gain that much life.", "Morph {2}{W}{W}"],
            |d, _| {
                d.morph = ManaCost::parse("{2}{W}{W}");
                on(d, When::DealsDamageAmount, vec![], vec![Effect::GainLifeAmount]);
            },
        ),
        // "Doctor's companion" is a deck-building rule (as Nardole's, pg_p3_mana); a Commander game
        // has no planar deck, so the planeswalk replacement never applies.
        "Susan Foreman" => s(
            &[
                "If you would planeswalk, instead look at the top two cards of your planar deck, put one on the bottom of your planar deck and the other on top, then planeswalk.",
                "{T}: Add {G}.",
                "Doctor's companion",
            ],
            |d, _| d.mana = Some(ManaSource::of(&[Color::Green])),
        ),
        // As Eternal Witness's return, on Looter il-Kor's trigger.
        "Charnelhoard Wurm" => s(
            &["Whenever this creature deals damage to an opponent, you may return target card from your graveyard to your hand."],
            |d, _| may(d, When::DealsDamageToOpponent, vec![graveyard_cards(false, Controller::You)], vec![Effect::Bounce(0)]),
        ),
        // The P/T as Silverwing Squadron's (w2_l1); populate as pg_c's.
        "Wayfaring Temple" => s(
            &[
                "Wayfaring Temple's power and toughness are each equal to the number of creatures you control.",
                "Whenever this creature deals combat damage to a player, populate.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 1;
                st.toughness = 1;
                st.scale = Some(Scale::PerCreatureYouControl);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::Populate]);
            },
        ),
        // The return as Heroic Return's (pg_p4_inpool), a Hero's +1/+1 counter as it enters; the
        // mana value check as pg's source-power filter.
        "Winter Soldier, Reborn Avenger" => s(
            &["Whenever Winter Soldier attacks, return target creature card with mana value less than or equal to Winter Soldier's power from your graveyard to the battlefield. If a Hero enters this way, it enters with an additional +1/+1 counter on it."],
            |d, _| {
                let card = Filter { mana_value_at_most_source_power: true, ..graveyard_cards(true, Controller::You) };
                let back = Effect::LaneLpPd(LpPdEffect::ReanimateWithCounters { slot: 0, n: 1, only_subtype: Some("Hero") });
                on(d, When::Attacks, vec![card], vec![back]);
            },
        ),
        // Persist's return (pg_p3_reanimate) from any graveyard, under your control; one to three
        // slots of one target word (distinct, CR 115.3).
        "Aberrant Return" => s(
            &["Put one, two, or three target creature cards from graveyards onto the battlefield under your control. Each of them enters with an additional -1/-1 counter on it."],
            |d, _| {
                let card = graveyard_cards(true, Controller::Any);
                let back = |k| Effect::LaneLpPb(LpPbEffect::ReanimateWithMinusCounter(k));
                let mut a = up_to(vec![card; 3], vec![back(0), back(1), back(2)]);
                a.min_targets = Some(1);
                d.spell = Some(a);
            },
        ),
        _ => None,
    }
}

pub const W3_L7_SCRIPTED: &[&str] = &[
    "Legion Leadership // Legion Stronghold",
    "Sram's Expertise",
    "Chakram Retriever",
    "Goblin Dark-Dwellers",
    "Kami of Ancient Law",
    "Mask of Avacyn",
    "Ephemeral Shields",
    "Spoils of Victory",
    "Cleaving Sliver",
    "Megantic Sliver",
    "Celestial Ancient",
    "Exalted Angel",
    "Susan Foreman",
    "Charnelhoard Wurm",
    "Wayfaring Temple",
    "Winter Soldier, Reborn Avenger",
    "Aberrant Return",
];
