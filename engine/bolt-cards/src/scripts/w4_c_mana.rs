//! Cards push 4, core lane mana: mana that only pays for certain things, and extra mana from tapped lands. Engine piece:
//! bolt-core's game/w4c_mana.rs. Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_mana.rs.
//!
//! An ability making one restricted mana beside a plain one (Turtle Lair) is read by the automatic
//! payment, as Unclaimed Territory's is. Abilities that make several mana, cost something, or have a
//! rider are activated by the player (as Somberwald Sage's), one ability per color for "any one color".
#![allow(unused_imports)]

use super::*;
use bolt_core::{W4cManaCount, W4cManaEffect, W4cManaRider, W4cManaUse};

const C: ManaSource = ManaSource {
    colors: [false; 5],
    colorless: true,
};

const INSTANT_SORCERY: Option<W4cManaUse> = Some(W4cManaUse::InstantSorceryOrSubtypeSpells(&[]));

fn w4c(e: W4cManaEffect) -> Effect {
    Effect::LaneW4cMana(e)
}

/// "Add `n` [mana]. Spend this mana only to ..."
fn add(mana: ManaSource, n: W4cManaCount, use_: Option<W4cManaUse>, rider: Option<W4cManaRider>) -> Effect {
    w4c(W4cManaEffect::Add { mana, n, use_, rider })
}

fn one(c: Color) -> ManaSource {
    ManaSource::of(&[c])
}

/// "{T}: Add {C}." and "{T}: Add one mana of any color. Spend this mana only to ..."
fn colorless_or_any_for(d: &mut CardDef, use_: W4cManaUse) {
    d.mana = Some(C);
    d.mana_ext.w4c_mana.any_color_for = Some(use_);
}

/// "Enchant land" with "Whenever enchanted land is tapped for mana, its controller adds an
/// additional [n mana]."
fn land_mana_aura(d: &mut CardDef, mana: ManaSource, n: u8) {
    d.aura = true;
    let land = Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        lands: true,
        ..Filter::ANY
    };
    d.spell = Some(Ability::new(vec![land], vec![]));
    d.mana_ext.w4c_mana.land_aura = Some((mana, n));
}

