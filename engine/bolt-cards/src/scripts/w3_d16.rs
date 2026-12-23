//! Cards push 3, desktop lane D16: NL precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_d16.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{G9Effect, LpPaEffect, LpPbEffect};

/// Madness (CR 702.35), as Markov Baron's (w2_l2).
fn madness(d: &mut CardDef, cost: &str) {
    d.mana_ext.madness = Some(ManaCost::parse(cost).expect("cost"));
    on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Faerie Mastermind's kin: the second-draw trigger; the loot as Rona's.
        "Improbable Alliance" => s(
            &[
                "Whenever you draw your second card each turn, create a 1/1 blue Faerie creature token with flying.",
                "{4}{U}{R}: Draw a card, then discard a card.",
            ],
            |d, t| {
                on(d, When::YouDrawSecond, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("faerie_1_1_blue_flying"), n: 1 }]);
                activated(d, "{4}{U}{R}", false, vec![], vec![draw(1), discard(1)]);
            },
        ),
        // Madness as Markov Baron's.
        "Murderous Compulsion" => s(&["Destroy target tapped creature.", "Madness {1}{B}"], |d, _| {
            spell(d, vec![Filter { tapped_only: true, ..CREATURE }], vec![Effect::Destroy(0)]);
            madness(d, "{1}{B}");
        }),
        // "You may reveal": a yes or no; the draw only when the top card is a creature card, as
        // Domri Rade's +1.
        "Elven Farsight" => s(
            &["Scry 3, then you may reveal the top card of your library. If a creature card is revealed this way, draw a card."],
            |d, _| {
                let top = Effect::LaneLpPb(LpPbEffect::G9(G9Effect::StopUnlessTopCreature));
                spell(d, vec![], vec![Effect::Scry { n: 3 }, Effect::MayContinue, top, draw(1)]);
            },
        ),
        // As Wrathful Red Dragon's trigger, to a player or planeswalker.
        "Spiteful Sliver" => s(
            &["Sliver creatures you control have \"Whenever this creature is dealt damage, it deals that much damage to target player or planeswalker.\""],
            |d, _| {
                d.lp_pa.subtype_dealt_damage_trigger = Some(("Sliver", d.triggers.len()));
                let target = Filter { creatures: false, ..Filter::ANY };
                on(d, When::Never, vec![target], vec![Effect::LaneLpPa(LpPaEffect::ExtraDealsAmountToSlot(0))]);
            },
        ),
        // As Marrow-Gnawer's Rats.
        "Two-Headed Sliver" => s(&["All Sliver creatures have menace."], |d, _| {
            static_on(d, Scope::LpJSubtypeCreatures("Sliver"), false, Keywords::MENACE);
        }),
        // The return as Kaya's Ghostform's, only when it dies (as Gift of Immortality).
        "Fool's Demise" => s(
            &[
                "Enchant creature",
                "When enchanted creature dies, return that card to the battlefield under your control.",
                "When this Aura is put into a graveyard from the battlefield, return it to its owner's hand.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.lp_pa.ghostform_trigger = Some(d.triggers.len());
                d.lp_pa.ghostform_dies_only = true;
                on(d, When::Never, vec![], vec![Effect::LaneLpPa(LpPaEffect::ReturnExtraUnderYourControl)]);
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![Effect::ReturnSelfToHand]);
            },
        ),
        // The Necron Warriors are Biotransference's; unearth as Perennial Behemoth's.
        "Royal Warden" => s(
            &[
                "Phalanx Commander — When this creature enters, create two tapped 2/2 black Necron Warrior artifact creature tokens.",
                "Unearth {3}{B}",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateTokensTapped { def: t.necron_warrior, n: 2 }]);
                let n = activated(d, "{3}{B}", false, vec![], vec![Effect::Unearth]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Tidings" => s(&["Draw four cards."], |d, _| spell(d, vec![], vec![draw(4)])),
        // As Pestilence Demon's damage.
        "Volcanic Fallout" => s(
            &["This spell can't be countered.", "Volcanic Fallout deals 2 damage to each creature and each player."],
            |d, _| {
                d.mana_ext.w4c_bugs4.damage_at_once = true;
                d.uncounterable = true;
                spell(d, vec![], vec![damage(2, Recipient::EachCreature { without_flying: false }), damage(2, Recipient::EachPlayer)]);
            },
        ),
        "Four Knocks" => s(&["Vanishing 4", "At the beginning of your first main phase, draw a card."], |d, _| {
            d.vanishing = 4;
            on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::VanishingTick]);
            on(d, When::FirstMainPhaseYourTurn, vec![], vec![draw(1)]);
        }),
        // As Martial Impetus, with its own attack trigger.
        "Coercive Impetus" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +1/+1 and is goaded.",
                "Whenever enchanted creature attacks, you draw a card and lose 1 life.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 1, 1, Keywords::NONE);
                d.goads_enchanted = true;
                on(d, When::EnchantedAttacks, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
            },
        ),
        "Baleful Force" => s(&["At the beginning of each upkeep, you draw a card and you lose 1 life."], |d, _| {
            on(d, When::Upkeep { your_turn_only: false }, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
        }),
        "The Circle of Loyalty" => s(
            &[
                "Affinity for Knights",
                "Creatures you control get +1/+1.",
                "Whenever you cast a legendary spell, create a 2/2 white Knight creature token with vigilance.",
                "{3}{W}, {T}: Create a 2/2 white Knight creature token with vigilance.",
            ],
            |d, t| {
                d.reduction = Some(Reduction::PerYouControl("Knight"));
                static_on(d, Scope::YourCreatures, false, Keywords::NONE);
                let anthem = d.statics.last_mut().expect("the anthem");
                anthem.power = 1;
                anthem.toughness = 1;
                let knight = Effect::CreateToken { who: Who::You, def: t.grown("knight_2_2_white_vigilance"), n: 1 };
                on(d, When::YouCastLegendary, vec![], vec![knight]);
                activated(d, "{3}{W}", true, vec![], vec![knight]);
            },
        ),
        "Flight of Equenauts" => s(&["Convoke"], |d, _| {
            d.mana_ext.convoke = true;
        }),
        // Battle cry as Goblin Wardriver's.
        "Primaris Chaplain" => s(
            &["Battle cry", "Rosarius — Whenever this creature attacks, it gains indestructible until end of turn."],
            |d, _| {
                on(d, When::Attacks, vec![], vec![Effect::LaneLpPa(LpPaEffect::BattleCry)]);
                on(d, When::Attacks, vec![], vec![Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE }]);
            },
        ),
        // The sacrifices in turn order, as Henrika Domnathi's.
        "Taste of Death" => s(&["Each player sacrifices three creatures of their choice. You create three Food tokens."], |d, t| {
            let mut effects = [Who::ActivePlayer, Who::NonActivePlayers].map(|who| Effect::SacrificeCreatures { who, n: 3 }).to_vec();
            effects.push(Effect::CreateToken { who: Who::You, def: t.food, n: 3 });
            spell(d, vec![], effects);
        }),
        // As The Odd Acorn Gang's Squirrels.
        "Titan of Eternal Fire" => s(
            &["Each Human creature you control has \"{R}, {T}: This creature deals 1 damage to any target.\""],
            |d, _| {
                let ping = Activated {
                    mana: ManaCost::parse("{R}").expect("cost"),
                    tap: true,
                    ability: Ability::new(vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]),
                    ..Activated::default()
                };
                d.subtype_you_control_has = Some(("Human", vec![ping]));
            },
        ),
        // As Tectonic Edge.
        "Encroaching Wastes" => s(
            &["{T}: Add {C}.", "{4}, {T}, Sacrifice this land: Destroy target nonbasic land."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, nonbasic: true, ..Filter::ANY };
                let n = activated(d, "{4}", true, vec![land], vec![Effect::Destroy(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Living weapon as Kaldra Compleat's; the bonus as Blanchwood Armor's.
        "Lashwrithe" => s(
            &["Living weapon", "Equipped creature gets +1/+1 for each Swamp you control.", "Equip {B/P}{B/P}"],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.germ, n: 1 }, Effect::AttachToCreated]);
                attached(d, false, 1, 1, Keywords::NONE);
                d.statics.last_mut().expect("the bonus").scale = Some(Scale::PerYouControlSubtype("Swamp"));
                equip(d, "{B}{B}");
                d.activated.last_mut().expect("the equip ability").phyrexian = [0, 0, 2, 0, 0];
            },
        ),
        // Cycling and its trigger as Decree of Savagery's.
        "Dirge of Dread" => s(
            &[
                "All creatures gain fear until end of turn.",
                "Cycling {1}{B}",
                "When you cycle this card, you may have target creature gain fear until end of turn.",
            ],
            |d, _| {
                let all = [Who::You, Who::EachOpponent].map(|who| Effect::GrantAll { who, keywords: Keywords::FEAR });
                spell(d, vec![], all.to_vec());
                let n = activated(d, "{1}{B}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
                may(d, When::YouCycleThis, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::FEAR }]);
            },
        ),
        // A fetch land without the life.
        "Bad River" => s(
            &["This land enters tapped.", "{T}, Sacrifice this land: Search your library for an Island or Swamp card, put it onto the battlefield, then shuffle."],
            |d, _| {
                d.enters_tapped = true;
                fetch_land(d, &["Island", "Swamp"]);
                d.activated.last_mut().expect("the fetch").life = 0;
            },
        ),
        "Colossal Might" => s(&["Target creature gets +4/+2 and gains trample until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 4, toughness: 2 }, Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }]);
        }),
        "Bonesplitter" => s(&["Equipped creature gets +2/+0.", "Equip {1}"], |d, _| {
            attached(d, false, 2, 0, Keywords::NONE);
            equip(d, "{1}");
        }),
        // As Aether Hub.
        "Servant of the Conduit" => s(
            &["When this creature enters, you get {E}{E} .", "{T}, Pay {E}: Add one mana of any color."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Energy(2)]);
                let n = activated(d, "", true, vec![], vec![Effect::AddManaAnyColor]);
                d.activated[n].lppa_energy = 1;
            },
        ),
        // The granted ability as Squirrel Nest's.
        "Gift of Paradise" => s(
            &["Enchant land", "When this Aura enters, you gain 3 life.", "Enchanted land has \"{T}: Add two mana of any one color.\""],
            |d, _| {
                d.aura = true;
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                d.spell = Some(Ability::new(vec![land], vec![]));
                on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
                let n = activated(d, "", false, vec![], vec![Effect::AddManaOneColor(2)]);
                d.activated[n].granted_to_attached = true;
                d.activated[n].tap_attached = true;
            },
        ),
        // Levels as Fortune Teller's Talent's, whose level 3 this shares; the random exile as Tersa
        // Lightshatter's.
        "Advanced Reconstruction" => s(
            &[
                "At the beginning of your first main phase, mill a card, then exile a card from your graveyard at random. You may play the exiled card this turn.",
                "{1}{R}: Level 2",
                "Whenever one or more cards leave your graveyard, this Class deals 2 damage to each opponent.",
                "{1}{R}: Level 3",
                "Spells you cast from anywhere other than your hand cost {2} less to cast.",
            ],
            |d, _| {
                let mill = Effect::Mill { who: Who::You, n: 1 };
                on(d, When::FirstMainPhaseYourTurn, vec![], vec![mill, Effect::ExileRandomFromGraveyardPlayable]);
                for level in [2, 3] {
                    let n = activated(d, "{1}{R}", false, vec![], vec![Effect::ClassLevelUp(level)]);
                    d.activated[n].sorcery = true;
                    d.activated[n].level_up_to = level;
                }
                let burn = vec![damage(2, Recipient::EachOpponent)];
                conditional(d, When::CardsLeaveYourGraveyard, Condition::ClassLevelAtLeast(2), vec![], burn);
                d.mana_ext.not_from_hand_discount = Some((3, 2));
            },
        ),
        // Undying is a keyword the engine carries out (as Mikaeus grants it): nothing to script.
        "Vorapede" => s(&[], |_, _| {}),
        // As Henrika: each mode once for this object; returned by the Prime Bead, it's a new one.
        "Kimoyo Beads" => s(
            &[
                "At the beginning of your end step, choose one that hasn't been chosen \u{2014}",
                "\u{2022} AV Bead \u{2014} Draw a card.",
                "\u{2022} Communication Bead \u{2014} Create two 1/1 white Soldier creature tokens.",
                "\u{2022} Prime Bead \u{2014} You gain 3 life. Exile this artifact, then return it to the battlefield under its owner's control.",
            ],
            |d, t| {
                let soldiers = Effect::CreateToken { who: Who::You, def: t.grown("soldier_1_1_white"), n: 2 };
                let prime = vec![Effect::GainLife { who: Who::You, n: 3 }, Effect::ExileSelfReturn { transformed: false }];
                let modes = vec![
                    Ability::new(vec![], vec![draw(1)]),
                    Ability::new(vec![], vec![soldiers]),
                    Ability::new(vec![], prime),
                ];
                on_modal(d, When::EndStep { your_turn_only: true }, None, modes);
                d.modes_once_ever = true;
            },
        ),
        _ => None,
    }
}

pub const W3_D16_SCRIPTED: &[&str] = &[
    "Improbable Alliance",
    "Murderous Compulsion",
    "Elven Farsight",
    "Spiteful Sliver",
    "Two-Headed Sliver",
    "Fool's Demise",
    "Royal Warden",
    "Tidings",
    "Volcanic Fallout",
    "Four Knocks",
    "Coercive Impetus",
    "Baleful Force",
    "The Circle of Loyalty",
    "Flight of Equenauts",
    "Primaris Chaplain",
    "Taste of Death",
    "Titan of Eternal Fire",
    "Encroaching Wastes",
    "Lashwrithe",
    "Dirge of Dread",
    "Bad River",
    "Colossal Might",
    "Bonesplitter",
    "Servant of the Conduit",
    "Gift of Paradise",
    "Advanced Reconstruction",
    "Vorapede",
    "Kimoyo Beads",
];
