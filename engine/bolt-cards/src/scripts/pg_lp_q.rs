//! Playgroup decks, Mac lane Q: Counter Proliferation (Atraxa, Praetors' Voice, NL 102).
//! Conventions: docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests: tests/pg_lp_q.rs.
//! Engine pieces: bolt-core/src/game/lp_q.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpQEffect, S13Effect};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Ajani Goldmane" => s(
            &[
                "+1: You gain 2 life.",
                "\u{2212}1: Put a +1/+1 counter on each creature you control. Those creatures gain vigilance until end of turn.",
                "\u{2212}6: Create a white Avatar creature token. It has \"This token's power and toughness are each equal to your life total.\"",
            ],
            |d, t| {
                loyalty(d, 1, Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]));
                let counters = Effect::CountersAll { who: Who::You, n: 1 };
                let vigilance = Effect::GrantAll { who: Who::You, keywords: Keywords::VIGILANCE };
                loyalty(d, -1, Ability::new(vec![], vec![counters, vigilance]));
                let avatar = Effect::CreateToken { who: Who::You, def: t.avatar_life, n: 1 };
                loyalty(d, -6, Ability::new(vec![], vec![avatar]));
            },
        ),
        "Ajani, the Greathearted" => s(
            &[
                "Creatures you control have vigilance.",
                "+1: You gain 3 life.",
                "\u{2212}2: Put a +1/+1 counter on each creature you control and a loyalty counter on each other planeswalker you control.",
            ],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::VIGILANCE);
                loyalty(d, 1, Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]));
                let counters = Effect::CountersAll { who: Who::You, n: 1 };
                let loyalty_each = Effect::LaneLpQ(LpQEffect::LoyaltyEachOtherPlaneswalker);
                loyalty(d, -2, Ability::new(vec![], vec![counters, loyalty_each]));
            },
        ),
        "Bred for the Hunt" => s(
            &["Whenever a creature you control with a +1/+1 counter on it deals combat damage to a player, you may draw a card."],
            |d, _| may(d, When::LpQYourCreatureWithPlusCounterDealsCombatDamageToPlayer, vec![], vec![draw(1)]),
        ),
        "Coalition Relic" => s(
            &[
                "{T}: Add one mana of any color.",
                "{T}: Put a charge counter on this artifact.",
                "At the beginning of your first main phase, remove all charge counters from this artifact. Add one mana of any color for each charge counter removed this way.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                activated(d, "", true, vec![], vec![Effect::KindCounterSelf(1)]);
                let mana = Effect::LaneLpQ(LpQEffect::RemoveKindCountersAddAnyColor);
                on(d, When::FirstMainPhaseYourTurn, vec![], vec![mana]);
            },
        ),
        "Corpsejack Menace" => s(
            &["If one or more +1/+1 counters would be put on a creature you control, twice that many +1/+1 counters are put on it instead."],
            |d, _| d.doubles_plus_counters_on_your_creatures = true, // as The Earth Crystal
        ),
        "Corrupted Conscience" => s(
            &["Enchant creature", "You control enchanted creature.", "Enchanted creature has infect."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.controls_enchanted = true; // as Treachery
                d.lp_q.enchanted_has_infect = true;
            },
        ),
        "Custodi Soulbinders" => s(
            &[
                "This creature enters with X +1/+1 counters on it, where X is the number of other creatures on the battlefield.",
                "{2}{W}, Remove a +1/+1 counter from this creature: Create a 1/1 white Spirit creature token with flying.",
            ],
            |d, t| {
                d.lp_q.enters_with_other_creatures_counters = true;
                let spirit = Effect::CreateToken { who: Who::You, def: t.spirit, n: 1 };
                let n = activated(d, "{2}{W}", false, vec![], vec![spirit]);
                d.activated[n].remove_plus_counters = 1;
            },
        ),
        "Darksteel Reactor" => s(
            &[
                "At the beginning of your upkeep, you may put a charge counter on this artifact.",
                "When this artifact has twenty or more charge counters on it, you win the game.",
            ],
            |d, _| {
                may(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::KindCounterSelf(1)]);
                d.lp_q.state_trigger_kind_counters = 20;
                on(d, When::LpQKindCountersAtLeast, vec![], vec![Effect::WinTheGame]);
            },
        ),
        "Fathom Mage" => s(
            &["Evolve", "Whenever a +1/+1 counter is put on this creature, you may draw a card."],
            |d, _| {
                let that = Filter { triggering: true, ..CREATURE };
                on(d, When::AnotherCreatureYouControlEnters, vec![that], vec![Effect::Evolve(0)]); // as Gyre Sage
                may(d, When::LpQEachPlusCounterPutOnThis, vec![], vec![draw(1)]);
            },
        ),
        "Ghave, Guru of Spores" => s(
            &[
                "Ghave enters with five +1/+1 counters on it.",
                "{1}, Remove a +1/+1 counter from a creature you control: Create a 1/1 green Saproling creature token.",
                "{1}, Sacrifice a creature: Put a +1/+1 counter on target creature.",
            ],
            |d, t| {
                d.enters_counters = Some((5, Condition::Always));
                let saproling = Effect::CreateToken { who: Who::You, def: t.saproling, n: 1 };
                let n = activated(d, "{1}", false, vec![], vec![saproling]);
                d.activated[n].lpq_remove_plus_counter_from_yours = true;
                let n = activated(d, "{1}", false, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                d.activated[n].sacrifice_creature = true;
            },
        ),
        "Master Biomancer" => s(
            &["Each other creature you control enters with a number of additional +1/+1 counters on it equal to this creature's power and as a Mutant in addition to its other types."],
            |d, _| d.lp_q.others_enter_with_power_counters_as_mutant = true,
        ),
        "Nykthos Paragon" => s(
            &["Whenever you gain life, you may put that many +1/+1 counters on each creature you control. Do this only once each turn."],
            |d, _| {
                let counters = Effect::LaneLpQ(LpQEffect::CountersAmountEachYoursOnceEachTurn);
                may(d, When::YouGainLife, vec![], vec![counters]);
            },
        ),
        "Phyrexian Hydra" => s(
            &[
                "Infect",
                "If damage would be dealt to this creature, prevent that damage. Put a -1/-1 counter on this creature for each 1 damage prevented this way.",
            ],
            |d, _| {
                d.infect = true;
                d.lp_q.damage_becomes_minus_counters = true;
            },
        ),
        "Plaxcaster Frogling" => s(
            &["Graft 3", "{2}: Target creature with a +1/+1 counter on it gains shroud until end of turn."],
            |d, _| {
                // Graft 3 (CR 702.58a), as Vigean Graftmage's Graft 2.
                d.enters_counters = Some((3, Condition::Always));
                let it = Filter { triggering: true, ..CREATURE };
                for when in [When::AnotherCreatureYouControlEnters, When::CreatureOpponentControlsEnters] {
                    let mut a = Ability::new(vec![it], vec![Effect::LaneS13(S13Effect::MoveOnePlusCounterFromSourceTo(0))]).optional();
                    a.condition = Some(Condition::SourceHasCounters);
                    d.triggers.push(Trigger { when, ability: a });
                }
                let with_counter = Filter { plus_counter: true, ..CREATURE };
                activated(d, "{2}", false, vec![with_counter], vec![Effect::Grant { slot: 0, keywords: Keywords::SHROUD }]);
            },
        ),
        "Predator Ooze" => s(
            &[
                "Whenever this creature attacks, put a +1/+1 counter on it.",
                "Whenever a creature dealt damage by this creature this turn dies, put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                on(d, When::Attacks, vec![], vec![Effect::CountersSelf { n: 1 }]);
                d.lp_q.tracks_creatures_damaged = true;
                on(d, When::LpQCreatureDealtDamageByThisDies, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Primal Vigor" => s(
            &[
                "If one or more tokens would be created, twice that many of those tokens are created instead.",
                "If one or more +1/+1 counters would be put on a creature, twice that many +1/+1 counters are put on that creature instead.",
            ],
            |d, _| d.lp_q.doubles_all_tokens_and_creature_counters = true,
        ),
        "Reyhan, Last of the Abzan" => s(
            &[
                "Reyhan enters with three +1/+1 counters on it.",
                "Whenever a creature you control dies or is put into the command zone, if it had one or more +1/+1 counters on it, you may put that many +1/+1 counters on target creature.",
                "Partner",
            ],
            |d, _| {
                d.enters_counters = Some((3, Condition::Always));
                // "That many": the trigger's amount, the +1/+1 counters it had (game/lp_q.rs).
                may(d, When::LpQYourCreatureWithPlusCountersDiesOrCommand, vec![CREATURE], vec![Effect::CountersAmount(0)]);
                // "Partner" is deck building only (CR 702.124).
            },
        ),
        "Sekki, Seasons' Guide" => s(
            &[
                "Sekki enters with eight +1/+1 counters on it.",
                "If damage would be dealt to Sekki, prevent that damage, remove that many +1/+1 counters from Sekki, and create that many 1/1 colorless Spirit creature tokens.",
                "Sacrifice eight Spirits: Return this card from your graveyard to the battlefield.",
            ],
            |d, t| {
                d.enters_counters = Some((8, Condition::Always));
                d.lp_q.damage_removes_counters_makes_tokens = Some(t.spirit_colorless);
                let n = activated(d, "", false, vec![], vec![Effect::ReturnSelfFromGraveyard]);
                let a = &mut d.activated[n];
                a.from_graveyard = true;
                a.sacrifice_subtype = Some("Spirit");
                a.sacrifice_subtype_count = 8;
            },
        ),
        "Vorel of the Hull Clade" => s(
            &["{G}{U}, {T}: Double the number of each kind of counter on target artifact, creature, or land."],
            |d, _| {
                let f = Filter { players: false, planeswalkers: false, artifacts: true, lands: true, ..Filter::ANY };
                activated(d, "{G}{U}", true, vec![f], vec![Effect::DoubleEachCounter(0)]);
            },
        ),
        "Yisan, the Wanderer Bard" => s(
            &["{2}{G}, {T}, Put a verse counter on Yisan: Search your library for a creature card with mana value equal to the number of verse counters on Yisan, put it onto the battlefield, then shuffle."],
            |d, _| {
                let search = Effect::LaneLpQ(LpQEffect::SearchCreatureMvKindCounters);
                let n = activated(d, "{2}{G}", true, vec![], vec![search]);
                // "Put a verse counter on Yisan" in the cost: its kind counter, added as the cost is
                // paid (removing -1 of them; the check "has at least -1" always passes).
                d.activated[n].remove_kind_counters = -1;
            },
        ),
        _ => None,
    }
}

pub const PG_LP_Q_SCRIPTED: &[&str] = &[
    "Ajani Goldmane",
    "Ajani, the Greathearted",
    "Bred for the Hunt",
    "Coalition Relic",
    "Corpsejack Menace",
    "Corrupted Conscience",
    "Custodi Soulbinders",
    "Darksteel Reactor",
    "Fathom Mage",
    "Ghave, Guru of Spores",
    "Master Biomancer",
    "Nykthos Paragon",
    "Phyrexian Hydra",
    "Plaxcaster Frogling",
    "Predator Ooze",
    "Primal Vigor",
    "Reyhan, Last of the Abzan",
    "Sekki, Seasons' Guide",
    "Vorel of the Hull Clade",
    "Yisan, the Wanderer Bard",
];