#[rustfmt::skip]
pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Station as Hearthhull's.
        "Uthros, Titanic Godcore" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {U}.",
                "Station",
                "12+ | {U}, {T}: Add {U} for each artifact you control.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(one(Color::Blue));
                let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].sorcery = true;
                d.activated[n].amount_from_victim_power = true;
                let n = activated(d, "{U}", true, vec![], vec![add(one(Color::Blue), W4cManaCount::YourArtifacts, None, None)]);
                d.activated[n].min_kind_counters = 12;
            },
        ),
        "Woodland Weavemaster" => s(
            &[
                "Whenever another Elf you control enters, this creature gets +1/+1 until end of turn.",
                "{T}: Add X mana of any one color, where X is this creature's power. Spend this mana only to cast Elf spells and activate abilities of Elf sources.",
            ],
            |d, _| {
                on(d, When::AnotherYouControlEntersWithSubtype("Elf"), vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                for c in Color::ALL {
                    let elves = W4cManaUse::SubtypeSpellsOrAbilities(&["Elf"]);
                    activated(d, "", true, vec![], vec![add(one(c), W4cManaCount::SourcePower, Some(elves), None)]);
                }
            },
        ),
        // "Any combination": each mana's color is settled as it's spent, as the engine does it.
        "Great Hall of the Citadel" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}: Add two mana in any combination of colors. Spend this mana only to cast legendary spells.",
            ],
            |d, _| {
                d.mana = Some(C);
                let two = add(ManaSource::of(&Color::ALL), W4cManaCount::Fixed(2), Some(W4cManaUse::LegendarySpells), None);
                activated(d, "{1}", true, vec![], vec![two]);
            },
        ),
        "Mana Reflection" => s(
            &["If you tap a permanent for mana, it produces twice as much of that mana instead."],
            |d, _| d.mana_ext.w4c_mana.doubles_mana = true,
        ),
        "Turtle Lair" => s(
            &[
                "{T}: Add {C}.",
                "{T}: Add one mana of any color. Spend this mana only to cast a Ninja or Turtle spell.",
                "{3}, {T}: Target Ninja or Turtle can't be blocked this turn.",
            ],
            |d, _| {
                colorless_or_any_for(d, W4cManaUse::SubtypeSpells(&["Ninja", "Turtle"]));
                let either = Filter { subtypes_any: &["Ninja", "Turtle"], ..CREATURE };
                activated(d, "{3}", true, vec![either], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
            },
        ),
        // Companion is a deck-building choice, as Zirda's.
        "Jegantha, the Wellspring" => s(
            &[
                "Companion — No card in your starting deck has more than one of the same mana symbol in its mana cost.",
                "{T}: Add {W}{U}{B}{R}{G}. This mana can't be spent to pay generic mana costs.",
            ],
            |d, _| {
                let five = Color::ALL.map(|c| add(one(c), W4cManaCount::Fixed(1), Some(W4cManaUse::NotGeneric), None));
                activated(d, "", true, vec![], five.to_vec());
            },
        ),
        "Overgrowth" => s(
            &["Enchant land", "Whenever enchanted land is tapped for mana, its controller adds an additional {G}{G}."],
            |d, _| land_mana_aura(d, one(Color::Green), 2),
        ),
        "Dawn's Reflection" => s(
            &[
                "Enchant land",
                "Whenever enchanted land is tapped for mana, its controller adds an additional two mana in any combination of colors.",
            ],
            |d, _| land_mana_aura(d, ManaSource::of(&Color::ALL), 2),
        ),
        "Voldaren Estate" => s(
            &[
                "{T}: Add {C}.",
                "{T}, Pay 1 life: Add one mana of any color. Spend this mana only to cast a Vampire spell.",
                "{5}, {T}: Create a Blood token. This ability costs {1} less to activate for each Vampire you control.",
            ],
            |d, t| {
                colorless_or_any_for(d, W4cManaUse::SubtypeSpells(&["Vampire"]));
                d.mana_ext.colored_life_cost = true;
                let blood = Effect::CreateToken { who: Who::You, def: t.blood, n: 1 };
                let n = activated(d, "{5}", true, vec![], vec![blood]);
                d.activated[n].lppb_less_per_subtype = Some("Vampire");
            },
        ),
        "Master of Dark Rites" => s(
            &["{T}, Sacrifice another creature: Add {B}{B}{B}. Spend this mana only to cast Vampire, Cleric, and/or Demon spells."],
            |d, _| {
                let use_ = W4cManaUse::SubtypeSpells(&["Vampire", "Cleric", "Demon"]);
                let n = activated(d, "", true, vec![], vec![add(one(Color::Black), W4cManaCount::Fixed(3), Some(use_), None)]);
                d.activated[n].sacrifice_other_creature = true;
            },
        ),
        // Combat damage to a planeswalker isn't seen (as Grateful Apparition, Bladewing): players only.
        "Neheb, Dreadhorde Champion" => s(
            &["Whenever Neheb deals combat damage to a player or planeswalker, you may discard any number of cards. If you do, draw that many cards and add that much {R}. Until end of turn, you don't lose this mana as steps and phases end."],
            |d, _| {
                let e = vec![
                    w4c(W4cManaEffect::NoteHand),
                    Effect::DiscardUpToThenDrawThatMany(u8::MAX),
                    w4c(W4cManaEffect::AddKeptPerDiscard(one(Color::Red))),
                ];
                on(d, When::DealsCombatDamageToPlayer, vec![], e);
            },
        ),
        "Freya Crescent" => s(
            &[
                "Jump — During your turn, Freya Crescent has flying.",
                "{T}: Add {R}. Spend this mana only to cast an Equipment spell or activate an equip ability.",
            ],
            |d, _| {
                static_on(d, Scope::This, true, Keywords::FLYING);
                d.mana = Some(one(Color::Red));
                d.mana_ext.w4c_mana.use_ = Some(W4cManaUse::EquipmentSpellsOrEquip);
            },
        ),
        "Pyromancer's Goggles" => s(
            &["{T}: Add {R}. When that mana is spent to cast a red instant or sorcery spell, copy that spell and you may choose new targets for the copy."],
            |d, _| {
                let rider = Some(W4cManaRider::CopyRedInstantSorcery);
                activated(d, "", true, vec![], vec![add(one(Color::Red), W4cManaCount::Fixed(1), None, rider)]);
                on(d, When::LpPbManaSpent, vec![], vec![w4c(W4cManaEffect::CopySpentSpell)]);
            },
        ),
        // "Time Lord" is one creature type; the pool's type lines are split into words, and no other
        // type has the word "Lord".
        "Gallifrey Council Chamber" => s(
            &[
                "When Gallifrey Council Chamber enters, surveil 1.",
                "{T}: Add {C}.",
                "{T}: Add one mana of any color. Spend this mana only to cast a Time Lord or Alien spell or activate an ability of a Time Lord or Alien.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 1 }]);
                colorless_or_any_for(d, W4cManaUse::SubtypeSpellsOrAbilities(&["Lord", "Alien"]));
            },
        ),
        "Troyan, Gutsy Explorer" => s(
            &[
                "{T}: Add {G}{U}. Spend this mana only to cast spells with mana value 5 or greater or spells with {X} in their mana costs.",
                "{U}, {T}: Draw a card, then discard a card.",
            ],
            |d, _| {
                let use_ = Some(W4cManaUse::MvAtLeastOrXSpells(5));
                let both = [Color::Green, Color::Blue].map(|c| add(one(c), W4cManaCount::Fixed(1), use_, None));
                activated(d, "", true, vec![], both.to_vec());
                activated(d, "{U}", true, vec![], vec![draw(1), discard(1)]);
            },
        ),
        "Séance Board" => s(
            &[
                "Morbid — At the beginning of each end step, if a creature died this turn, put a soul counter on this artifact.",
                "{T}: Add X mana of any one color, where X is the number of soul counters on this artifact. Spend this mana only to cast instant, sorcery, Demon, and Spirit spells.",
            ],
            |d, _| {
                let mut a = Ability::new(vec![], vec![Effect::KindCounterSelf(1)]);
                a.condition = Some(Condition::CreatureDiedThisTurn);
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: false }, ability: a });
                for c in Color::ALL {
                    let use_ = W4cManaUse::InstantSorceryOrSubtypeSpells(&["Demon", "Spirit"]);
                    activated(d, "", true, vec![], vec![add(one(c), W4cManaCount::SourceKindCounters, Some(use_), None)]);
                }
            },
        ),
        "Untaidake, the Cloud Keeper" => s(
            &["Untaidake enters tapped.", "{T}, Pay 2 life: Add {C}{C}. Spend this mana only to cast legendary spells."],
            |d, _| {
                d.enters_tapped = true;
                let n = activated(d, "", true, vec![], vec![add(C, W4cManaCount::Fixed(2), Some(W4cManaUse::LegendarySpells), None)]);
                d.activated[n].life = 2;
            },
        ),
        // The paid ability twice: the automatic payment's (as Conduit Pylons'), and the player's own.
        "Study Hall" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}: Add one mana of any color. When you spend this mana to cast your commander, scry X, where X is the number of times it's been cast from the command zone this game.",
            ],
            |d, _| {
                d.mana = Some(C);
                let any = ManaSource::of(&Color::ALL);
                let rider = Some(W4cManaRider::ScryCommanderCasts);
                d.paid_mana = Some((ManaCost::parse("{1}").expect("a mana cost"), [any, ManaSource::default()]));
                d.mana_ext.w4c_mana.paid_rider = rider;
                activated(d, "{1}", true, vec![], vec![add(any, W4cManaCount::Fixed(1), None, rider)]);
                on(d, When::LpPbManaSpent, vec![], vec![w4c(W4cManaEffect::ScryCommanderCasts)]);
            },
        ),
        "Generator Servant" => s(
            &["{T}, Sacrifice this creature: Add {C}{C}. If any of that mana is spent on a creature spell, it gains haste until end of turn."],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![add(C, W4cManaCount::Fixed(2), None, Some(W4cManaRider::CreatureHaste))]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Its mana pays automatically as yours; the ability itself lets you name any player.
        "Victory Chimes" => s(
            &["Untap this artifact during each other player's untap step.", "{T}: A player of your choice adds {C}."],
            |d, _| {
                d.gr_pc.untaps_self_on_others_untap = true;
                d.mana = Some(C);
                activated(d, "", true, vec![], vec![w4c(W4cManaEffect::ChosenPlayerAdds(C))]);
            },
        ),
        "White Lotus Hideout" => s(
            &[
                "{T}: Add {C}.",
                "{T}: Add one mana of any color. Spend this mana only to cast a Lesson or Shrine spell.",
                "{1}, {T}: Add one mana of any color.",
            ],
            |d, _| {
                colorless_or_any_for(d, W4cManaUse::SubtypeSpells(&["Lesson", "Shrine"]));
                let any = ManaSource::of(&Color::ALL);
                d.paid_mana = Some((ManaCost::parse("{1}").expect("a mana cost"), [any, ManaSource::default()]));
            },
        ),
        "Purple Dragon Punks" => s(
            &["{T}: Add {R}. Spend this mana only to cast an artifact spell or to activate an ability."],
            |d, _| {
                d.mana = Some(one(Color::Red));
                d.mana_ext.w4c_mana.use_ = Some(W4cManaUse::ArtifactSpellsOrAnyAbility);
            },
        ),
        "Obsidian Obelisk" => s(
            &["This artifact enters tapped.", "{T}: Add {C}.", "{T}: Add one mana of any color. Spend this mana only to cast a multicolored spell."],
            |d, _| {
                d.enters_tapped = true;
                colorless_or_any_for(d, W4cManaUse::MulticoloredSpells);
            },
        ),
        "Cormela, Glamour Thief" => s(
            &[
                "{1}, {T}: Add {U}{B}{R}. Spend this mana only to cast instant and/or sorcery spells.",
                "When Cormela dies, return up to one target instant or sorcery card from your graveyard to your hand.",
            ],
            |d, _| {
                let three = [Color::Blue, Color::Black, Color::Red];
                activated(d, "{1}", true, vec![], three.map(|c| add(one(c), W4cManaCount::Fixed(1), INSTANT_SORCERY, None)).to_vec());
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                d.triggers.push(Trigger { when: When::Dies, ability: up_to(vec![card], vec![Effect::Bounce(0)]) });
            },
        ),
        "Hydro-Channeler" => s(
            &[
                "{T}: Add {U}. Spend this mana only to cast an instant or sorcery spell.",
                "{1}, {T}: Add one mana of any color. Spend this mana only to cast an instant or sorcery spell.",
            ],
            |d, _| {
                d.mana = Some(one(Color::Blue));
                d.mana_ext.w4c_mana.use_ = INSTANT_SORCERY;
                activated(d, "{1}", true, vec![], vec![add(ManaSource::of(&Color::ALL), W4cManaCount::Fixed(1), INSTANT_SORCERY, None)]);
            },
        ),
        "Abstract Paintmage" => s(
            &["At the beginning of your first main phase, add {U}{R}. Spend this mana only to cast instant and sorcery spells."],
            |d, _| {
                let two = [Color::Blue, Color::Red].map(|c| add(one(c), W4cManaCount::Fixed(1), INSTANT_SORCERY, None));
                on(d, When::FirstMainPhaseYourTurn, vec![], two.to_vec());
            },
        ),
        "Hermitic Herbalist" => s(
            &["{T}: Add one mana of any color.", "{T}: Add two mana in any combination of colors. Spend this mana only to cast Lesson spells."],
            |d, _| {
                let any = ManaSource::of(&Color::ALL);
                d.mana = Some(any);
                activated(d, "", true, vec![], vec![add(any, W4cManaCount::Fixed(2), Some(W4cManaUse::SubtypeSpells(&["Lesson"])), None)]);
            },
        ),
        "Steelswarm Operator" => s(
            &[
                "{T}: Add {U}. Spend this mana only to cast an artifact spell.",
                "{T}: Add {U}{U}. Spend this mana only to activate abilities of artifact sources.",
            ],
            |d, _| {
                d.mana = Some(one(Color::Blue));
                d.mana_ext.w4c_mana.use_ = Some(W4cManaUse::ArtifactSpells);
                activated(d, "", true, vec![], vec![add(one(Color::Blue), W4cManaCount::Fixed(2), Some(W4cManaUse::ArtifactAbilities), None)]);
            },
        ),
        "Guidelight Optimizer" => s(
            &["{T}: Add {U}. Spend this mana only to cast an artifact spell or activate an ability."],
            |d, _| {
                d.mana = Some(one(Color::Blue));
                d.mana_ext.w4c_mana.use_ = Some(W4cManaUse::ArtifactSpellsOrAnyAbility);
            },
        ),
        "Thieving Varmint" => s(
            &["{T}, Pay 1 life: Add two mana of any one color. Spend this mana only to cast spells you don't own."],
            |d, _| {
                for c in Color::ALL {
                    let n = activated(d, "", true, vec![], vec![add(one(c), W4cManaCount::Fixed(2), Some(W4cManaUse::SpellsYouDontOwn), None)]);
                    d.activated[n].life = 1;
                }
            },
        ),
        "Pillar of Origins" => s(
            &["As this artifact enters, choose a creature type.", "{T}: Add one mana of any color. Spend this mana only to cast a creature spell of the chosen type."],
            |d, _| {
                d.choose_creature_type = true;
                d.mana = Some(ManaSource::of(&Color::ALL));
                d.mana_ext.w4c_mana.use_ = Some(W4cManaUse::ChosenTypeCreatureSpells);
            },
        ),
        "Shang-Chi, Master of Kung Fu" => s(
            &[
                "You may activate abilities of creatures you control as though those creatures had haste.",
                "{T}: Add two mana of any one color. Spend this mana only to activate abilities of creature sources.",
            ],
            |d, _| {
                d.creatures_abilities_haste = true;
                for c in Color::ALL {
                    activated(d, "", true, vec![], vec![add(one(c), W4cManaCount::Fixed(2), Some(W4cManaUse::CreatureAbilities), None)]);
                }
            },
        ),
        "Cryptic Trilobite" => s(
            &[
                "This creature enters with X +1/+1 counters on it.",
                "Remove a +1/+1 counter from this creature: Add {C}{C}. Spend this mana only to activate abilities.",
                "{1}, {T}: Put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                d.enters_with_x_counters = true;
                let n = activated(d, "", false, vec![], vec![add(C, W4cManaCount::Fixed(2), Some(W4cManaUse::Abilities), None)]);
                d.activated[n].remove_plus_counters = 1;
                activated(d, "{1}", true, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Gideon's Memorial" => s(
            &[
                "Creature tokens you control get +1/+0 and have vigilance.",
                "{T}: Add one mana of any color. Spend this mana only to cast a planeswalker spell.",
                "{1}{W}, Discard this card: It deals 4 damage to target attacking or blocking creature.",
            ],
            |d, _| {
                static_on(d, Scope::YourCreatureTokens, false, Keywords::VIGILANCE);
                d.statics.last_mut().expect("the static").power = 1;
                d.mana = Some(ManaSource::of(&Color::ALL));
                d.mana_ext.w4c_mana.use_ = Some(W4cManaUse::PlaneswalkerSpells);
                let fighting = Filter { in_combat: true, ..CREATURE };
                let n = activated(d, "{1}{W}", false, vec![fighting], vec![damage(4, Recipient::Target(0))]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        // Its color is settled as it's spent, as the engine's "any color" is.
        "Qo'noS Quartermaster" => s(
            &["Whenever this creature attacks, add one mana of any color. Until end of turn, you don't lose this mana as steps and phases end."],
            |d, _| on(d, When::Attacks, vec![], vec![w4c(W4cManaEffect::AddKept(ManaSource::of(&Color::ALL), W4cManaCount::Fixed(1)))]),
        ),
        "Colossal Plow" => s(
            &["Whenever this Vehicle attacks, add {W}{W}{W} and you gain 3 life. Until end of turn, you don't lose this mana as steps and phases end.", "Crew 6"],
            |d, _| {
                let add = w4c(W4cManaEffect::AddKept(one(Color::White), W4cManaCount::Fixed(3)));
                on(d, When::Attacks, vec![], vec![add, Effect::GainLife { who: Who::You, n: 3 }]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 6;
            },
        ),
        "Raphael, Ninja Destroyer" => s(
            &[
                "Raphael must be blocked if able.",
                "Enrage — Whenever Raphael is dealt damage, add that much {R}. Until end of turn, you don't lose this mana as steps and phases end.",
            ],
            |d, _| {
                // As Vinebred Brawler: it matters only while attacking, so it's set as it attacks.
                on(d, When::Attacks, vec![], vec![Effect::MustBeBlockedThisTurnSelf]);
                on(d, When::DealtDamage, vec![], vec![w4c(W4cManaEffect::AddKept(one(Color::Red), W4cManaCount::Amount))]);
            },
        ),
        // As Victory Chimes: it pays automatically as yours; the ability itself lets you name any
        // player. The color is that player's to pick, as the mana is spent (as AddManaAnyColor's).
        "Spectral Searchlight" => s(&["{T}: Choose a player. That player adds one mana of any color they choose."], |d, _| {
            let any = ManaSource::of(&Color::ALL);
            d.mana = Some(any);
            activated(d, "", true, vec![], vec![w4c(W4cManaEffect::ChosenPlayerAdds(any))]);
        }),
        // The Adventure as Bramble Familiar's.
        "James, Wandering Dad // Follow Him" => s(
            &["{T}: Add {C}{C}. Spend this mana only to activate abilities.", "Omen: Investigate X times."],
            |d, t| {
                activated(d, "", true, vec![], vec![add(C, W4cManaCount::Fixed(2), Some(W4cManaUse::Abilities), None)]);
                omen(d, Ability::new(vec![], vec![w4c(W4cManaEffect::InvestigateX { def: t.clue })]));
                d.adventure = true;
            },
        ),
        "An Unexpected Party // At the Door" => s(
            &[
                "As this enchantment enters, choose a creature type.",
                "Creatures you control of the chosen type get +2/+2.",
                "Omen: Create X 2/2 red Dwarf creature tokens.",
            ],
            |d, t| {
                d.choose_creature_type = true;
                static_on(d, Scope::YourCreaturesOfChosenType, false, Keywords::NONE);
                let up = d.statics.last_mut().expect("the static");
                (up.power, up.toughness) = (2, 2);
                omen(d, Ability::new(vec![], vec![Effect::CreateTokensX { def: t.dwarf_red }]));
                d.adventure = true;
            },
        ),
        _ => None,
    }
}

#[rustfmt::skip]
pub const W4_C_MANA_SCRIPTED: &[&str] = &[
    "Uthros, Titanic Godcore",
    "Woodland Weavemaster",
    "Great Hall of the Citadel",
    "Mana Reflection",
    "Turtle Lair",
    "Jegantha, the Wellspring",
    "Overgrowth",
    "Dawn's Reflection",
    "Voldaren Estate",
    "Master of Dark Rites",
    "Neheb, Dreadhorde Champion",
    "Freya Crescent",
    "Pyromancer's Goggles",
    "Gallifrey Council Chamber",
    "Troyan, Gutsy Explorer",
    "Séance Board",
    "Untaidake, the Cloud Keeper",
    "Study Hall",
    "Generator Servant",
    "Victory Chimes",
    "White Lotus Hideout",
    "Purple Dragon Punks",
    "Obsidian Obelisk",
    "Cormela, Glamour Thief",
    "Hydro-Channeler",
    "Abstract Paintmage",
    "Hermitic Herbalist",
    "Steelswarm Operator",
    "Guidelight Optimizer",
    "Thieving Varmint",
    "Pillar of Origins",
    "Shang-Chi, Master of Kung Fu",
    "Cryptic Trilobite",
    "Gideon's Memorial",
    "Qo'noS Quartermaster",
    "Colossal Plow",
    "Raphael, Ninja Destroyer",
    "Spectral Searchlight",
    "James, Wandering Dad // Follow Him",
    "An Unexpected Party // At the Door",
];
