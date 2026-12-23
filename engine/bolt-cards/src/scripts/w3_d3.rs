//! Cards push 3, desktop lane D3: NL precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_d3.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpGuEffect, LpPaEffect};

/// "Foretell {cost}" (CR 702.143), as pg_d1's.
fn foretell(d: &mut CardDef, cost: &str) {
    d.mana_ext.foretell = ManaCost::parse(cost);
    let n = activated(d, "{2}", false, vec![], vec![]);
    d.activated[n].foretell = true;
    d.activated[n].your_turn_only = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Inquisitor Greyfax" => s(
            &[
                "Unquestionable Wisdom — Other creatures you control get +1/+0 and have vigilance.",
                "Hunt for Heresy — {1}, {T}: Tap target creature an opponent controls. Investigate.",
            ],
            |d, t| {
                static_on(d, Scope::OtherYourCreatures, false, Keywords::VIGILANCE);
                d.statics.last_mut().expect("the anthem").power = 1;
                activated(d, "{1}", true, vec![OPP_CREATURE], vec![Effect::Tap(0), Effect::Investigate { def: t.clue, n: 1 }]);
            },
        ),
        "Whitewater Naiads" => s(
            &[
                "Constellation — Whenever this creature or another enchantment you control enters, target creature can't be blocked this turn.",
            ],
            |d, _| {
                on(d, When::EnchantmentYouControlEnters, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
            },
        ),
        // The upkeep trigger as Portal to Phyrexia's; the adventure as Curry Favor's (w2_l8).
        "Virtue of Persistence // Locthwain Scorn" => s(
            &[
                "At the beginning of your upkeep, put target creature card from a graveyard onto the battlefield under your control.",
                "Omen: Target creature gets -3/-3 until end of turn. You gain 2 life.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![graveyard_cards(true, Controller::Any)], vec![Effect::Reanimate(0)]);
                let shrink = Effect::Pump { slot: 0, power: -3, toughness: -3 };
                omen(d, Ability::new(vec![CREATURE], vec![shrink, Effect::GainLife { who: Who::You, n: 2 }]));
                d.adventure = true;
            },
        ),
        // As Dwarven Mine.
        "Gingerbread Cabin" => s(
            &[
                "This land enters tapped unless you control three or more other Forests.",
                "When this land enters untapped, create a Food token.",
            ],
            |d, t| {
                d.mana = Some(ManaSource::of(&[Color::Green]));
                d.mana_ext.enters_tapped_unless_other_subtype = Some(("Forest", 3));
                on(d, When::EntersUntapped, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
            },
        ),
        // "Target opponent or planeswalker" as two modes, so any planeswalker can be the target (the
        // one-filter recipe leaves out your own).
        "Scuttling Doom Engine" => s(
            &[
                "This creature can't be blocked by creatures with power 2 or less.",
                "When this creature dies, it deals 6 damage to target opponent or planeswalker.",
            ],
            |d, _| {
                d.not_blocked_by_power_at_most = Some(2);
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let walker = Filter { players: false, creatures: false, ..Filter::ANY };
                let six = |f| Ability::new(vec![f], vec![damage(6, Recipient::Target(0))]);
                on_modal(d, When::Dies, None, vec![six(opponent), six(walker)]);
            },
        ),
        "Ur-Golem's Eye" => s(
            &["{T}: Add {C}{C}."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.mana_amount = 2;
            },
        ),
        // The distribution as Revival of the Ancestors', any creatures; then each target's counters doubled.
        "Biogenic Upgrade" => s(
            &[
                "Distribute three +1/+1 counters among one, two, or three target creatures, then double the number of +1/+1 counters on each of those creatures.",
            ],
            |d, _| {
                let mut a = Ability::new(
                    vec![CREATURE; 3],
                    vec![Effect::DividedCounters, Effect::DoubleCounters(0), Effect::DoubleCounters(1), Effect::DoubleCounters(2)],
                );
                a.min_targets = Some(1);
                a.divide = 3;
                d.spell = Some(a);
            },
        ),
        // As Stonybrook Banneret.
        "Frogtosser Banneret" => s(
            &["Goblin spells and Rogue spells you cast cost {1} less to cast."],
            |d, _| {
                d.lp_f.spell_discount_subtypes = &["Goblin", "Rogue"];
            },
        ),
        "Glacial Floodplain" => s(
            &["This land enters tapped."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White, Color::Blue]));
            },
        ),
        // Check Map's two lands as Krosan Restorer's.
        "Pip-Boy 3000" => s(
            &[
                "Whenever equipped creature attacks, choose one —",
                "• Sort Inventory — Draw a card, then discard a card.",
                "• Pick a Perk — Put a +1/+1 counter on that creature.",
                "• Check Map — Untap up to two target lands.",
                "Equip {2}",
            ],
            |d, _| {
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                on_modal(
                    d,
                    When::EquippedAttacks,
                    None,
                    vec![
                        Ability::new(vec![], vec![draw(1), discard(1)]),
                        Ability::new(vec![], vec![Effect::CountersOnAttached(1)]),
                        up_to(vec![land; 2], vec![Effect::UntapTarget(0), Effect::UntapTarget(1)]),
                    ],
                );
                equip(d, "{2}");
            },
        ),
        "Corsair Captain" => s(
            &["When this creature enters, create a Treasure token.", "Other Pirates you control get +1/+1."],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
                lord(d, "Pirate");
            },
        ),
        // Morph as Willbender's.
        "Icefeather Aven" => s(
            &[
                "Morph {1}{G}{U}",
                "When this creature is turned face up, you may return another target creature to its owner's hand.",
            ],
            |d, _| {
                d.morph = ManaCost::parse("{1}{G}{U}");
                may(d, When::TurnedFaceUp, vec![Filter { other: true, ..CREATURE }], vec![Effect::Bounce(0)]);
            },
        ),
        // Three slots with one filter are three different creatures (`Game::same_word_slots`).
        "Incremental Blight" => s(
            &[
                "Put a -1/-1 counter on target creature, two -1/-1 counters on another target creature, and three -1/-1 counters on a third target creature.",
            ],
            |d, _| {
                let minus = |slot, n| Effect::LaneLpPa(LpPaEffect::MinusCounters { slot, n });
                spell(d, vec![CREATURE; 3], vec![minus(0, 1), minus(1, 2), minus(2, 3)]);
            },
        ),
        "Smuggler's Copter" => s(
            &[
                "Whenever this Vehicle attacks or blocks, you may draw a card. If you do, discard a card.",
                "Crew 1",
            ],
            |d, _| {
                for when in [When::Attacks, When::Blocks] {
                    may(d, when, vec![], draw_then_discard(draw(1), 1));
                }
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 1;
            },
        ),
        // Once each turn as Ingenious Smith's (w2_l3): checked as it resolves.
        "Elvish Warmaster" => s(
            &[
                "Whenever one or more other Elves you control enter, create a 1/1 green Elf Warrior creature token. This ability triggers only once each turn.",
                "{5}{G}{G}: Elves you control get +2/+2 and gain deathtouch until end of turn.",
            ],
            |d, t| {
                let elf = Effect::CreateToken { who: Who::You, def: t.elf_warrior, n: 1 };
                on(d, When::AnotherYouControlEntersWithSubtype("Elf"), vec![], vec![Effect::OnlyOnceEachTurn, elf]);
                let pump = Effect::PumpYourSubtypeEot { sub: "Elf", power: 2, toughness: 2 };
                let deathtouch = Effect::GrantSubtypeYouControlEot { sub: "Elf", keywords: Keywords::DEATHTOUCH };
                activated(d, "{5}{G}{G}", false, vec![], vec![pump, deathtouch]);
            },
        ),
        "Momentary Blink" => s(
            &[
                "Exile target creature you control, then return it to the battlefield under its owner's control.",
                "Flashback {3}{U}",
            ],
            |d, _| {
                spell(d, vec![YOUR_CREATURE], vec![Effect::BlinkSlotToOwner(0)]);
                d.flashback = ManaCost::parse("{3}{U}");
            },
        ),
        // Every multiset of five modes is one mode (126), as Rootcast Apprenticeship's twenty; a mode
        // chosen again has its own "target" word, so neighbouring slots alternate `other` (a no-op here).
        "Unite the Coalition" => s(
            &[
                "Choose five. You may choose the same mode more than once.",
                "• Target permanent phases out.",
                "• Target player draws a card.",
                "• Exile target player's graveyard.",
                "• Unite the Coalition deals 2 damage to any target.",
                "• Destroy target artifact or enchantment.",
            ],
            |d, _| {
                let permanent = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, ..Filter::ANY };
                let part = |i: usize, slot: u8| -> (Filter, Effect) {
                    let (f, e) = match i {
                        0 => (permanent, Effect::PhaseOutSlot(slot)),
                        1 => (Filter::PLAYER, Effect::Draw { who: Who::TargetPlayer(slot), n: 1 }),
                        2 => (Filter::PLAYER, Effect::ExileGraveyard { who: Who::TargetPlayer(slot) }),
                        3 => (Filter::ANY, damage(2, Recipient::Target(slot))),
                        _ => (ARTIFACT_OR_ENCHANTMENT, Effect::Destroy(slot)),
                    };
                    (Filter { other: slot % 2 == 1, ..f }, e)
                };
                let mut sets = Vec::new();
                for a in 0..5 {
                    for b in a..5 {
                        for c in b..5 {
                            for e in c..5 {
                                for f in e..5 {
                                    let chosen = [a, b, c, e, f].into_iter().enumerate();
                                    let (targets, effects): (Vec<Filter>, Vec<Effect>) = chosen.map(|(k, i)| part(i, k as u8)).unzip();
                                    sets.push(Ability::new(targets, effects));
                                }
                            }
                        }
                    }
                }
                modes(d, sets);
            },
        ),
        "Gates of Istfell" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {W}.",
                "{2}{W}{U}{U}, {T}, Sacrifice this land: You gain 2 life and draw two cards.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White]));
                let n = activated(d, "{2}{W}{U}{U}", true, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }, draw(2)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Celestial Armor.
        "Silver Shroud Costume" => s(
            &[
                "When this Equipment enters, attach it to target creature you control. That creature gains shroud until end of turn.",
                "Equipped creature can't be blocked.",
                "Equip {3}",
            ],
            |d, _| {
                let shroud = Effect::Grant { slot: 0, keywords: Keywords::SHROUD };
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }, shroud]);
                attached(d, false, 0, 0, Keywords::UNBLOCKABLE);
                equip(d, "{3}");
            },
        ),
        "Phyrexian Scriptures" => s(
            &[
                "I — Put a +1/+1 counter on up to one target creature. That creature becomes an artifact in addition to its other types.",
                "II — Destroy all nonartifact creatures.",
                "III — Exile all opponents' graveyards.",
            ],
            |d, _| {
                let artifact = Effect::LaneLpGu(LpGuEffect::SlotBecomesArtifact(0)); // as Memnarch's: it stays one
                chapter(d, 1, up_to(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, artifact]));
                chapter(d, 2, Ability::new(vec![], vec![Effect::DestroyAllNonartifactCreatures]));
                chapter(d, 3, Ability::new(vec![], vec![Effect::ExileGraveyard { who: Who::EachOpponent }]));
            },
        ),
        "Warhorn Blast" => s(
            &["Creatures you control get +2/+1 until end of turn.", "Foretell {2}{W}"],
            |d, _| {
                spell(d, vec![], vec![Effect::PumpAll { who: Who::You, power: 2, toughness: 1 }]);
                foretell(d, "{2}{W}");
            },
        ),
        "Obelisk of Grixis" => s(
            &["{T}: Add {U}, {B}, or {R}."],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Blue, Color::Black, Color::Red]));
            },
        ),
        "Gonti's Aether Heart" => s(
            &[
                "Whenever Gonti's Aether Heart or another artifact you control enters, you get {E}{E} .",
                "Pay eight {E}, Exile Gonti's Aether Heart: Take an extra turn after this one.",
            ],
            |d, _| {
                on(d, When::ArtifactYouControlEnters, vec![], vec![Effect::Energy(2)]);
                let n = activated(d, "", false, vec![], vec![Effect::ExtraTurn]);
                d.activated[n].lppa_energy = 8;
                d.activated[n].exile_self = true;
            },
        ),
        // Casualty as Illicit Shipment's.
        "A Little Chat" => s(
            &[
                "Casualty 1",
                "Look at the top two cards of your library. Put one of them into your hand and the other on the bottom of your library.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::Casualty(1));
                on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpellIfCasualty]);
                let look = Effect::LookAtTop {
                    n: 2,
                    pick: Pick::Any,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomAnyOrderTakeOne,
                };
                spell(d, vec![], vec![look]);
            },
        ),
        // As Body Double, with the copy's exceptions as Activated Sleeper's.
        "Voq, Torchbearer" => s(
            &[
                "ChoH'a' — You may have Voq enter as a copy of a creature card in a graveyard, except he's a Klingon Spy in addition to his other types and has menace.",
            ],
            |d, _| {
                d.lp_p.enters_as_copy_of_graveyard_creature = true;
                d.zones.copy_adds_subtypes = &["Klingon", "Spy"];
                d.zones.copy_adds_keywords = Keywords::MENACE;
            },
        ),
        _ => None,
    }
}

pub const W3_D3_SCRIPTED: &[&str] = &[
    "Inquisitor Greyfax",
    "Whitewater Naiads",
    "Virtue of Persistence // Locthwain Scorn",
    "Gingerbread Cabin",
    "Scuttling Doom Engine",
    "Ur-Golem's Eye",
    "Biogenic Upgrade",
    "Frogtosser Banneret",
    "Glacial Floodplain",
    "Pip-Boy 3000",
    "Corsair Captain",
    "Icefeather Aven",
    "Incremental Blight",
    "Smuggler's Copter",
    "Elvish Warmaster",
    "Momentary Blink",
    "Unite the Coalition",
    "Gates of Istfell",
    "Silver Shroud Costume",
    "Phyrexian Scriptures",
    "Warhorn Blast",
    "Obelisk of Grixis",
    "Gonti's Aether Heart",
    "A Little Chat",
    "Voq, Torchbearer",
];
