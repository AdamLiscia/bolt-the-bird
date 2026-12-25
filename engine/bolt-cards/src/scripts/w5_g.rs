//! Cards push 5, lane G: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_g.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBCond, W3cBEffect};
use bolt_core::effect::{W3cHaste, W3cObjs, W3cRider, W3cThen, W3cTokens, W3cWhen, W3cWhich};
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAStat, W3cAWho};
use bolt_core::game::w3c_g::{W3cGEffect, W3cGPlus};
use bolt_core::LpPdEffect;

const PLAYER_OR_PLANESWALKER: Filter = Filter {
    creatures: false,
    ..Filter::ANY
};

fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

/// "draw a card, then discard a card."
fn loot() -> Vec<Effect> {
    vec![draw(1), discard(1)]
}

fn fx(v: Vec<Effect>) -> &'static [Effect] {
    Box::leak(v.into_boxed_slice())
}

fn cond(c: W3cBCond) -> &'static W3cBCond {
    Box::leak(Box::new(c))
}

/// A roll table, as w3_c_g's.
fn table(sides: u32, plus: W3cGPlus, rows: Vec<(u32, Vec<Effect>)>) -> Effect {
    let rows: Vec<(u32, &'static [Effect])> = rows.into_iter().map(|(n, v)| (n, fx(v))).collect();
    Effect::LaneW3cG(W3cGEffect::RollTable {
        sides,
        plus,
        rows: Box::leak(rows.into_boxed_slice()),
    })
}

/// "has haste and 'At the beginning of the end step, sacrifice this permanent.'" (w3_c_c's).
fn haste_and_end_step_sacrifice(d: &mut CardDef) {
    d.keywords = d.keywords.with(Keywords::HASTE);
    on(
        d,
        When::EndStep {
            your_turn_only: false,
        },
        vec![],
        vec![Effect::SacrificeSource],
    );
}

const FOREST_CARD: SearchFor = SearchFor::LandTypes {
    types: [false, false, false, false, true],
    basic: false,
};

const YOUR_GRAVEYARD_LAND: Filter = Filter {
    land_cards: true,
    ..graveyard_cards(false, Controller::You)
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Palladium Myr.
        "Kozilek's Channeler" => s(&["{T}: Add {C}{C}."], |d, _| {
            colorless(d);
            d.mana_amount = 2;
        }),
        // As Sterling Grove's sacrifice, with Ureni's Rebuff's bounce.
        "Seal of Removal" => s(&["Sacrifice this enchantment: Return target creature to its owner's hand."], |d, _| {
            let n = activated(d, "", false, vec![CREATURE], vec![Effect::Bounce(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        // As Arbiter of Woe's additional cost, with Murder's spell.
        "Bone Splinters" => s(
            &["As an additional cost to cast this spell, sacrifice a creature.", "Destroy target creature."],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeCreature);
                spell(d, vec![CREATURE], vec![Effect::Destroy(0)]);
            },
        ),
        "Tomebound Lich" => s(
            &["Whenever this creature enters or deals combat damage to a player, draw a card, then discard a card."],
            |d, _| {
                on(d, When::Enters, vec![], loot());
                on(d, When::DealsCombatDamageToPlayer, vec![], loot());
            },
        ),
        // As Mischievous Mystic, two tokens.
        "Data, Professor of Humanities" => s(
            &["Seek out — Whenever you draw your second card each turn, create two 1/1 blue Faerie creature tokens with flying."],
            |d, t| on(d, When::YouDrawSecond, vec![], vec![Effect::CreateToken { who: Who::You, def: t.faerie, n: 2 }]),
        ),
        "Hop to It" => s(&["Create three 1/1 white Rabbit creature tokens."], |d, t| {
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.rabbit, n: 3 }]);
        }),
        // As Path of the Ghosthunter.
        "Goblin Offensive" => s(&["Create X 1/1 red Goblin creature tokens."], |d, t| {
            spell(d, vec![], vec![Effect::CreateTokensX { def: t.goblin }]);
        }),
        // As Abraded Bluffs, with Kyren Negotiations' player-or-planeswalker target.
        "Sunscorched Desert" => s(
            &["When this land enters, it deals 1 damage to target player or planeswalker.", "{T}: Add {C}."],
            |d, _| {
                on(d, When::Enters, vec![PLAYER_OR_PLANESWALKER], vec![damage(1, Recipient::Target(0))]);
                colorless(d);
            },
        ),
        // Protection from colors as Karmic Guide's static; infect as Plague Myr's.
        "Phyrexian Crusader" => s(&["First strike, protection from red and from white", "Infect"], |d, _| {
            d.keywords = d.keywords.with(Keywords::FIRST_STRIKE);
            static_on(d, Scope::This, false, Keywords::NONE);
            d.statics.last_mut().expect("just added").protection = [true, false, false, true, false];
            d.infect = true;
        }),
        // As the "{2}: Target creature gains flying" grant.
        "Dauthi Embrace" => s(&["{B}{B}: Target creature gains shadow until end of turn."], |d, _| {
            activated(d, "{B}{B}", false, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::SHADOW }]);
        }),
        // As Shambling Vent.
        "Hissing Quagmire" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {B} or {G}.",
                "{1}{B}{G}: Until end of turn, this land becomes a 2/2 black and green Elemental creature with deathtouch. It's still a land.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Black, Color::Green]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 2,
                    toughness: 2,
                    subtypes: &["Elemental"],
                    keywords: Keywords::DEATHTOUCH,
                    colors: Some([false, false, true, false, true]),
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{1}{B}{G}", false, vec![], vec![animate]);
            },
        ),
        // As Filigree Attendant.
        "Cephalopod Sentry" => s(&["Cephalopod Sentry's power is equal to the number of artifacts you control."], |d, _| {
            static_on(d, Scope::This, false, Keywords::NONE);
            let s = d.statics.last_mut().expect("just added");
            (s.power, s.scale) = (1, Some(Scale::PerArtifactYouControl));
        }),
        // As Yavimaya Elder's "up to" search, onto the battlefield tapped as Viridian Emissary's.
        "Seedguide Ash" => s(
            &["When this creature dies, you may search your library for up to three Forest cards, put them onto the battlefield tapped, then shuffle."],
            |d, _| {
                let three = Effect::Search { what: FOREST_CARD, to: SearchTo::Battlefield { tapped: true }, n: 3, kicked_n: None };
                may(d, When::Dies, vec![], vec![three]);
            },
        ),
        "Circle of the Land Druid" => s(
            &[
                "When this creature enters, you may mill four cards.",
                "Natural Recovery — When this creature dies, return target land card from your graveyard to your hand.",
            ],
            |d, _| {
                may(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 4 }]);
                on(d, When::Dies, vec![YOUR_GRAVEYARD_LAND], vec![Effect::Bounce(0)]);
            },
        ),
        // As Sterling Grove's shroud, and the enchanted-creatures scope.
        "Greater Auramancy" => s(
            &["Other enchantments you control have shroud.", "Enchanted creatures you control have shroud."],
            |d, _| {
                static_on(d, Scope::OtherYourEnchantments, false, Keywords::SHROUD);
                static_on(d, Scope::YourEnchantedCreatures, false, Keywords::SHROUD);
            },
        ),
        // As Invisible Stalker; the discard is a W3cB branch on threshold.
        "Shoreline Looter" => s(
            &[
                "This creature can't be blocked.",
                "Threshold — Whenever this creature deals combat damage to a player, draw a card. Then discard a card unless there are seven or more cards in your graveyard.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
                let rest = Effect::LaneW3cB(W3cBEffect::If {
                    cond: cond(W3cBCond::Not(cond(W3cBCond::Holds(Condition::Threshold)))),
                    then: fx(vec![discard(1)]),
                    otherwise: fx(vec![]),
                });
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1), rest]);
            },
        ),
        // Traxos's untap restriction; Yawgmoth's sacrifice cost; The Wasp's defending-player target.
        "Grimgrin, Corpse-Born // Grimgrin, Corpse-Born" => s(
            &[
                "Grimgrin enters tapped and doesn't untap during your untap step.",
                "Sacrifice another creature: Untap Grimgrin and put a +1/+1 counter on it.",
                "Whenever Grimgrin attacks, destroy target creature defending player controls, then put a +1/+1 counter on Grimgrin.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.doesnt_untap = true;
                let n = activated(d, "", false, vec![], vec![Effect::UntapSelf, Effect::CountersSelf { n: 1 }]);
                d.activated[n].sacrifice_other_creature = true;
                let theirs = Filter { mp_that_player: true, ..OPP_CREATURE };
                on(d, When::Attacks, vec![theirs], vec![Effect::Destroy(0), Effect::CountersSelf { n: 1 }]);
            },
        ),
        // Voyaging Satyr's untap, with the land-return cost of pg_d1's Illusion maker.
        "Oboro Breezecaller" => s(&["{2}, Return a land you control to its owner's hand: Untap target land."], |d, _| {
            let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
            let n = activated(d, "{2}", false, vec![land], vec![Effect::UntapTarget(0)]);
            d.activated[n].return_land = true;
        }),
        // Evoke as w3_l14's; the leaves trigger as Spitebellows'.
        "Vesperlark" => s(
            &[
                "When this creature leaves the battlefield, return target creature card with power 1 or less from your graveyard to the battlefield.",
                "Evoke {1}{W}",
            ],
            |d, _| {
                let card = Filter { creature_max_power: Some(1), ..graveyard_cards(true, Controller::You) };
                on(d, When::LeavesBattlefield, vec![card], vec![Effect::Reanimate(0)]);
                d.alt_cost = Some((ManaCost::parse("{1}{W}").expect("cost"), 0));
                d.mana_ext.evoke = true;
                on(d, When::Enters, vec![], vec![Effect::SacrificeIfEvoked]);
            },
        ),
        "Liliana Vess // Liliana Vess" => s(
            &[
                "+1: Target player discards a card.",
                "\u{2212}2: Search your library for a card, then shuffle and put that card on top.",
                "\u{2212}8: Put all creature cards from all graveyards onto the battlefield under your control.",
            ],
            |d, _| {
                loyalty(d, 1, Ability::new(vec![Filter::PLAYER], vec![Effect::Discard { who: Who::TargetPlayer(0), n: 1 }]));
                loyalty(d, -2, Ability::new(vec![], vec![search(SearchFor::Any, SearchTo::Top)]));
                let all = Effect::ReanimateAll { all_graveyards: true, max_mana_value: None };
                loyalty(d, -8, Ability::new(vec![], vec![all]));
            },
        ),
        // Invisible Stalker; Locke Cole's loot; the Adventure as Stormkeld Vanguard's, with The
        // Shire's paired exchange (pg_lp_pd) over nonland permanents.
        "Bilbo, Luckwearer // Burglar's Plot" => s(
            &[
                "Bilbo can't be blocked.",
                "Whenever Bilbo deals combat damage to a player, draw a card, then discard a card.",
                "Omen: Exchange control of two target nonland permanents that share a card type.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
                on(d, When::DealsCombatDamageToPlayer, vec![], loot());
                const NONLAND: Filter = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    nonland_permanents: true,
                    ..Filter::ANY
                };
                let first = Filter { lp_pd_pair: 0x11, ..NONLAND };
                let second = Filter { lp_pd_pair: 0x01, ..NONLAND };
                let swap = Effect::LaneLpPd(LpPdEffect::Exchange { a: 0, b: 1 });
                omen(d, Ability::new(vec![first, second], vec![swap]));
                d.adventure = true;
            },
        ),
        // Revivify's roll table, with no bonus.
        "Recruitment Drive" => s(
            &[
                "Roll a d20.",
                "1\u{2014}9 | Create two 1/1 white Soldier creature tokens.",
                "10\u{2014}19 | Create two 2/2 white Knight creature tokens.",
                "20 | Create three 2/2 white Knight creature tokens.",
            ],
            |d, t| {
                let knight = t.grown("knight_2_2_white");
                let make = |def, n| vec![Effect::CreateToken { who: Who::You, def, n }];
                let rows = vec![(1, make(t.soldier, 2)), (10, make(knight, 2)), (20, make(knight, 3))];
                spell(d, vec![], vec![table(20, W3cGPlus::Nothing, rows)]);
            },
        ),
        // Count the colors first (w3_c_a's Keep), then destroy, then gain that much.
        "Breathe Your Last" => s(
            &["Destroy target creature or planeswalker. You gain 1 life for each of its colors."],
            |d, _| {
                let keep = W3cAEffect::Keep(W3cACount::Slot(0, W3cAStat::Colors)).effect();
                let gain = W3cAEffect::Run(W3cACount::Kept, W3cADo::GainLife(W3cAWho::You)).effect();
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![keep, Effect::Destroy(0), gain]);
            },
        ),
        // As Dominion Infiltration's copy, the rider adding the artifact type.
        "Saheeli, the Sun's Brilliance" => s(
            &["{U}{R}, {T}: Create a token that's a copy of another target creature or artifact you control, except it's an artifact in addition to its other types. It gains haste. Sacrifice it at the beginning of the next end step."],
            |d, _| {
                let yours = Filter {
                    players: false,
                    planeswalkers: false,
                    artifacts: true,
                    other: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                let copy = W3cTokens {
                    rider: Some(W3cRider(|c| c.types.artifact = true)),
                    haste: W3cHaste::Gains,
                    then: W3cThen::SacrificeAtEnd,
                    ..W3cTokens::of(W3cObjs::Slot(0))
                };
                activated(d, "{U}{R}", true, vec![yours], vec![copy.effect()]);
            },
        ),
        // As Mirrorworks, for nontoken creatures; the rider is w3_c_c's granted haste and end-step
        // sacrifice, part of the copy.
        "Minion Reflector" => s(
            &["Whenever a nontoken creature you control enters, you may pay {2}. If you do, create a token that's a copy of that creature, except it has haste and \"At the beginning of the end step, sacrifice this permanent.\""],
            |d, _| {
                let which = W3cWhich { other: false, ..W3cWhich::YOUR_OTHER_NONTOKEN_CREATURE };
                let copy = W3cTokens { rider: Some(W3cRider(haste_and_end_step_sacrifice)), ..W3cTokens::of(W3cObjs::Extra) };
                let pay = Effect::MayPay(ManaCost::parse("{2}").expect("cost"));
                on(d, When::W3cC(W3cWhen::Enters(which)), vec![], vec![pay, copy.effect()]);
            },
        ),
        _ => None,
    }
}

pub const W5_G_SCRIPTED: &[&str] = &[
    "Kozilek's Channeler",
    "Seal of Removal",
    "Bone Splinters",
    "Tomebound Lich",
    "Data, Professor of Humanities",
    "Hop to It",
    "Goblin Offensive",
    "Sunscorched Desert",
    "Phyrexian Crusader",
    "Dauthi Embrace",
    "Hissing Quagmire",
    "Cephalopod Sentry",
    "Seedguide Ash",
    "Circle of the Land Druid",
    "Greater Auramancy",
    "Shoreline Looter",
    "Grimgrin, Corpse-Born // Grimgrin, Corpse-Born",
    "Oboro Breezecaller",
    "Vesperlark",
    "Liliana Vess // Liliana Vess",
    "Bilbo, Luckwearer // Burglar's Plot",
    "Recruitment Drive",
    "Breathe Your Last",
    "Saheeli, the Sun's Brilliance",
    "Minion Reflector",
];
