//! Cards push 5, lane P: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_p.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::W4cMassAct as Act;
use bolt_core::W4cMassCmp as Cmp;
use bolt_core::W4cMassEffect as Mass;
use bolt_core::W4cMassKind as Kind;
use bolt_core::W4cMassNum as Num;
use bolt_core::W4cMassTest as MassTest;
use bolt_core::W4cMassWho as MassWho;
use bolt_core::{GrowPcEffect, GrowPdEffect, LpBEffect, LpPaEffect};

const NONLAND: Filter = Filter {
    controller: Controller::Any,
    ..OPP_NONLAND
};
const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);
const TAPPED_CREATURE: Filter = Filter {
    tapped_only: true,
    ..CREATURE
};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

/// "Ninjutsu {cost}" (CR 702.49), as w4_c_zonecast2's.
fn ninjutsu(d: &mut CardDef, cost: &str) {
    let ninja = Effect::LaneLpCl(bolt_core::LpClEffect::Ninjutsu);
    let n = activated(d, cost, false, vec![], vec![ninja]);
    d.activated[n].lpcl_ninjutsu = true;
}

fn make(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Lightning Helix" => s(&["Lightning Helix deals 3 damage to any target and you gain 3 life."], |d, _| {
            spell(d, vec![Filter::ANY], vec![damage(3, Recipient::Target(0)), Effect::GainLife { who: Who::You, n: 3 }]);
        }),
        "Glimpse the Unthinkable" => s(&["Target player mills ten cards."], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 10 }]);
        }),
        // As Assassinate.
        "Take Vengeance" => s(&["Destroy target tapped creature."], |d, _| {
            spell(d, vec![TAPPED_CREATURE], vec![Effect::Destroy(0)]);
        }),
        // As Zealous Lorecaster.
        "Ardent Elementalist" => s(
            &["When this creature enters, return target instant or sorcery card from your graveyard to your hand."],
            |d, _| {
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Filigree Familiar" => s(&["When this creature enters, you gain 2 life.", "When this creature dies, draw a card."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
            on(d, When::Dies, vec![], vec![draw(1)]);
        }),
        // Buyback as Haze of Rage; the rest as Shallow Grave.
        "Corpse Dance" => s(
            &[
                "Buyback {2}",
                "Return the top creature card of your graveyard to the battlefield. That creature gains haste until end of turn. Exile it at the beginning of the next end step.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{2}");
                d.zones.buyback_mana = true;
                spell(d, vec![], vec![Effect::GrowPc(GrowPcEffect::ShallowGrave)]);
            },
        ),
        "Treasured Find" => s(&["Return target card from your graveyard to your hand. Exile Treasured Find."], |d, _| {
            spell(d, vec![graveyard_cards(false, Controller::You)], vec![Effect::Bounce(0), Effect::ExileSourceSpell]);
        }),
        "Wylie Duke, Atiin Hero" => s(&["Whenever Wylie Duke becomes tapped, you gain 1 life and draw a card."], |d, _| {
            on(d, When::BecomesTapped, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }, draw(1)]);
        }),
        "Titanic Ultimatum" => s(
            &["Until end of turn, creatures you control get +5/+5 and gain first strike, trample, and lifelink."],
            |d, _| {
                let k = Keywords::FIRST_STRIKE.with(Keywords::TRAMPLE).with(Keywords::LIFELINK);
                let pump = Effect::PumpAll { who: Who::You, power: 5, toughness: 5 };
                spell(d, vec![], vec![pump, Effect::GrantAll { who: Who::You, keywords: k }]);
            },
        ),
        // As Circle of Power's PumpSubtypeGrant.
        "Adeliz, the Cinder Wind" => s(
            &["Whenever you cast an instant or sorcery spell, Wizards you control get +1/+1 until end of turn."],
            |d, _| {
                let pump = LpBEffect::PumpSubtypeGrant { sub: "Wizard", power: 1, toughness: 1, keywords: Keywords::NONE };
                on(d, When::YouCastInstantOrSorcery, vec![], vec![Effect::LaneLpB(pump)]);
            },
        ),
        "Precinct Captain" => s(
            &["Whenever this creature deals combat damage to a player, create a 1/1 white Soldier creature token."],
            |d, t| on(d, When::DealsCombatDamageToPlayer, vec![], vec![make(t.grown("soldier_1_1_white"), 1)]),
        ),
        "Winds of Rebuke" => s(&["Return target nonland permanent to its owner's hand. Each player mills two cards."], |d, _| {
            let mill_you = Effect::Mill { who: Who::You, n: 2 };
            let mill_them = Effect::Mill { who: Who::EachOpponent, n: 2 };
            spell(d, vec![NONLAND], vec![Effect::Bounce(0), mill_you, mill_them]);
        }),
        // "Another target player": every other player is an opponent.
        "Splinter, Aging Champion" => s(
            &[
                "When Splinter enters, destroy up to one target tapped creature.",
                "When Splinter leaves the battlefield, you and another target player each draw a card.",
            ],
            |d, _| {
                let ability = up_to(vec![TAPPED_CREATURE], vec![Effect::Destroy(0)]);
                d.triggers.push(Trigger { when: When::Enters, ability });
                let draws = vec![draw(1), Effect::Draw { who: Who::TargetPlayer(0), n: 1 }];
                on(d, When::LeavesBattlefield, vec![OPPONENT], draws);
            },
        ),
        // The static as Eidolon of Rhetoric.
        "High Noon" => s(
            &["Each player can't cast more than one spell each turn.", "{4}{R}, Sacrifice this enchantment: It deals 5 damage to any target."],
            |d, _| {
                d.lp_pb.one_spell_each_turn = true;
                let n = activated(d, "{4}{R}", false, vec![Filter::ANY], vec![damage(5, Recipient::Target(0))]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Dragon Egg" => s(
            &["When this creature dies, create a 2/2 red Dragon creature token with flying and \"{R}: This token gets +1/+0 until end of turn.\""],
            |d, t| on(d, When::Dies, vec![], vec![make(t.dragon_2_firebreathing, 1)]),
        ),
        "Benalish Marshal" => s(&["Other creatures you control get +1/+1."], |d, _| {
            static_on(d, Scope::OtherYourCreatures, false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            (st.power, st.toughness) = (1, 1);
        }),
        "Relic Barrier" => s(&["{T}: Tap target artifact."], |d, _| {
            activated(d, "", true, vec![ARTIFACT], vec![Effect::Tap(0)]);
        }),
        // As Raul, Trouble Shooter's mill.
        "Ghoulcaller's Bell" => s(&["{T}: Each player mills a card."], |d, _| {
            let mill = |who| Effect::Mill { who, n: 1 };
            activated(d, "", true, vec![], vec![mill(Who::You), mill(Who::EachOpponent)]);
        }),
        "Intrepid Hero" => s(&["{T}: Destroy target creature with power 4 or greater."], |d, _| {
            let big = Filter { creature_min_power: Some(4), ..CREATURE };
            activated(d, "", true, vec![big], vec![Effect::Destroy(0)]);
        }),
        "Clattering Augur" => s(
            &[
                "This creature can't block.",
                "When this creature enters, you draw a card and you lose 1 life.",
                "{2}{B}{B}: Return this card from your graveyard to your hand.",
            ],
            |d, _| {
                d.cant_block = true;
                on(d, When::Enters, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
                let n = activated(d, "{2}{B}{B}", false, vec![], vec![Effect::ReturnSelfToHand]);
                d.activated[n].from_graveyard = true;
            },
        ),
        // As the Prismatic Lens-style looters: draws, then discards in APNAP order (CR 101.4).
        "Lore Broker" => s(&["{T}: Each player draws a card, then discards a card."], |d, _| {
            let effects = vec![
                draw(1),
                Effect::Draw { who: Who::EachOpponent, n: 1 },
                Effect::Discard { who: Who::ActivePlayer, n: 1 },
                Effect::Discard { who: Who::NonActivePlayers, n: 1 },
            ];
            activated(d, "", true, vec![], effects);
        }),
        "Goggles of Night" => s(
            &["Whenever equipped creature deals combat damage to a player, scry 1, then draw a card.", "Equip {2}"],
            |d, _| {
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![Effect::Scry { n: 1 }, draw(1)]);
                equip(d, "{2}");
            },
        ),
        "Restless Vents" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {B} or {R}.",
                "{1}{B}{R}: Until end of turn, this land becomes a 2/3 black and red Insect creature with menace. It's still a land.",
                "Whenever this land attacks, you may discard a card. If you do, draw a card.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Black, Color::Red]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 2,
                    toughness: 3,
                    subtypes: &["Insect"],
                    keywords: Keywords::MENACE,
                    colors: Some([false, false, true, true, false]),
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{1}{B}{R}", false, vec![], vec![animate]);
                on(d, When::Attacks, vec![], vec![Effect::MayDiscardToDraw]);
            },
        ),
        "Hagra Constrictor" => s(
            &["This creature enters with two +1/+1 counters on it.", "Each creature you control with a +1/+1 counter on it has menace."],
            |d, _| {
                d.enters_counters = Some((2, Condition::Always));
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::MENACE);
            },
        ),
        "Shrine Steward" => s(
            &["When this creature enters, you may search your library for an Aura or Shrine card, reveal it, put it into your hand, then shuffle."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::AnySubtype(&["Aura", "Shrine"]), SearchTo::Hand)]),
        ),
        // A Soldier Hero is granted indestructible twice, which is once.
        "Captain America, Unbowed" => s(
            &["When Captain America enters, Soldiers and Heroes you control gain indestructible until end of turn."],
            |d, _| {
                let grant = |sub| Effect::LaneLpB(LpBEffect::PumpSubtypeGrant { sub, power: 0, toughness: 0, keywords: Keywords::INDESTRUCTIBLE });
                on(d, When::Enters, vec![], vec![grant("Soldier"), grant("Hero")]);
            },
        ),
        "Kessig Malcontents" => s(
            &["When this creature enters, it deals damage to target player or planeswalker equal to the number of Humans you control."],
            |d, _| {
                let f = Filter { creatures: false, ..Filter::ANY };
                on(d, When::Enters, vec![f], vec![Effect::SourceDamagePerSubtypeYouControl { to: 0, sub: "Human" }]);
            },
        ),
        "Ghost-Lit Redeemer" => s(&["{W}, {T}: You gain 2 life.", "Channel \u{2014} {1}{W}, Discard this card: You gain 4 life."], |d, _| {
            activated(d, "{W}", true, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
            let n = activated(d, "{1}{W}", false, vec![], vec![Effect::GainLife { who: Who::You, n: 4 }]);
            d.activated[n].from_hand_discard = true;
        }),
        "Assault Strobe" => s(&["Target creature gains double strike until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE }]);
        }),
        "Roast" => s(&["Roast deals 5 damage to target creature without flying."], |d, _| {
            let f = Filter { creature_without_flying: true, ..CREATURE };
            spell(d, vec![f], vec![damage(5, Recipient::Target(0))]);
        }),
        // As Goblin Motivator.
        "Bloodlust Inciter" => s(&["{T}: Target creature gains haste until end of turn."], |d, _| {
            activated(d, "", true, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::HASTE }]);
        }),
        "Will-o'-the-Wisp" => s(&["{B}: Regenerate this creature."], |d, _| {
            activated(d, "{B}", false, vec![], vec![Effect::RegenerateSelf]);
        }),
        // The discard is the player's pick, as Dream Trawler's.
        "Noose Constrictor" => s(&["Discard a card: This creature gets +1/+1 until end of turn."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            d.activated[n].discard_any_card = true;
        }),
        "Seedcradle Witch" => s(&["{2}{G}{W}: Target creature gets +3/+3 until end of turn. Untap that creature."], |d, _| {
            let effects = vec![Effect::Pump { slot: 0, power: 3, toughness: 3 }, Effect::UntapTarget(0)];
            activated(d, "{2}{G}{W}", false, vec![CREATURE], effects);
        }),
        "Acrobatic Leap" => s(&["Target creature gets +1/+3 and gains flying until end of turn. Untap it."], |d, _| {
            let effects = vec![
                Effect::Pump { slot: 0, power: 1, toughness: 3 },
                Effect::Grant { slot: 0, keywords: Keywords::FLYING },
                Effect::UntapTarget(0),
            ];
            spell(d, vec![CREATURE], effects);
        }),
        // As Obscuring Haze.
        "Thwart the Enemy" => s(&["Prevent all damage that would be dealt this turn by creatures your opponents control."], |d, _| {
            spell(d, vec![], vec![Effect::GrowPd(GrowPdEffect::PreventDamageByOpponentsCreaturesThisTurn)]);
        }),
        "Firemane Avenger" => s(
            &["Battalion \u{2014} Whenever this creature and at least two other creatures attack, this creature deals 3 damage to any target and you gain 3 life."],
            |d, _| {
                let effects = vec![damage(3, Recipient::Target(0)), Effect::GainLife { who: Who::You, n: 3 }];
                on(d, When::W3cFBattalion, vec![Filter::ANY], effects);
            },
        ),
        "Destructive Tampering" => s(
            &["Choose one \u{2014}", "\u{2022} Destroy target artifact.", "\u{2022} Creatures without flying can't block this turn."],
            |d, _| {
                let modes_ = vec![
                    Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
                    Ability::new(vec![], vec![Effect::CreaturesWithoutFlyingCantBlockThisTurn]),
                ];
                modes(d, modes_);
            },
        ),
        // "Target opponent or planeswalker" as two modes, as the w3_d3 dies trigger.
        "Jeskai Charm" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Put target creature on top of its owner's library.",
                "\u{2022} Jeskai Charm deals 4 damage to target opponent or planeswalker.",
                "\u{2022} Creatures you control get +1/+1 and gain lifelink until end of turn.",
            ],
            |d, _| {
                let walker = Filter { players: false, creatures: false, ..Filter::ANY };
                let four = |f| Ability::new(vec![f], vec![damage(4, Recipient::Target(0))]);
                let team = vec![
                    Effect::PumpAll { who: Who::You, power: 1, toughness: 1 },
                    Effect::GrantAll { who: Who::You, keywords: Keywords::LIFELINK },
                ];
                let modes_ = vec![
                    Ability::new(vec![CREATURE], vec![Effect::ToLibrary(0, true)]),
                    four(OPPONENT),
                    four(walker),
                    Ability::new(vec![], team),
                ];
                modes(d, modes_);
            },
        ),
        // Offer Immortality's.
        "Serum Visionary" => s(&["When this creature enters, draw a card, then scry 2."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1), Effect::Scry { n: 2 }]);
        }),
        "Ichorspit Basilisk" => s(&["Toxic 1"], |d, _| d.toxic = 1),
        "Burst of Strength" => s(&["Put a +1/+1 counter on target creature and untap it."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, Effect::UntapTarget(0)]);
        }),
        // As Renegade Tactics.
        "Stun" => s(&["Target creature can't block this turn.", "Draw a card."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::CANT_BLOCK }, draw(1)]);
        }),
        "Smashing Spree" => s(&["Target attacking creature gets +3/+3 and gains trample until end of turn."], |d, _| {
            let attacking = Filter { attacking: true, ..CREATURE };
            let effects = vec![Effect::Pump { slot: 0, power: 3, toughness: 3 }, Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }];
            spell(d, vec![attacking], effects);
        }),
        "Lothl\u{f3}rien Lookout" => s(&["Whenever this creature attacks, scry 1."], |d, _| {
            on(d, When::Attacks, vec![], vec![Effect::Scry { n: 1 }]);
        }),
        "Shelob's Ambush" => s(&["Target creature gets +1/+2 and gains deathtouch until end of turn. Create a Food token."], |d, t| {
            let effects = vec![
                Effect::Pump { slot: 0, power: 1, toughness: 2 },
                Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH },
                make(t.food, 1),
            ];
            spell(d, vec![CREATURE], effects);
        }),
        // The two slots can't overlap: yours, then one you don't control.
        "Stew the Coneys" => s(
            &["Target creature you control deals damage equal to its power to target creature you don't control. Create a Food token."],
            |d, t| spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::Bite { from: 0, to: 1 }, make(t.food, 1)]),
        ),
        "Galadriel, Gift-Giver" => s(
            &[
                "Whenever Galadriel enters or attacks, choose one \u{2014}",
                "\u{2022} Put a +1/+1 counter on another target creature.",
                "\u{2022} Create a Food token.",
                "\u{2022} Create a Treasure token.",
            ],
            |d, t| {
                let another = Filter { other: true, ..CREATURE };
                for when in [When::Enters, When::Attacks] {
                    let modes_ = vec![
                        Ability::new(vec![another], vec![Effect::Counters { slot: 0, n: 1 }]),
                        Ability::new(vec![], vec![make(t.food, 1)]),
                        Ability::new(vec![], vec![make(t.treasure, 1)]),
                    ];
                    on_modal(d, when, None, modes_);
                }
            },
        ),
        // "Each player discards": in APNAP order (CR 101.4); it's your upkeep, so you first.
        "Cunning Lethemancer" => s(&["At the beginning of your upkeep, each player discards a card."], |d, _| {
            let effects = vec![Effect::Discard { who: Who::ActivePlayer, n: 1 }, Effect::Discard { who: Who::NonActivePlayers, n: 1 }];
            on(d, When::Upkeep { your_turn_only: true }, vec![], effects);
        }),
        "Tome Scour" => s(&["Target player mills five cards."], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 5 }]);
        }),
        "Mental Note" => s(&["Mill two cards.", "Draw a card."], |d, _| {
            spell(d, vec![], vec![Effect::Mill { who: Who::You, n: 2 }, draw(1)]);
        }),
        // As Fugitive Listener.
        "Nezumi Informant" => s(&["When this creature enters, each opponent discards a card."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 1 }]);
        }),
        "Gulping Scraptrap" => s(&["When this creature enters or dies, proliferate."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Proliferate]);
            on(d, When::Dies, vec![], vec![Effect::Proliferate]);
        }),
        "Moonfolk Puzzlemaker" => s(&["Whenever this creature becomes tapped, scry 1."], |d, _| {
            on(d, When::BecomesTapped, vec![], vec![Effect::Scry { n: 1 }]);
        }),
        "Archive Dragon" => s(&["Ward {2}", "When this creature enters, scry 2."], |d, _| {
            d.ward = ManaCost::parse("{2}");
            on(d, When::Enters, vec![], vec![Effect::Scry { n: 2 }]);
        }),
        "Jeskai Banner" => s(&["{T}: Add {U}, {R}, or {W}.", "{U}{R}{W}, {T}, Sacrifice this artifact: Draw a card."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Blue, Color::Red, Color::White]));
            let n = activated(d, "{U}{R}{W}", true, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Dimir Cluestone" => s(&["{T}: Add {U} or {B}.", "{U}{B}, {T}, Sacrifice this artifact: Draw a card."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Blue, Color::Black]));
            let n = activated(d, "{U}{B}", true, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_self = true;
        }),
        // As Changeling Outcast.
        "Tormented Soul" => s(&["This creature can't block and can't be blocked."], |d, _| {
            static_on(d, Scope::This, false, Keywords::CANT_BLOCK.with(Keywords::UNBLOCKABLE));
        }),
        "Crawling Chorus" => s(
            &["Toxic 1", "When this creature dies, create a 1/1 colorless Phyrexian Mite artifact creature token with toxic 1 and \"This token can't block.\""],
            |d, t| {
                d.toxic = 1;
                on(d, When::Dies, vec![], vec![make(t.phyrexian_mite, 1)]);
            },
        ),
        "Mirran Banesplitter" => s(
            &["When this Equipment enters, attach it to target creature you control.", "Equipped creature gets +2/+0.", "Equip {3}"],
            |d, _| {
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }]);
                attached(d, false, 2, 0, Keywords::NONE);
                equip(d, "{3}");
            },
        ),
        "Moonsnare Specialist" => s(
            &["Ninjutsu {2}{U}", "When this creature enters, return up to one target creature to its owner's hand."],
            |d, _| {
                ninjutsu(d, "{2}{U}");
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![CREATURE], vec![Effect::Bounce(0)]) });
            },
        ),
        "Tibalt, Rakish Instigator" => s(
            &["Your opponents can't gain life.", "\u{2212}2: Create a 1/1 red Devil creature token with \"When this token dies, it deals 1 damage to any target.\""],
            |d, t| {
                d.opponents_cant_gain_life = true;
                loyalty(d, -2, Ability::new(vec![], vec![make(t.grown("devil_1_1_red_dies_damage"), 1)]));
            },
        ),
        // The return as the Dragonstorms'.
        "Trial of Ambition" => s(
            &[
                "When this enchantment enters, target opponent sacrifices a creature of their choice.",
                "When a Cartouche you control enters, return this enchantment to its owner's hand.",
            ],
            |d, _| {
                on(d, When::Enters, vec![OPPONENT], vec![Effect::SacrificeCreatures { who: Who::TargetPlayer(0), n: 1 }]);
                on(d, When::AnotherYouControlEntersWithSubtype("Cartouche"), vec![], vec![Effect::BounceSelf]);
            },
        ),
        "Restart Sequence" => s(&["Freerunning {1}{B}", "Return target creature card from your graveyard to the battlefield."], |d, _| {
            d.mana_ext.freerunning = ManaCost::parse("{1}{B}");
            spell(d, vec![graveyard_cards(true, Controller::You)], vec![Effect::Reanimate(0)]);
        }),
        "Acolyte of Aclazotz" => s(
            &["{T}, Sacrifice another creature or artifact: Each opponent loses 1 life and you gain 1 life."],
            |d, _| {
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                let n = activated(d, "", true, vec![], drain);
                d.activated[n].sacrifice_artifact_or_creature = true;
                d.activated[n].sacrifice_another = true;
            },
        ),
        "Malevolent Awakening" => s(
            &["{1}{B}{B}, Sacrifice a creature: Return target creature card from your graveyard to your hand."],
            |d, _| {
                let n = activated(d, "{1}{B}{B}", false, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]);
                d.activated[n].sacrifice_creature = true;
            },
        ),
        "Tymaret, the Murder King" => s(
            &[
                "{1}{R}, Sacrifice another creature: Tymaret deals 2 damage to target player or planeswalker.",
                "{1}{B}, Sacrifice a creature: Return this card from your graveyard to your hand.",
            ],
            |d, _| {
                let f = Filter { creatures: false, ..Filter::ANY };
                let n = activated(d, "{1}{R}", false, vec![f], vec![damage(2, Recipient::Target(0))]);
                d.activated[n].sacrifice_other_creature = true;
                let n = activated(d, "{1}{B}", false, vec![], vec![Effect::ReturnSelfToHand]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sacrifice_creature = true;
            },
        ),
        "Primal Bellow" => s(&["Target creature gets +1/+1 until end of turn for each Forest you control."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::PumpPerYourSubtype { slot: 0, sub: "Forest" }]);
        }),
        "Core Prowler" => s(&["Infect", "When this creature dies, proliferate."], |d, _| {
            d.infect = true;
            on(d, When::Dies, vec![], vec![Effect::Proliferate]);
        }),
        // Transmute as Perplex's: from hand, as a sorcery, for a card with its mana value (4).
        "Dimir House Guard" => s(&["Sacrifice a creature: Regenerate this creature.", "Transmute {1}{B}{B}"], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::RegenerateSelf]);
            d.activated[n].sacrifice_creature = true;
            let n = activated(d, "{1}{B}{B}", false, vec![], vec![search(SearchFor::ManaValue(4), SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].sorcery = true;
        }),
        "Phyrexian Awakening" => s(&["When this enchantment enters, incubate 4.", "Phyrexians you control have vigilance."], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::LaneLpPa(LpPaEffect::IncubateN { def: t.incubator, n: 4 })]);
            static_on(d, Scope::OtherYourSubtype("Phyrexian"), false, Keywords::VIGILANCE);
        }),
        // As Blanchwood Armor, per land.
        "Crystalline Armor" => s(&["Enchant creature", "Enchanted creature gets +1/+1 for each land you control and has trample."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            attached(d, false, 1, 1, Keywords::TRAMPLE);
            d.statics.last_mut().expect("just added").scale = Some(Scale::PerLandYouControl);
        }),
        "Glimmerlight" => s(
            &["When this Equipment enters, create a 1/1 white Glimmer enchantment creature token.", "Equipped creature gets +1/+1.", "Equip {1}"],
            |d, t| {
                on(d, When::Enters, vec![], vec![make(t.glimmer, 1)]);
                attached(d, false, 1, 1, Keywords::NONE);
                equip(d, "{1}");
            },
        ),
        "Burning-Tree Emissary" => s(&["When this creature enters, add {R}{G}."], |d, _| {
            let mana = vec![Effect::AddMana { color: Color::Red, n: 1 }, Effect::AddMana { color: Color::Green, n: 1 }];
            on(d, When::Enters, vec![], mana);
        }),
        "Flip the Switch" => s(
            &["Counter target spell unless its controller pays {4}. Create a 2/2 black Zombie creature token with decayed."],
            |d, t| spell(d, vec![SPELL], vec![Effect::CounterUnlessPays(0, 4, 4), make(t.zombie_decayed, 1)]),
        ),
        "Wort, Boggart Auntie" => s(
            &["At the beginning of your upkeep, you may return target Goblin card from your graveyard to your hand."],
            |d, _| {
                let goblin = Filter { subtype: Some("Goblin"), ..graveyard_cards(false, Controller::You) };
                may(d, When::Upkeep { your_turn_only: true }, vec![goblin], vec![Effect::Bounce(0)]);
            },
        ),
        "Restless Ridgeline" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {R} or {G}.",
                "{2}{R}{G}: This land becomes a 3/4 red and green Dinosaur creature until end of turn. It's still a land.",
                "Whenever this land attacks, another target attacking creature gets +2/+0 until end of turn. Untap that creature.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Red, Color::Green]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 3,
                    toughness: 4,
                    subtypes: &["Dinosaur"],
                    keywords: Keywords::NONE,
                    colors: Some([false, false, false, true, true]),
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{2}{R}{G}", false, vec![], vec![animate]);
                let other = Filter { other: true, attacking: true, ..CREATURE };
                let effects = vec![Effect::Pump { slot: 0, power: 2, toughness: 0 }, Effect::UntapTarget(0)];
                on(d, When::Attacks, vec![other], effects);
            },
        ),
        "Reaper King" => s(
            &["Other Scarecrow creatures you control get +1/+1.", "Whenever another Scarecrow you control enters, destroy target permanent."],
            |d, _| {
                lord(d, "Scarecrow");
                on(d, When::AnotherYouControlEntersWithSubtype("Scarecrow"), vec![PERMANENT], vec![Effect::Destroy(0)]);
            },
        ),
        // The mass effects as Inundate's (w4_c_mass).
        "Filter Out" => s(&["Return all noncreature, nonland permanents to their owners' hands."], |d, _| {
            let tests = &[MassTest::OneOf(&[Kind::Permanent]), MassTest::NoneOf(&[Kind::Creature, Kind::Land])];
            spell(d, vec![], vec![Effect::LaneW4cMass(Mass::All { who: MassWho::Everyone, tests, acts: &[Act::ReturnToHand] })]);
        }),
        "Boil" => s(&["Destroy all Islands."], |d, _| {
            let tests = &[MassTest::OneOf(&[Kind::Subtype("Island")])];
            spell(d, vec![], vec![Effect::LaneW4cMass(Mass::All { who: MassWho::Everyone, tests, acts: &[Act::Destroy] })]);
        }),
        "Displacement Wave" => s(&["Return all nonland permanents with mana value X or less to their owners' hands."], |d, _| {
            let tests = &[
                MassTest::OneOf(&[Kind::Permanent]),
                MassTest::NoneOf(&[Kind::Land]),
                MassTest::ManaValue(Cmp::AtMost, Num::XPlus(0)),
            ];
            spell(d, vec![], vec![Effect::LaneW4cMass(Mass::All { who: MassWho::Everyone, tests, acts: &[Act::ReturnToHand] })]);
        }),
        "Meltdown" => s(&["Destroy each artifact with mana value X or less."], |d, _| {
            let tests = &[MassTest::OneOf(&[Kind::Artifact]), MassTest::ManaValue(Cmp::AtMost, Num::XPlus(0))];
            spell(d, vec![], vec![Effect::LaneW4cMass(Mass::All { who: MassWho::Everyone, tests, acts: &[Act::Destroy] })]);
        }),
        // As Claim the Firstborn, then the loot.
        "Vengeful Possession" => s(
            &["Gain control of target creature until end of turn. Untap it. It gains haste until end of turn. You may discard a card. If you do, draw a card."],
            |d, _| {
                let effects = vec![
                    Effect::GainControlUntilEot(0),
                    Effect::UntapTarget(0),
                    Effect::Grant { slot: 0, keywords: Keywords::HASTE },
                    Effect::MayDiscardToDraw,
                ];
                spell(d, vec![CREATURE], effects);
            },
        ),
        _ => None,
    }
}

