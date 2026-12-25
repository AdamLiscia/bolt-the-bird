//! Cards push 5, lane A: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_a.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBCond, W3cBEffect};
use bolt_core::effect::{W3cObjs, W3cRider, W3cTokens};
use bolt_core::game::w3c_c::{w3c_also, w3c_set_pt};
use bolt_core::W4cMassAct as Act;
use bolt_core::W4cMassEffect as Mass;
use bolt_core::W4cMassKind::{Color as OfColor, Creature};
use bolt_core::W4cMassTest::{NoneOf, OneOf};
use bolt_core::W4cMassWho::Everyone;
use bolt_core::{GrowPdEffect, LpCEffect};

/// "If `c`, `then`. Otherwise, `otherwise`." (as lane w3_c_b's `when`).
fn when(c: W3cBCond, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(c)),
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

/// A Class level ability (CR 716), gained as a sorcery.
fn level(d: &mut CardDef, cost: &str, n: u8) {
    let i = activated(d, cost, false, vec![], vec![Effect::ClassLevelUp(n)]);
    d.activated[i].sorcery = true;
    d.activated[i].level_up_to = n;
}

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Contemplation" => s(&["Whenever you cast a spell, you gain 1 life."], |d, _| {
            on(d, When::YouCast, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
        }),
        // As Undermine: the controller is read before the spell leaves the stack.
        "Didn't Say Please" => s(&["Counter target spell. Its controller mills three cards."], |d, _| {
            let mill = Effect::Mill { who: Who::ControllerOf(0), n: 3 };
            spell(d, vec![SPELL], vec![mill, Effect::Counter(0)]);
        }),
        "Icy Manipulator" => s(&["{1}, {T}: Tap target artifact, creature, or land."], |d, _| {
            let f = Filter { artifacts: true, lands: true, ..CREATURE };
            activated(d, "{1}", true, vec![f], vec![Effect::Tap(0)]);
        }),
        // As w4_c_mass's sweeps.
        "Inundate" => s(&["Return all nonblue creatures to their owners' hands."], |d, _| {
            let tests = &[OneOf(&[Creature]), NoneOf(&[OfColor(1)])];
            let bounce = Effect::LaneW4cMass(Mass::All { who: Everyone, tests, acts: &[Act::ReturnToHand] });
            spell(d, vec![], vec![bounce]);
        }),
        "Champion of the Parish" => s(
            &["Whenever another Human you control enters, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::AnotherYouControlEntersWithSubtype("Human"), vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Tidespout Tyrant" => s(&["Whenever you cast a spell, return target permanent to its owner's hand."], |d, _| {
            on(d, When::YouCast, vec![PERMANENT], vec![Effect::Bounce(0)]);
        }),
        "Union of the Third Path" => s(
            &["Draw a card, then you gain life equal to the number of cards in your hand."],
            |d, _| spell(d, vec![], vec![draw(1), Effect::GainLifePerCardInHand]),
        ),
        "Dream Trawler" => s(
            &[
                "Whenever you draw a card, this creature gets +1/+0 until end of turn.",
                "Whenever this creature attacks, draw a card.",
                "Discard a card: This creature gains hexproof until end of turn. Tap it.",
            ],
            |d, _| {
                on(d, When::YouDraw, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
                on(d, When::Attacks, vec![], vec![draw(1)]);
                let n = activated(d, "", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::HEXPROOF }, Effect::TapSelf]);
                d.activated[n].discard_any_card = true;
            },
        ),
        "Moment's Peace" => s(&["Prevent all combat damage that would be dealt this turn.", "Flashback {2}{G}"], |d, _| {
            d.flashback = ManaCost::parse("{2}{G}");
            spell(d, vec![], vec![Effect::PreventAllCombatDamageThisTurn]);
        }),
        "Cadaver Imp" => s(
            &["When this creature enters, you may return target creature card from your graveyard to your hand."],
            |d, _| may(d, When::Enters, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]),
        ),
        "Promising Vein" => s(
            &["{T}: Add {C}.", "{1}, {T}, Sacrifice this land: Search your library for a basic land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let n = activated(d, "{1}", true, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Reiterate" => s(
            &["Buyback {3}", "Copy target instant or sorcery spell. You may choose new targets for the copy."],
            |d, _| {
                d.kicker = ManaCost::parse("{3}");
                d.zones.buyback_mana = true;
                let spell_is = Filter { spell_instant_or_sorcery: true, ..SPELL };
                spell(d, vec![spell_is], vec![Effect::CopyTargetSpell(0)]);
            },
        ),
        "Hunter's Talent" => s(
            &[
                "When this Class enters, target creature you control deals damage equal to its power to target creature you don't control.",
                "{1}{G}: Level 2",
                "Whenever you attack, target attacking creature gets +1/+0 and gains trample until end of turn.",
                "{3}{G}: Level 3",
                "At the beginning of your end step, if you control a creature with power 4 or greater, draw a card.",
            ],
            |d, _| {
                let theirs = Filter { controller: Controller::Opponent, ..CREATURE };
                on(d, When::Enters, vec![YOUR_CREATURE, theirs], vec![Effect::Bite { from: 0, to: 1 }]);
                level(d, "{1}{G}", 2);
                let attacking = Filter { attacking: true, ..CREATURE };
                let pump = vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }, Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }];
                conditional(d, When::YouAttack, Condition::ClassLevelAtLeast(2), vec![attacking], pump);
                level(d, "{3}{G}", 3);
                let both = Condition::Both(Box::new(Condition::ClassLevelAtLeast(3)), Box::new(Condition::ControlPowerAtLeast(4)));
                conditional(d, When::EndStep { your_turn_only: true }, both, vec![], vec![draw(1)]);
            },
        ),
        "Gravelighter" => s(
            &["When this creature enters, draw a card if a creature died this turn. Otherwise, each player sacrifices a creature of their choice."],
            |d, _| {
                let died = W3cBCond::Holds(Condition::CreatureDiedThisTurn);
                let edict = Effect::GrowPd(GrowPdEffect::EachPlayerSacrificesCreatureTogether);
                on(d, When::Enters, vec![], vec![when(died, vec![draw(1)], vec![edict])]);
            },
        ),
        "Dark Tutelage" => s(
            &["At the beginning of your upkeep, reveal the top card of your library and put that card into your hand. You lose life equal to its mana value."],
            |d, _| on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::RevealTopToHandLoseManaValue]),
        ),
        "Permission Denied" => s(
            &["Counter target noncreature spell. Your opponents can't cast noncreature spells this turn."],
            |d, _| {
                let noncreature = Filter { spell_creature: Some(false), ..SPELL };
                let lock = Effect::LaneLpC(LpCEffect::OpponentsCantCastNoncreatureThisTurn);
                spell(d, vec![noncreature], vec![Effect::Counter(0), lock]);
            },
        ),
        "Forerunner of the Legion" => s(
            &[
                "When this creature enters, you may search your library for a Vampire card, reveal it, then shuffle and put that card on top.",
                "Whenever another Vampire you control enters, target creature gets +1/+1 until end of turn.",
            ],
            |d, _| {
                may(d, When::Enters, vec![], vec![search(SearchFor::Subtype("Vampire"), SearchTo::Top)]);
                let pump = Effect::Pump { slot: 0, power: 1, toughness: 1 };
                on(d, When::AnotherYouControlEntersWithSubtype("Vampire"), vec![CREATURE], vec![pump]);
            },
        ),
        // As Moon Girl and Devil Dinosaur: already an Elf, so the added subtype changes nothing.
        "Mirkwood Meditator" => s(
            &["Landfall — Whenever a land you control enters, you may have this creature's base power and toughness become 4/2 until end of turn."],
            |d, _| {
                let big = Effect::BecomeCreatureUntilEot { power: 4, toughness: 2, subtype: "Elf", keywords: Keywords::NONE };
                may(d, When::LandYouControlEnters, vec![], vec![big]);
            },
        ),
        "Chalice of Life // Chalice of Death" => s(
            &[
                "{T}: You gain 1 life. Then if you have at least 10 life more than your starting life total, transform this artifact.",
                "Back: {T}: Target player loses 5 life.",
            ],
            |d, _| {
                let ten = W3cBCond::Holds(Condition::LifeAtLeastStartingPlus(10));
                let effects = vec![Effect::GainLife { who: Who::You, n: 1 }, when(ten, vec![Effect::TransformSelf], vec![])];
                activated(d, "", true, vec![], effects);
                let b = d.back.as_mut().expect("Chalice of Death");
                activated(b, "", true, vec![Filter::PLAYER], vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 5 }]);
            },
        ),
        "Song of Creation" => s(
            &[
                "You may play an additional land on each of your turns.",
                "Whenever you cast a spell, draw two cards.",
                "At the beginning of your end step, discard your hand.",
            ],
            |d, _| {
                d.extra_land_drops = 1;
                on(d, When::YouCast, vec![], vec![draw(2)]);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![Effect::YouDiscardHand]);
            },
        ),
        "Burn Down the House" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Burn Down the House deals 5 damage to each creature and each planeswalker.",
                "\u{2022} Create three 1/1 red Devil creature tokens with \"When this token dies, it deals 1 damage to any target.\" They gain haste until end of turn.",
            ],
            |d, t| {
                let devils = Effect::LaneLpPa(bolt_core::LpPaEffect::TokensWithHasteEot { def: t.grown("devil_1_1_red_dies_damage"), n: 3 });
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![damage(5, Recipient::EachCreatureAndPlaneswalker)]),
                        Ability::new(vec![], vec![devils]),
                    ],
                );
            },
        ),
        // As Roil Elemental.
        "Dragonlord Silumgar // Dragonlord Silumgar" => s(
            &["When Dragonlord Silumgar enters, gain control of target creature or planeswalker for as long as you control Dragonlord Silumgar."],
            |d, _| on(d, When::Enters, vec![CREATURE_OR_PLANESWALKER], vec![Effect::GainControlWhileSource(0)]),
        ),
        // The tap cost as Glare of Subdual's (the player picks the creature).
        "Aura of Dominion" => s(&["Enchant creature", "{1}, Tap an untapped creature you control: Untap enchanted creature."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            let n = activated(d, "{1}", false, vec![], vec![Effect::UntapAttached]);
            d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
        }),
        // As Pact of Negation.
        "Slaughter Pact" => s(
            &["Destroy target nonblack creature.", "At the beginning of your next upkeep, pay {2}{B}. If you don't, you lose the game."],
            |d, _| {
                let trigger = d.triggers.len();
                let nonblack = Filter { not_color: Some(2), ..CREATURE };
                spell(d, vec![nonblack], vec![Effect::Destroy(0), Effect::DelayedAtYourNextUpkeep { trigger }]);
                on(d, When::Never, vec![], vec![Effect::PayOrLoseGame(ManaCost::parse("{2}{B}").expect("a mana cost"))]);
            },
        ),
        "Primordial Gnawer" => s(&["When this creature dies, discover 3."], |d, _| {
            on(d, When::Dies, vec![], vec![Effect::Discover(3)]);
        }),
        "Ulvenwald Oddity // Ulvenwald Behemoth" => s(
            &["{5}{G}{G}: Transform this creature.", "Back: Other creatures you control get +1/+1 and have trample and haste."],
            |d, _| {
                activated(d, "{5}{G}{G}", false, vec![], vec![Effect::TransformSelf]);
                let b = d.back.as_mut().expect("Ulvenwald Behemoth");
                static_on(b, Scope::OtherYourCreatures, false, Keywords::TRAMPLE.with(Keywords::HASTE));
                let st = b.statics.last_mut().expect("just added");
                st.power = 1;
                st.toughness = 1;
            },
        ),
        // The −7 as Venser's "creatures can't be blocked this turn": loyalty abilities are only
        // activated on your own turn, when only your creatures attack.
        "Jace, Arcane Strategist" => s(
            &[
                "Whenever you draw your second card each turn, put a +1/+1 counter on target creature you control.",
                "+1: Draw a card.",
                "\u{2212}7: Creatures you control can't be blocked this turn.",
            ],
            |d, _| {
                on(d, When::YouDrawSecond, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                loyalty(d, 1, Ability::new(vec![], vec![draw(1)]));
                loyalty(d, -7, Ability::new(vec![], vec![Effect::CreaturesUnblockableThisTurn]));
            },
        ),
        // A copy "except" as Face Yourself's (w3_c_c).
        "Heat Shimmer" => s(
            &["Create a token that's a copy of target creature, except it has haste and \"At the beginning of the end step, exile this token.\""],
            |d, _| {
                let copy = W3cTokens {
                    rider: Some(W3cRider(|c| {
                        c.keywords = c.keywords.with(Keywords::HASTE);
                        on(c, When::EndStep { your_turn_only: false }, vec![], vec![Effect::LaneLpW(bolt_core::LpWEffect::ExileSource)]);
                    })),
                    ..W3cTokens::of(W3cObjs::Slot(0))
                };
                spell(d, vec![CREATURE], vec![copy.effect()]);
            },
        ),
        "Urza, Prince of Kroog" => s(
            &[
                "Artifact creatures you control get +2/+2.",
                "{6}: Create a token that's a copy of target artifact you control, except it's a 1/1 Soldier creature in addition to its other types.",
            ],
            |d, _| {
                static_on(d, Scope::YourArtifactCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 2;
                st.toughness = 2;
                let copy = W3cTokens {
                    rider: Some(W3cRider(|c| {
                        c.types.creature = true;
                        w3c_also(c, &["Soldier"]);
                        w3c_set_pt(c, 1, 1);
                    })),
                    ..W3cTokens::of(W3cObjs::Slot(0))
                };
                let yours = Filter { controller: Controller::You, ..ARTIFACT };
                activated(d, "{6}", false, vec![yours], vec![copy.effect()]);
            },
        ),
        _ => None,
    }
}

pub const W5_A_SCRIPTED: &[&str] = &[
    "Contemplation",
    "Didn't Say Please",
    "Icy Manipulator",
    "Inundate",
    "Champion of the Parish",
    "Tidespout Tyrant",
    "Union of the Third Path",
    "Dream Trawler",
    "Moment's Peace",
    "Cadaver Imp",
    "Promising Vein",
    "Reiterate",
    "Hunter's Talent",
    "Gravelighter",
    "Dark Tutelage",
    "Permission Denied",
    "Forerunner of the Legion",
    "Mirkwood Meditator",
    "Chalice of Life // Chalice of Death",
    "Song of Creation",
    "Burn Down the House",
    "Dragonlord Silumgar // Dragonlord Silumgar",
    "Aura of Dominion",
    "Slaughter Pact",
    "Primordial Gnawer",
    "Ulvenwald Oddity // Ulvenwald Behemoth",
    "Jace, Arcane Strategist",
    "Heat Shimmer",
    "Urza, Prince of Kroog",
];
