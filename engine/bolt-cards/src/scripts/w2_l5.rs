//! Cards push 2, lane L5: missing cards of NL precons and league decks, card-only (no
//! engine-core changes). Card text: assets/CMD_oracle_ext.json. Tests: tests/w2_l5.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Thornglint Bridge.
        "Highland Lake" => s(&["This land enters tapped.", "{T}: Add {U} or {R}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Blue, Color::Red]));
        }),
        // As Shrieking Drake (flash from the keyword).
        "Whitemane Lion" => s(&["When this creature enters, return a creature you control to its owner's hand."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::ReturnCreatureYouControl])
        }),
        // As Dragonspeaker Shaman.
        "Stinkdrinker Daredevil" => s(&["Giant spells you cast cost {2} less to cast."], |d, _| {
            d.mana_ext.subtype_spell_discount = Some(("Giant", 2));
        }),
        // "Goblins you control" = the other Goblins plus this Goblin itself.
        "Goblin Warchief" => s(&["Goblin spells you cast cost {1} less to cast.", "Goblins you control have haste."], |d, _| {
            d.mana_ext.subtype_spell_discount = Some(("Goblin", 1));
            static_on(d, Scope::OtherYourSubtype("Goblin"), false, Keywords::HASTE);
            static_on(d, Scope::This, false, Keywords::HASTE);
        }),
        // As `lord`, with the keywords (its own vigilance and trample are printed).
        "Pheres-Band Warchief" => s(&["Other Centaur creatures you control get +1/+1 and have vigilance and trample."], |d, _| {
            d.statics.push(Static {
                subtype: None,
                lose_abilities: false,
                base_pt: None,
                protection: [false; 5],
                scale: None,
                scope: Scope::OtherYourSubtype("Centaur"),
                your_turn_only: false,
                condition: None,
                power: 1,
                toughness: 1,
                keywords: Keywords::VIGILANCE.with(Keywords::TRAMPLE),
                set_colors: None,
                becomes_land: false,
            });
        }),
        // As Chromatic Sphere's ability, with the draw as Ichor Wellspring's graveyard trigger.
        "Chromatic Star" => s(
            &[
                "{1}, {T}, Sacrifice this artifact: Add one mana of any color.",
                "When this artifact is put into a graveyard from the battlefield, draw a card.",
            ],
            |d, _| {
                let n = activated(d, "{1}", true, vec![], vec![Effect::AddManaAnyColor]);
                d.activated[n].sacrifice_self = true;
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![draw(1)]);
            },
        ),
        // Landcycling as Elvish Aberration's, twice.
        "Valley Rannet" => s(&["Mountaincycling {2}, forestcycling {2}"], |d, _| {
            for land in ["Mountain", "Forest"] {
                let what = SearchFor::LandTypes { types: land_types(&[land]), basic: false };
                let n = activated(d, "{2}", false, vec![], vec![search(what, SearchTo::Hand)]);
                d.activated[n].from_hand_discard = true;
                d.activated[n].cycling = true;
            }
        }),
        // As Campus Guide, for an enchantment card.
        "Moon-Blessed Cleric" => s(
            &["Divine Intervention — When this creature enters, you may search your library for an enchantment card, reveal it, then shuffle and put that card on top."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::Enchantment, SearchTo::Top)]),
        ),
        // As Setessan Champion's trigger.
        "Sage of Mysteries" => s(
            &["Constellation — Whenever an enchantment you control enters, target player mills two cards."],
            |d, _| {
                on(d, When::EnchantmentYouControlEnters, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 2 }]);
            },
        ),
        // As Damn's overload, with Smash to Dust's sweep ("you don't control" = opponents').
        "Mizzium Mortars" => s(
            &["Mizzium Mortars deals 4 damage to target creature you don't control.", "Overload {3}{R}{R}{R}"],
            |d, _| {
                let theirs = CREATURE.controlled_by(Controller::Opponent);
                spell(d, vec![theirs], vec![damage(4, Recipient::Target(0))]);
                d.alt_cost = Some((ManaCost::parse("{3}{R}{R}{R}").expect("cost"), 0));
                let sweep = Effect::DamageEachOpponentAndTheirs { amount: 4, player: false, planeswalkers: false };
                d.overload_spell = Some(Ability::new(vec![], vec![sweep]));
            },
        ),
        // The untap as Basalt Monolith's, paid as Relic of Legends' tap cost (any legendary permanent).
        "Honor-Worn Shaku" => s(&["{T}: Add {C}.", "Tap an untapped legendary permanent you control: Untap this artifact."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            let n = activated(d, "", false, vec![], vec![Effect::UntapSelf]);
            d.activated[n].tap_named_permanent = Some(Filter {
                players: false,
                creatures: false,
                planeswalkers: false,
                any_permanent: true,
                legendary_only: true,
                controller: Controller::You,
                ..Filter::ANY
            });
        }),
        // As Fervent Champion's red-creature scope (pg_grow_r4_pa; 3 = red).
        "Bloodmark Mentor" => s(&["Red creatures you control have first strike."], |d, _| {
            static_on(d, Scope::LpPaYourCreaturesOfColor(3), false, Keywords::FIRST_STRIKE);
        }),
        // As Krark-Clan Ironworks, with {T}.
        "Krark-Clan Stoker" => s(&["{T}, Sacrifice an artifact: Add {R}{R}."], |d, _| {
            let n = activated(d, "", true, vec![], vec![Effect::AddMana { color: Color::Red, n: 2 }]);
            d.activated[n].sacrifice_artifact = true;
        }),
        // The return as Regrowth's.
        "Codex Shredder" => s(
            &[
                "{T}: Target player mills a card.",
                "{5}, {T}, Sacrifice this artifact: Return target card from your graveyard to your hand.",
            ],
            |d, _| {
                activated(d, "", true, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 1 }]);
                let n = activated(d, "{5}", true, vec![graveyard_cards(false, Controller::You)], vec![Effect::Bounce(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Defiant Strike" => s(&["Target creature gets +1/+0 until end of turn.", "Draw a card."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }, draw(1)]);
        }),
        // As Thought Monitor (flying from the keyword).
        "Memory Guardian" => s(&["Affinity for artifacts"], |d, _| d.reduction = Some(Reduction::PerArtifactYouControl)),
        // Keywords only (flying, vigilance, lifelink).
        "Aerial Responder" => s(&[], |_, _| {}),
        // As Rolling Hamsphere's damage, at a player or planeswalker.
        "Goblin War Strike" => s(&["Goblin War Strike deals damage to target player or planeswalker equal to the number of Goblins you control."], |d, _| {
            let player_or_pw = Filter { creatures: false, ..Filter::ANY };
            spell(d, vec![player_or_pw], vec![Effect::DamagePerYouControlSubtype { subtype: "Goblin", slot: 0 }]);
        }),
        // The energy as Aether Hub's kin (pg_grow_r12_pd); "Pay {E}" as Demon of Dark Schemes' cost.
        "Aether Hub" => s(
            &["When this land enters, you get {E} .", "{T}: Add {C}.", "{T}, Pay {E}: Add one mana of any color."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Energy(1)]);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let n = activated(d, "", true, vec![], vec![Effect::AddManaAnyColor]);
                d.activated[n].lppa_energy = 1;
            },
        ),
        // Sigarda's Aid's attach (lane S), with Cloud's Equipment filter (pg_lp_f).
        "Brass Squire" => s(&["{T}: Attach target Equipment you control to target creature you control."], |d, _| {
            let equipment = Filter {
                players: false,
                creatures: false,
                planeswalkers: false,
                artifacts: true,
                subtype: Some("Equipment"),
                controller: Controller::You,
                ..Filter::ANY
            };
            let attach = Effect::LaneLpS(bolt_core::LpSEffect::AttachSlotTo { what: 0, to: 1 });
            activated(d, "", true, vec![equipment, YOUR_CREATURE], vec![attach]);
        }),
        // As Holdout Settlement (nl_na), entering tapped, with Fiery Islet's sacrifice-draw minus {T}.
        "Scene of the Crime" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {C}.",
                "{T}, Tap an untapped creature you control: Add one mana of any color.",
                "{2}, Sacrifice this land: Draw a card.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let n = activated(d, "", true, vec![], vec![Effect::AddManaAnyColor]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Crew as Ribskiff's.
        "Cultivator's Caravan" => s(&["{T}: Add one mana of any color.", "Crew 3"], |d, _| {
            d.mana = Some(ManaSource::of(&Color::ALL));
            let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
            d.activated[n].crew = 3;
        }),
        // The upkeep as Exalted Flamer of Tzeentch's, the pump on its cast trigger.
        "Charmbreaker Devils" => s(
            &[
                "At the beginning of your upkeep, return an instant or sorcery card at random from your graveyard to your hand.",
                "Whenever you cast an instant or sorcery spell, this creature gets +4/+0 until end of turn.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::ReturnRandomInstantOrSorceryFromGraveyard]);
                on(d, When::YouCastInstantOrSorcery, vec![], vec![Effect::PumpSelf { power: 4, toughness: 0 }]);
            },
        ),
        _ => None,
    }
}

pub const W2_L5_SCRIPTED: &[&str] = &[
    "Highland Lake",
    "Whitemane Lion",
    "Stinkdrinker Daredevil",
    "Goblin Warchief",
    "Pheres-Band Warchief",
    "Chromatic Star",
    "Valley Rannet",
    "Moon-Blessed Cleric",
    "Sage of Mysteries",
    "Mizzium Mortars",
    "Honor-Worn Shaku",
    "Bloodmark Mentor",
    "Krark-Clan Stoker",
    "Codex Shredder",
    "Defiant Strike",
    "Memory Guardian",
    "Aerial Responder",
    "Goblin War Strike",
    "Aether Hub",
    "Brass Squire",
    "Scene of the Crime",
    "Cultivator's Caravan",
    "Charmbreaker Devils",
];