pub const W5_P_SCRIPTED: &[&str] = &[
    "Lightning Helix",
    "Glimpse the Unthinkable",
    "Take Vengeance",
    "Ardent Elementalist",
    "Filigree Familiar",
    "Corpse Dance",
    "Treasured Find",
    "Wylie Duke, Atiin Hero",
    "Titanic Ultimatum",
    "Adeliz, the Cinder Wind",
    "Precinct Captain",
    "Winds of Rebuke",
    "Splinter, Aging Champion",
    "High Noon",
    "Dragon Egg",
    "Benalish Marshal",
    "Relic Barrier",
    "Ghoulcaller's Bell",
    "Intrepid Hero",
    "Clattering Augur",
    "Lore Broker",
    "Goggles of Night",
    "Restless Vents",
    "Hagra Constrictor",
    "Shrine Steward",
    "Captain America, Unbowed",
    "Kessig Malcontents",
    "Ghost-Lit Redeemer",
    "Assault Strobe",
    "Roast",
    "Bloodlust Inciter",
    "Will-o'-the-Wisp",
    "Noose Constrictor",
    "Seedcradle Witch",
    "Acrobatic Leap",
    "Thwart the Enemy",
    "Firemane Avenger",
    "Destructive Tampering",
    "Jeskai Charm",
    "Serum Visionary",
    "Ichorspit Basilisk",
    "Burst of Strength",
    "Stun",
    "Smashing Spree",
    "Lothlórien Lookout",
    "Shelob's Ambush",
    "Stew the Coneys",
    "Galadriel, Gift-Giver",
    "Cunning Lethemancer",
    "Tome Scour",
    "Mental Note",
    "Nezumi Informant",
    "Gulping Scraptrap",
    "Moonfolk Puzzlemaker",
    "Archive Dragon",
    "Jeskai Banner",
    "Dimir Cluestone",
    "Tormented Soul",
    "Crawling Chorus",
    "Mirran Banesplitter",
    "Moonsnare Specialist",
    "Tibalt, Rakish Instigator",
    "Trial of Ambition",
    "Restart Sequence",
    "Acolyte of Aclazotz",
    "Malevolent Awakening",
    "Tymaret, the Murder King",
    "Primal Bellow",
    "Core Prowler",
    "Dimir House Guard",
    "Phyrexian Awakening",
    "Crystalline Armor",
    "Glimmerlight",
    "Burning-Tree Emissary",
    "Flip the Switch",
    "Wort, Boggart Auntie",
    "Restless Ridgeline",
    "Reaper King",
    "Filter Out",
    "Boil",
    "Displacement Wave",
    "Meltdown",
    "Vengeful Possession",
];
