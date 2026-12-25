//! Cards push 5, lane N: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_n.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAMana as Mana, W3cAOn as On, W3cAStat as Stat, W3cATo as To,
    W3cAWhat as What, W3cAWho as W,
};
use bolt_core::W4cMassAct as Act;
use bolt_core::W4cMassEffect as Mass;
use bolt_core::W4cMassKind as Kind;
use bolt_core::W4cMassTest::{NoneOf, NotSource, OneOf};
use bolt_core::W4cMassWho::Everyone;
use bolt_core::{LpBEffect, LpClEffect, LpPaEffect, LpPdEffect, LpUEffect, LpWEffect};
use bolt_core::{W3cEEffect, W3cEN, W3cEPlay, W3cEUntil, W3cEWho};

/// Counts and effects of lane w3_c_a (game/w3c_a.rs).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

fn mana(n: N, kind: Mana) -> Effect {
    W3cAEffect::Mana(n, kind).effect()
}

fn a(e: W3cAEffect) -> Effect {
    e.effect()
}

/// A static scaled by a count (as w3_c_a's `per`).
fn per(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, n: N) {
    static_on(d, scope, false, Keywords::NONE);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.toughness, s.scale) = (power, toughness, Some(n.scale()));
}

/// "Ninjutsu {cost}", as pre_sb's.
fn ninjutsu(d: &mut CardDef, cost: &str) {
    let n = activated(
        d,
        cost,
        false,
        vec![],
        vec![Effect::LaneLpCl(LpClEffect::Ninjutsu)],
    );
    d.activated[n].lpcl_ninjutsu = true;
}

/// "target permanent": any permanent, lands included.
const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

/// "Reconfigure [cost]" (CR 702.151), as pg_p3_reconfig's.
fn reconfigure(d: &mut CardDef, cost: &str) {
    d.lp_pa.reconfigure = true;
    let another = Filter {
        other: true,
        ..YOUR_CREATURE
    };
    let n = activated(
        d,
        cost,
        false,
        vec![another],
        vec![Effect::LaneLpPa(LpPaEffect::ReconfigureAttach(0))],
    );
    d.activated[n].sorcery = true;
    let n = activated(
        d,
        cost,
        false,
        vec![],
        vec![Effect::LaneLpPa(LpPaEffect::ReconfigureUnattach)],
    );
    d.activated[n].sorcery = true;
    d.activated[n].lpa_only_if = Some(Condition::LpPaSourceAttachedToCreature);
}

/// Madness (CR 702.35), as lane lp_v's.
fn madness(d: &mut CardDef, cost: &str) {
    d.mana_ext.madness = Some(ManaCost::parse(cost).expect("cost"));
    on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
}

const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

/// Extort (CR 702.101), as lane lp_v's: each opponent loses 1 and you gain the total.
fn extort(d: &mut CardDef) {
    let pay = Effect::MayPay(ManaCost::parse("{W/B}").expect("cost"));
    let drain = vec![
        pay,
        Effect::MpPb(bolt_core::MpPbEffect::ExtortDrain),
        Effect::LoseLife {
            who: Who::EachOpponent,
            n: 1,
        },
        Effect::GainLife { who: Who::You, n: 1 },
    ];
    on(d, When::YouCast, vec![], drain);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Sakura-Tribe Scout.
        "Llanowar Scout" => s(&["{T}: You may put a land card from your hand onto the battlefield."], |d, _| {
            activated(d, "", true, vec![], vec![Effect::MayPutLandFromHand]);
        }),
        "Ironpaw Aspirant" => s(&["When this creature enters, put a +1/+1 counter on target creature."], |d, _| {
            on(d, When::Enters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
        }),
        "Rendclaw Trow" => s(&["Wither", "Persist"], |d, _| {
            d.lp_r.wither = true;
            on(d, When::Dies, vec![], vec![Effect::Persist]);
        }),
        // As Displace, plus the draw.
        "Illusionist's Stratagem" => s(
            &[
                "Exile up to two target creatures you control, then return those cards to the battlefield under their owner's control.",
                "Draw a card.",
            ],
            |d, _| {
                let blink = vec![Effect::BlinkSlot(0), Effect::BlinkSlot(1), draw(1)];
                d.spell = Some(up_to(vec![YOUR_CREATURE, YOUR_CREATURE], blink));
            },
        ),
        "Light of Hope" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} You gain 4 life.",
                "\u{2022} Destroy target enchantment.",
                "\u{2022} Put a +1/+1 counter on target creature.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 4 }]),
                        Ability::new(vec![ENCHANTMENT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]),
                    ],
                );
            },
        ),
        "Dragon Hatchling" => s(&["{R}: This creature gets +1/+0 until end of turn."], |d, _| {
            activated(d, "{R}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
        }),
        // As Spectral Denial.
        "Clash of Wills" => s(&["Counter target spell unless its controller pays {X}."], |d, _| {
            spell(d, vec![SPELL], vec![Effect::CounterUnlessPaysX(0)]);
        }),
        "Cloudkin Seer" => s(&["When this creature enters, draw a card."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1)]);
        }),
        "Fear of Surveillance" => s(&["Whenever this creature attacks, surveil 1."], |d, _| {
            on(d, When::Attacks, vec![], vec![Effect::Surveil { n: 1 }]);
        }),
        "Basilica Guards" => s(&["Extort"], |d, _| extort(d)),
        // As Lush Oasis.
        "Soured Springs" => s(
            &[
                "This land enters tapped.",
                "When this land enters, it deals 1 damage to target opponent.",
                "{T}: Add {U} or {B}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                on(d, When::Enters, vec![opp], vec![damage(1, Recipient::Target(0))]);
                d.mana = Some(ManaSource::of(&[Color::Blue, Color::Black]));
            },
        ),
        // The untap trigger as Grinding Station's (anyone's artifact).
        "Battered Golem" => s(
            &[
                "This creature doesn't untap during your untap step.",
                "Whenever an artifact enters, you may untap this creature.",
            ],
            |d, _| {
                d.doesnt_untap = true;
                d.gr_pd.artifact_enters_trigger = Some(d.triggers.len() as u8);
                may(d, When::Never, vec![], vec![Effect::UntapSelf]);
            },
        ),
        // As Sandbender Scavengers.
        "Bloodbriar" => s(&["Whenever you sacrifice another permanent, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::YouSacrifice, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        "Gurmag Angler" => s(&["Delve"], |d, _| {
            d.mana_ext.delve = true;
        }),
        "Highland Weald" => s(&["This land enters tapped.", "{T}: Add {R} or {G}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Red, Color::Green]));
        }),
        // As Viridian Emissary, optional.
        "Primal Druid" => s(
            &["When this creature dies, you may search your library for a basic land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| may(d, When::Dies, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]),
        ),
        "Warden of Geometries" => s(&["{T}: Add {C}."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
        }),
        "Demon of Catastrophes" => s(&["As an additional cost to cast this spell, sacrifice a creature."], |d, _| {
            d.extra_cost = Some(ExtraCost::SacrificeCreature);
        }),
        // As Ebon Stronghold's sacrifice ability.
        "Basal Thrull" => s(&["{T}, Sacrifice this creature: Add {B}{B}."], |d, _| {
            let n = activated(d, "", true, vec![], vec![Effect::AddMana { color: Color::Black, n: 2 }]);
            d.activated[n].sacrifice_self = true;
        }),
        // Yours and not yours: the two slots can't overlap.
        "Prizefight" => s(
            &["Target creature you control fights target creature you don't control.", "Create a Treasure token."],
            |d, t| {
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::FightBetween { a: 0, b: 1 }, treasure]);
            },
        ),
        // As Deadly Dispute's cost and Static Snare's exile.
        "Dusk Rose Reliquary" => s(
            &[
                "As an additional cost to cast this spell, sacrifice an artifact or creature.",
                "Ward {2}",
                "When this artifact enters, exile target artifact or creature an opponent controls until this artifact leaves the battlefield.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeArtifactOrCreature);
                d.ward = ManaCost::parse("{2}");
                let f = Filter { artifacts: true, ..OPP_CREATURE };
                on(d, When::Enters, vec![f], vec![Effect::ExileUntilSourceLeaves(0)]);
            },
        ),
        "Prey Upon" => s(&["Target creature you control fights target creature you don't control."], |d, _| {
            spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::FightBetween { a: 0, b: 1 }]);
        }),
        "Territorial Scythecat" => s(
            &["Landfall \u{2014} Whenever a land you control enters, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::LandYouControlEnters, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        // As Into the Roil.
        "Blink of an Eye" => s(
            &["Kicker {1}{U}", "Return target nonland permanent to its owner's hand. If this spell was kicked, draw a card."],
            |d, _| {
                d.kicker = ManaCost::parse("{1}{U}");
                let nonland = Filter { controller: Controller::Any, ..OPP_NONLAND };
                let mut a = Ability::new(vec![nonland], vec![Effect::Bounce(0), Effect::StopUnlessCondition, draw(1)]);
                a.condition = Some(Condition::Kicked);
                d.spell = Some(a);
            },
        ),
        // As Compassionate Healer.
        "Samite Herbalist" => s(&["Whenever this creature becomes tapped, you gain 1 life and scry 1."], |d, _| {
            let effects = vec![Effect::GainLife { who: Who::You, n: 1 }, Effect::Scry { n: 1 }];
            on(d, When::BecomesTapped, vec![], effects);
        }),
        "Witching Well" => s(
            &["When this artifact enters, scry 2.", "{3}{U}, Sacrifice this artifact: Draw two cards."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Scry { n: 2 }]);
                let n = activated(d, "{3}{U}", false, vec![], vec![draw(2)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Spectacle as Light Up the Stage's.
        "Skewer the Critics" => s(&["Spectacle {R}", "Skewer the Critics deals 3 damage to any target."], |d, _| {
            spell(d, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]);
            d.alt_cost = Some((ManaCost::parse("{R}").expect("cost"), 0));
            d.mana_ext.spectacle = true;
        }),
        "Scythe Leopard" => s(
            &["Landfall \u{2014} Whenever a land you control enters, this creature gets +1/+1 until end of turn."],
            |d, _| on(d, When::LandYouControlEnters, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]),
        ),
        "Serra's Blessing" => s(&["Creatures you control have vigilance."], |d, _| {
            static_on(d, Scope::YourCreatures, false, Keywords::VIGILANCE);
        }),
        // Transmute as Perplex's.
        "Dimir Infiltrator" => s(&["This creature can't be blocked.", "Transmute {1}{U}{B}"], |d, _| {
            static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
            let n = activated(d, "{1}{U}{B}", false, vec![], vec![search(SearchFor::ManaValue(2), SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].sorcery = true;
        }),
        "Ministrant of Obligation" => s(&["Afterlife 2"], |d, t| {
            on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit_wb, n: 2 }]);
        }),
        "Dragonlair Spider" => s(&["Whenever an opponent casts a spell, create a 1/1 green Insect creature token."], |d, t| {
            on(d, When::OpponentCasts, vec![], vec![Effect::CreateToken { who: Who::You, def: t.insect_green, n: 1 }]);
        }),
        // An enchantment: "another" leaves nothing out.
        "Golgari Germination" => s(
            &["Whenever a nontoken creature you control dies, create a 1/1 green Saproling creature token."],
            |d, t| {
                let token = Effect::CreateToken { who: Who::You, def: t.saproling, n: 1 };
                on(d, When::AnotherNontokenCreatureYouControlDies, vec![], vec![token]);
            },
        ),
        "Trostani, Three Whispers" => s(
            &[
                "{1}{G}: Target creature gains deathtouch until end of turn.",
                "{G/W}: Target creature gains vigilance until end of turn.",
                "{2}{W}: Target creature gains double strike until end of turn.",
            ],
            |d, _| {
                activated(d, "{1}{G}", false, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH }]);
                activated(d, "{G/W}", false, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::VIGILANCE }]);
                activated(d, "{2}{W}", false, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE }]);
            },
        ),
        // The extra land drop first: an explored land card ends the resolution (game.rs `Explore`).
        "Enter the Unknown" => s(
            &["Target creature you control explores.", "You may play an additional land this turn."],
            |d, _| spell(d, vec![YOUR_CREATURE], vec![Effect::ExtraLandThisTurn, Effect::Explore(0)]),
        ),
        // As Up the Beanstalk's cast trigger.
        "Thunderous Snapper" => s(&["Whenever you cast a spell with mana value 5 or greater, draw a card."], |d, _| {
            on(d, When::LpPbYouCastMvAtLeast(5), vec![], vec![draw(1)]);
        }),
        // Anyone's artifact, as Grinding Station's trigger.
        "Leonin Elder" => s(&["Whenever an artifact enters, you may gain 1 life."], |d, _| {
            d.gr_pd.artifact_enters_trigger = Some(d.triggers.len() as u8);
            may(d, When::Never, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
        }),
        // Cap: the Swamp trigger as the Gate cards' (nontoken Swamps only).
        "Staff of the Death Magus" => s(&["Whenever you cast a black spell or a Swamp you control enters, you gain 1 life."], |d, _| {
            on(d, When::YouCastColor(2), vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            on(d, When::AnotherNontokenPermanentYouControlEntersWithSubtype("Swamp"), vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
        }),
        "Plundering Barbarian" => s(
            &[
                "When this creature enters, choose one \u{2014}",
                "\u{2022} Smash the Chest \u{2014} Destroy target artifact.",
                "\u{2022} Pry It Open \u{2014} Create a Treasure token.",
            ],
            |d, t| {
                on_modal(
                    d,
                    When::Enters,
                    None,
                    vec![
                        Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]),
                    ],
                );
            },
        ),
        // Reconfigure as Komainu Battle Armor's.
        "Rabbit Battery" => s(&["Equipped creature gets +1/+1 and has haste.", "Reconfigure {R}"], |d, _| {
            attached(d, false, 1, 1, Keywords::HASTE);
            reconfigure(d, "{R}");
        }),
        // As Academy Ruins.
        "Haunted Crossroads" => s(&["{B}: Put target creature card from your graveyard on top of your library."], |d, _| {
            activated(d, "{B}", false, vec![graveyard_cards(true, Controller::You)], vec![Effect::ToLibrary(0, true)]);
        }),
        "Board the Weatherlight" => s(
            &["Look at the top five cards of your library. You may reveal a historic card from among them and put it into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let look = Effect::LookAtTop { n: 5, pick: Pick::LpPbHistoric, chosen_to: LookTo::Hand, rest_to: LookRest::BottomRandom };
                spell(d, vec![], vec![look]);
            },
        ),
        "Denethor, Ruling Steward" => s(
            &[
                "At the beginning of your end step, if a creature died under your control this turn, create a 1/1 white Human Soldier creature token.",
                "{2}, Sacrifice another creature: Each opponent loses 1 life and you gain 1 life.",
            ],
            |d, t| {
                let token = Effect::CreateToken { who: Who::You, def: t.human_soldier, n: 1 };
                let died = Condition::CreatureDiedUnderYourControlThisTurn;
                conditional(d, When::EndStep { your_turn_only: true }, died, vec![], vec![token]);
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                let n = activated(d, "{2}", false, vec![], drain);
                d.activated[n].sacrifice_other_creature = true;
            },
        ),
        // The enters exile as Mardu Siegebreaker's, any controller's non-Fox.
        "Werefox Bodyguard" => s(
            &[
                "When this creature enters, exile up to one other target non-Fox creature until this creature leaves the battlefield.",
                "{1}{W}, Sacrifice this creature: You gain 2 life.",
            ],
            |d, _| {
                let other = Filter { other: true, not_subtype: Some("Fox"), ..CREATURE };
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![other], vec![Effect::ExileUntilSourceLeaves(0)]) });
                let n = activated(d, "{1}{W}", false, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Court Street Denizen" => s(
            &["Whenever another white creature you control enters, tap target creature an opponent controls."],
            |d, _| on(d, When::AnotherCreatureYouControlEntersWithColor(0), vec![OPP_CREATURE], vec![Effect::Tap(0)]),
        ),
        // The bounce as w4_c_mass's sweeps; unearth as Anathemancer's.
        "Kederekt Leviathan" => s(
            &["When this creature enters, return all other nonland permanents to their owners' hands.", "Unearth {6}{U}"],
            |d, _| {
                let tests = &[OneOf(&[Kind::Permanent]), NoneOf(&[Kind::Land]), NotSource];
                let bounce = Effect::LaneW4cMass(Mass::All { who: Everyone, tests, acts: &[Act::ReturnToHand] });
                on(d, When::Enters, vec![], vec![bounce]);
                let n = activated(d, "{6}{U}", false, vec![], vec![Effect::Unearth]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Captain's Call" => s(&["Create three 1/1 white Soldier creature tokens."], |d, t| {
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.soldier, n: 3 }]);
        }),
        "Augury Owl" => s(&["When this creature enters, scry 3."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Scry { n: 3 }]);
        }),
        "Omen of the Sea" => s(
            &["When this enchantment enters, scry 2, then draw a card.", "{2}{U}, Sacrifice this enchantment: Scry 2."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Scry { n: 2 }, draw(1)]);
                let n = activated(d, "{2}{U}", false, vec![], vec![Effect::Scry { n: 2 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Ulcerate" => s(&["Target creature gets -3/-3 until end of turn. You lose 3 life."], |d, _| {
            let effects = vec![Effect::Pump { slot: 0, power: -3, toughness: -3 }, Effect::LoseLife { who: Who::You, n: 3 }];
            spell(d, vec![CREATURE], effects);
        }),
        // As Spectral Denial, then the scry.
        "Condescend" => s(&["Counter target spell unless its controller pays {X}. Scry 2."], |d, _| {
            spell(d, vec![SPELL], vec![Effect::CounterUnlessPaysX(0), Effect::Scry { n: 2 }]);
        }),
        "Cryptic Annelid" => s(&["When this creature enters, scry 1, then scry 2, then scry 3."], |d, _| {
            let scries = vec![Effect::Scry { n: 1 }, Effect::Scry { n: 2 }, Effect::Scry { n: 3 }];
            on(d, When::Enters, vec![], scries);
        }),
        // The sacrifice as Siege-Gang Commander's; the pump as Bladewing the Risen's (every player's Goblins).
        "Goblin Lookout" => s(&["{T}, Sacrifice a Goblin: Goblin creatures get +2/+0 until end of turn."], |d, _| {
            let pump = LpUEffect::PumpAllSubtypeEot { sub: "Goblin", power: 2, toughness: 0 };
            let n = activated(d, "", true, vec![], vec![Effect::LaneLpU(pump)]);
            d.activated[n].sacrifice_subtype = Some("Goblin");
        }),
        "Mangara of Corondor" => s(&["{T}: Exile Mangara and target permanent."], |d, _| {
            activated(d, "", true, vec![PERMANENT], vec![Effect::LaneLpW(LpWEffect::ExileSource), Effect::Exile(0)]);
        }),
        "Doomed Dissenter" => s(&["When this creature dies, create a 2/2 black Zombie creature token."], |d, t| {
            on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 }]);
        }),
        "Ray of Revelation" => s(&["Destroy target enchantment.", "Flashback {G}"], |d, _| {
            spell(d, vec![ENCHANTMENT], vec![Effect::Destroy(0)]);
            d.flashback = ManaCost::parse("{G}");
        }),
        // The discard cost as Glint-Eye Nephilim's; madness as Markov Baron's.
        "Hell Mongrel" => s(&["Discard a card: This creature gets +1/+1 until end of turn.", "Madness {2}{B}"], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            d.activated[n].discard_any_card = true;
            madness(d, "{2}{B}");
        }),
        "Seller of Songbirds" => s(&["When this creature enters, create a 1/1 white Bird creature token with flying."], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.bird, n: 1 }]);
        }),
        "Obsessive Search" => s(&["Draw a card.", "Madness {U}"], |d, _| {
            spell(d, vec![], vec![draw(1)]);
            madness(d, "{U}");
        }),
        "Glimmerburst" => s(&["Draw two cards. Create a 1/1 white Glimmer enchantment creature token."], |d, t| {
            spell(d, vec![], vec![draw(2), Effect::CreateToken { who: Who::You, def: t.glimmer, n: 1 }]);
        }),
        "Gleaming Geardrake" => s(
            &["When this creature enters, investigate.", "Whenever you sacrifice an artifact, put a +1/+1 counter on this creature."],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
                on(d, When::YouSacrificeArtifact, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Bronzeplate Boar" => s(&["Equipped creature gets +3/+2 and has trample.", "Reconfigure {5}"], |d, _| {
            attached(d, false, 3, 2, Keywords::TRAMPLE);
            reconfigure(d, "{5}");
        }),
        // As Narset's Rebuke's exile replacement.
        "Pillar of Flame" => s(
            &["Pillar of Flame deals 2 damage to any target. If a creature dealt damage this way would die this turn, exile it instead."],
            |d, _| spell(d, vec![Filter::ANY], vec![Effect::ExileIfDiesThisTurn(0), damage(2, Recipient::Target(0))]),
        ),
        "Birthday Escape" => s(&["Draw a card. The Ring tempts you."], |d, _| {
            spell(d, vec![], vec![draw(1), Effect::Subsystem(bolt_core::SubsystemEffect::RingTempts)]);
        }),
        // As Auron's Inspiration, then Dinosaurs you control gain trample.
        "Dinosaur Stampede" => s(
            &["Attacking creatures get +2/+0 until end of turn. Dinosaurs you control gain trample until end of turn."],
            |d, _| {
                let trample = LpBEffect::PumpSubtypeGrant { sub: "Dinosaur", power: 0, toughness: 0, keywords: Keywords::TRAMPLE };
                spell(d, vec![], vec![Effect::LaneLpPd(LpPdEffect::PumpAllAttackers(2)), Effect::LaneLpB(trample)]);
            },
        ),
        "Elite Guardmage" => s(&["When this creature enters, you gain 3 life and draw a card."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }, draw(1)]);
        }),
        "Ranger's Guile" => s(&["Target creature you control gets +1/+1 and gains hexproof until end of turn."], |d, _| {
            let effects = vec![Effect::Pump { slot: 0, power: 1, toughness: 1 }, Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF }];
            spell(d, vec![YOUR_CREATURE], effects);
        }),
        // Rebound as Ephemerate's.
        "Faithless Salvaging" => s(&["Discard a card, then draw a card.", "Rebound"], |d, _| {
            spell(d, vec![], vec![discard(1), draw(1), Effect::Rebound]);
        }),
        // The -X/-X as The Last Ride's.
        "Death's Shadow" => s(&["This creature gets -X/-X, where X is your life total."], |d, _| {
            per(d, Scope::This, -1, -1, N::LifeTotal(W::You));
        }),
        // Its power by last-known information, as w3_c_a's sources.
        "Aerie Ouphes" => s(
            &["Sacrifice this creature: It deals damage equal to its power to target creature with flying.", "Persist"],
            |d, _| {
                let flier = Filter { creature_needs_flying: true, ..CREATURE };
                let n = activated(d, "", false, vec![flier], vec![run(N::Source(Stat::Power), Do::Damage(To::Slot(0)))]);
                d.activated[n].sacrifice_self = true;
                on(d, When::Dies, vec![], vec![Effect::Persist]);
            },
        ),
        "Hulk, Brutal Brawler" => s(
            &["Hulk attacks each combat if able.", "Whenever Hulk attacks, put a +1/+1 counter on each other creature you control."],
            |d, _| {
                d.must_attack = true;
                on(d, When::Attacks, vec![], vec![run(N::Fixed(1), Do::Counters(On::Each(W::You, What::CREATURE.other())))]);
            },
        ),
        // "Two target Zombie cards": one target word, so two different cards.
        "Ghoulcaller's Chant" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Return target creature card from your graveyard to your hand.",
                "\u{2022} Return two target Zombie cards from your graveyard to your hand.",
            ],
            |d, _| {
                let zombie = Filter { subtype: Some("Zombie"), ..graveyard_cards(false, Controller::You) };
                modes(
                    d,
                    vec![
                        Ability::new(vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]),
                        Ability::new(vec![zombie, zombie], vec![Effect::Bounce(0), Effect::Bounce(1)]),
                    ],
                );
            },
        ),
        "Haunt of the Dead Marshes" => s(
            &[
                "When this creature enters, scry 1.",
                "{2}{B}: Return this card from your graveyard to the battlefield tapped. Activate only if you control a legendary creature.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Scry { n: 1 }]);
                let n = activated(d, "{2}{B}", false, vec![], vec![Effect::ReturnSelfTapped]);
                d.activated[n].from_graveyard = true;
                d.activated[n].lpa_only_if = Some(Condition::LpPdControlLegendaryCreature);
            },
        ),
        "Tamiyo's Epiphany" => s(&["Scry 4, then draw two cards."], |d, _| {
            spell(d, vec![], vec![Effect::Scry { n: 4 }, draw(2)]);
        }),
        "Omen of the Dead" => s(
            &[
                "When this enchantment enters, return target creature card from your graveyard to your hand.",
                "{2}{B}, Sacrifice this enchantment: Scry 2.",
            ],
            |d, _| {
                on(d, When::Enters, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]);
                let n = activated(d, "{2}{B}", false, vec![], vec![Effect::Scry { n: 2 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // The controller is read before the spell leaves the stack (as Didn't Say Please).
        "Ionize" => s(&["Counter target spell. Ionize deals 2 damage to that spell's controller."], |d, _| {
            let hit = run(N::Fixed(2), Do::Damage(To::Players(W::Slot(0))));
            spell(d, vec![SPELL], vec![hit, Effect::Counter(0)]);
        }),
        "Clarion Spirit" => s(&["Whenever you cast your second spell each turn, create a 1/1 white Spirit creature token with flying."], |d, t| {
            on(d, When::YouCastSecondSpell, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit, n: 1 }]);
        }),
        // The sacrificed creature's power as Momentous Fall's.
        "Thud" => s(
            &["As an additional cost to cast this spell, sacrifice a creature.", "Thud deals damage equal to the sacrificed creature's power to any target."],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeCreature);
                spell(d, vec![Filter::ANY], vec![run(N::Extra(Stat::Power), Do::Damage(To::Slot(0)))]);
            },
        ),
        "Morbid Curiosity" => s(
            &["As an additional cost to cast this spell, sacrifice an artifact or creature.", "Draw cards equal to the mana value of the sacrificed permanent."],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeArtifactOrCreature);
                spell(d, vec![], vec![run(N::Extra(Stat::ManaValue), Do::Draw(W::You))]);
            },
        ),
        // Counted on resolution, so Inner Fire itself (on the stack) isn't in your hand.
        "Inner Fire" => s(&["Add {R} for each card in your hand."], |d, _| {
            spell(d, vec![], vec![mana(N::Hand(W::You), Mana::Color(3))]);
        }),
        // Each player's own count (`W3cAWho::Each`).
        "Price of Progress" => s(
            &["Price of Progress deals damage to each player equal to twice the number of nonbasic lands that player controls."],
            |d, _| {
                const NONBASIC: N = N::Permanents(W::Each, What { nonbasic: true, ..What::LAND });
                spell(d, vec![], vec![run(N::Times(2, &NONBASIC), Do::Damage(To::Players(W::Everyone)))]);
            },
        ),
        "Wing Storm" => s(
            &["Wing Storm deals damage to each player equal to twice the number of creatures that player controls with flying."],
            |d, _| {
                const FLIERS: N = N::Permanents(W::Each, What { keywords: Some(Keywords::FLYING), ..What::CREATURE });
                spell(d, vec![], vec![run(N::Times(2, &FLIERS), Do::Damage(To::Players(W::Everyone)))]);
            },
        ),
        "Spider-Man, Miles Morales" => s(
            &["Whenever Spider-Man enters or attacks, put a +1/+1 counter on each other creature you control. Those creatures gain trample until end of turn."],
            |d, _| {
                let others = On::Each(W::You, What::CREATURE.other());
                let effects = vec![run(N::Fixed(1), Do::Counters(others)), a(W3cAEffect::Grant(others, Keywords::TRAMPLE))];
                on(d, When::Enters, vec![], effects.clone());
                on(d, When::Attacks, vec![], effects);
            },
        ),
        "Frantic Confrontation" => s(
            &["Target creature you control gets +X/+0 and gains first strike and trample until end of turn."],
            |d, _| {
                let pump = run(N::X, Do::Pump { on: On::Slot(0), power: 1, toughness: 0 });
                let grant = Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE.with(Keywords::TRAMPLE) };
                spell(d, vec![YOUR_CREATURE], vec![pump, grant]);
            },
        ),
        // As Yavimaya, Cradle of Growth's every-land scope.
        "Terra Eternal" => s(&["All lands have indestructible."], |d, _| {
            static_on(d, Scope::EachLand, false, Keywords::INDESTRUCTIBLE);
        }),
        // The cost as Compleated Huntmaster's.
        "Stormclaw Rager" => s(
            &["{1}, Sacrifice another creature or artifact: Put a +1/+1 counter on this creature and draw a card. Activate only as a sorcery."],
            |d, _| {
                let n = activated(d, "{1}", false, vec![], vec![Effect::CountersSelf { n: 1 }, draw(1)]);
                d.activated[n].sacrifice_artifact_or_creature = true;
                d.activated[n].sacrifice_another = true;
                d.activated[n].sorcery = true;
            },
        ),
        // Echo as Bone Shredder's.
        "Extruder" => s(&["Echo {4}", "Sacrifice an artifact: Put a +1/+1 counter on target creature."], |d, _| {
            let echo = ManaCost::parse("{4}").expect("cost");
            on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Echo(echo)]);
            let n = activated(d, "", false, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            d.activated[n].sacrifice_artifact = true;
        }),
        "Vilespawn Spider" => s(
            &[
                "At the beginning of your upkeep, mill a card.",
                "{2}{G}{U}, {T}, Sacrifice this creature: Create a 1/1 green Insect creature token for each creature card in your graveyard. Activate only as a sorcery.",
            ],
            |d, t| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Mill { who: Who::You, n: 1 }]);
                let insects = run(N::Cards(W::You, What::CREATURE), Do::Tokens { who: W::You, def: t.insect_green });
                let n = activated(d, "{2}{G}{U}", true, vec![], vec![insects]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Drannith Ruins" => s(&["{T}: Add {C}.", "{2}, {T}: Put two +1/+1 counters on target non-Human creature that entered this turn."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            let fresh = Filter { not_subtype: Some("Human"), entered_this_turn: true, ..CREATURE };
            activated(d, "{2}", true, vec![fresh], vec![Effect::Counters { slot: 0, n: 2 }]);
        }),
        // As Bloodlord of Vaasgoth's.
        "Furyborn Hellkite" => s(&["Bloodthirst 6"], |d, _| {
            d.lp_v.bloodthirst = 6;
        }),
        // The trigger as Chandra's Spitfire's.
        "Wildfire Elemental" => s(
            &["Whenever an opponent is dealt noncombat damage, creatures you control get +1/+0 until end of turn."],
            |d, _| {
                let team = run(N::Fixed(1), Do::Pump { on: On::Each(W::You, What::CREATURE), power: 1, toughness: 0 });
                on(d, When::OpponentDealtNoncombatDamage, vec![], vec![team]);
            },
        ),
        "Captain America, Skybound" => s(
            &["Battalion \u{2014} Whenever Captain America and at least two other creatures attack, put a +1/+1 counter on each attacking creature. They gain indestructible until end of turn."],
            |d, _| {
                let attackers = On::Each(W::Everyone, What { attacking: true, ..What::CREATURE });
                let effects = vec![run(N::Fixed(1), Do::Counters(attackers)), a(W3cAEffect::Grant(attackers, Keywords::INDESTRUCTIBLE))];
                on(d, When::W3cFBattalion, vec![], effects);
            },
        ),
        "Cerebral Vortex" => s(
            &["Target player draws two cards, then Cerebral Vortex deals damage to that player equal to the number of cards they've drawn this turn."],
            |d, _| {
                let hit = run(N::Drawn(W::Slot(0)), Do::Damage(To::Slot(0)));
                spell(d, vec![Filter::PLAYER], vec![Effect::Draw { who: Who::TargetPlayer(0), n: 2 }, hit]);
            },
        ),
        // Counted on resolution (Archangel's Light itself is on the stack), then shuffled in.
        "Archangel's Light" => s(
            &["You gain 2 life for each card in your graveyard, then shuffle your graveyard into your library."],
            |d, _| {
                const CARDS: N = N::Cards(W::You, What::ANY);
                spell(d, vec![], vec![run(N::Times(2, &CARDS), Do::GainLife(W::You)), Effect::OwnerShufflesGraveyardIntoLibrary]);
            },
        ),
        "Aspect of Hydra" => s(&["Target creature gets +X/+X until end of turn, where X is your devotion to green."], |d, _| {
            let pump = run(N::Devotion([false, false, false, false, true]), Do::Pump { on: On::Slot(0), power: 1, toughness: 1 });
            spell(d, vec![CREATURE], vec![pump]);
        }),
        // Ninjutsu as Ninja of the Deep Hours'; the tutor may find nothing (as Ratcatcher's).
        "Higure, the Still Wind" => s(
            &[
                "Ninjutsu {2}{U}{U}",
                "Whenever Higure deals combat damage to a player, you may search your library for a Ninja card, reveal it, put it into your hand, then shuffle.",
                "{2}: Target Ninja creature can't be blocked this turn.",
            ],
            |d, _| {
                ninjutsu(d, "{2}{U}{U}");
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![search(SearchFor::Subtype("Ninja"), SearchTo::Hand)]);
                let ninja = Filter { subtype: Some("Ninja"), ..CREATURE };
                activated(d, "{2}", false, vec![ninja], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
            },
        ),
        // As Semester's End.
        "Otherworldly Journey" => s(
            &["Exile target creature. At the beginning of the next end step, return that card to the battlefield under its owner's control with a +1/+1 counter on it."],
            |d, _| spell(d, vec![CREATURE], vec![Effect::ExileReturnNextEndStepWithCounter(0)]),
        ),
        // As Snapcaster Mage's grant, on any Human spell.
        "Katilda and Lier" => s(
            &["Whenever you cast a Human spell, target instant or sorcery card in your graveyard gains flashback until end of turn. The flashback cost is equal to its mana cost."],
            |d, _| {
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::YouCastSubtype("Human"), vec![card], vec![Effect::GrantFlashback(0)]);
            },
        ),
        // As Diviner Spirit's draws; every player hit is an opponent.
        "Black Widow, Intel Expert" => s(
            &["Whenever Black Widow deals combat damage to an opponent, you and that player each draw two cards."],
            |d, _| {
                let both = vec![run(N::Fixed(2), Do::Draw(W::You)), run(N::Fixed(2), Do::Draw(W::About))];
                on(d, When::DealsCombatDamageToPlayer, vec![], both);
            },
        ),
        // As Azra Oddsmaker's discard; mayhem as Prison Break's.
        "Green Goblin, Back for More" => s(
            &[
                "At the beginning of combat on your turn, you may discard a card. If you do, each opponent discards a card.",
                "Mayhem {3}{B}{B}",
            ],
            |d, _| {
                let each = Effect::Discard { who: Who::EachOpponent, n: 1 };
                on(d, When::BeginCombatYourTurn, vec![], vec![Effect::MayDiscardThen, each]);
                d.lp_pb.mayhem = ManaCost::parse("{3}{B}{B}");
            },
        ),
        // Cascade as Bloodbraid Elf's.
        "Meteoric Mace" => s(&["Equipped creature gets +4/+0 and has trample.", "Equip {4}", "Cascade"], |d, _| {
            attached(d, false, 4, 0, Keywords::TRAMPLE);
            equip(d, "{4}");
            on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
        }),
        // As Favor of the Overbeing.
        "Clout of the Dominus" => s(
            &[
                "Enchant creature",
                "As long as enchanted creature is blue, it gets +1/+1 and has shroud.",
                "As long as enchanted creature is red, it gets +1/+1 and has haste.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 1, 1, Keywords::SHROUD);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::AttachedIsColor(1));
                attached(d, false, 1, 1, Keywords::HASTE);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::AttachedIsColor(3));
            },
        ),
        // As Gallia, Tragic Host's.
        "Retrofitted Transmogrant" => s(
            &["{3}{B}: Return this card from your graveyard to the battlefield tapped with two +1/+1 counters on it."],
            |d, _| {
                let n = activated(d, "{3}{B}", false, vec![], vec![Effect::ReturnSelfTapped, Effect::CountersSelf { n: 2 }]);
                d.activated[n].from_graveyard = true;
            },
        ),
        // One target word: three different cards.
        "Wondrous Revival" => s(&["Return up to three target Hero creature cards from your graveyard to the battlefield."], |d, _| {
            let hero = Filter { subtype: Some("Hero"), ..graveyard_cards(true, Controller::You) };
            d.spell = Some(up_to(vec![hero; 3], (0..3).map(Effect::Reanimate).collect()));
        }),
        // Foretell as Dream Devourer's; the goad as Bothersome Quasit's.
        "Bohn, Beguiling Balladeer" => s(
            &[
                "Each nonland card in your hand without foretell has foretell. Its foretell cost is equal to its mana cost reduced by {2}.",
                "Whenever you cast your second spell each turn, goad target creature an opponent controls.",
            ],
            |d, _| {
                d.lp_dk.grants_foretell = true;
                on(d, When::YouCastSecondSpell, vec![OPP_CREATURE], vec![Effect::Goad(0)]);
            },
        ),
        // As Stella Lee's exile, until your next end step.
        "Wiccan, Young Avenger" => s(
            &["Whenever you cast a noncreature spell, exile the top card of your library. Until your next end step, you may play that card."],
            |d, _| {
                let exile = Effect::LaneW3cE(W3cEEffect::ExileTop {
                    who: W3cEWho::Who(Who::You),
                    n: W3cEN::Fixed(1),
                    play: Some(W3cEPlay::play(W3cEUntil::YourNextEndStep)),
                    link: false,
                    face_down: false,
                });
                on(d, When::YouCastNoncreature, vec![], vec![exile]);
            },
        ),
        // Worldly Tutor's search; the bottom as Banishing Stroke's.
        "Brutalizer Exarch" => s(
            &[
                "When this creature enters, choose one \u{2014}",
                "\u{2022} Search your library for a creature card, reveal it, then shuffle and put that card on top.",
                "\u{2022} Put target noncreature permanent on the bottom of its owner's library.",
            ],
            |d, _| {
                let tutor = search(SearchFor::CreatureMvAtLeast(0), SearchTo::Top);
                let noncreature = Filter { noncreature: true, ..PERMANENT };
                on_modal(
                    d,
                    When::Enters,
                    None,
                    vec![Ability::new(vec![], vec![tutor]), Ability::new(vec![noncreature], vec![Effect::ToLibrary(0, false)])],
                );
            },
        ),
        // The cost removes any counter, as Reconnaissance Partition's.
        "The Duke, Rebel Sentry" => s(
            &[
                "The Duke enters with a +1/+1 counter on him.",
                "{T}, Remove a counter from The Duke: Put a +1/+1 counter on another target creature you control. It gains hexproof until end of turn.",
            ],
            |d, _| {
                d.enters_counters = Some((1, Condition::Always));
                let other = Filter { other: true, ..YOUR_CREATURE };
                let effects = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF }];
                let n = activated(d, "", true, vec![other], effects);
                d.activated[n].remove_counters_self = 1;
            },
        ),
        // As Earth-Cult Elemental's sacrifice.
        "Silverclad Ferocidons" => s(
            &["Enrage \u{2014} Whenever this creature is dealt damage, each opponent sacrifices a permanent of their choice."],
            |d, _| on(d, When::DealtDamage, vec![], vec![Effect::SacrificePermanents { who: Who::EachOpponent, n: 1 }]),
        ),
        // "+4/+4 instead" as +2/+2 twice, as You're Not Alone.
        "Might of Old Krosa" => s(
            &["Target creature gets +2/+2 until end of turn. If you cast this spell during your main phase, that creature gets +4/+4 until end of turn instead."],
            |d, _| {
                let pump = Effect::Pump { slot: 0, power: 2, toughness: 2 };
                let mut a = Ability::new(vec![CREATURE], vec![pump, Effect::StopUnlessCondition, pump]);
                a.condition = Some(Condition::YourMainPhase);
                d.spell = Some(a);
            },
        ),
        // The cost as Urza, Lord High Artificer's (Seton itself is a Druid).
        "Seton, Krosan Protector" => s(&["Tap an untapped Druid you control: Add {G}."], |d, _| {
            let druid = Filter { subtype: Some("Druid"), ..Filter::CREATURE }.controlled_by(Controller::You);
            let n = activated(d, "", false, vec![], vec![Effect::AddMana { color: Color::Green, n: 1 }]);
            d.activated[n].tap_named_permanent = Some(druid);
        }),
        // Galvanic Iteration's delayed copy; raid arms a second one for the same spell.
        "Howl of the Horde" => s(
            &[
                "When you next cast an instant or sorcery spell this turn, copy that spell. You may choose new targets for the copy.",
                "Raid \u{2014} If you attacked this turn, when you next cast an instant or sorcery spell this turn, copy that spell an additional time. You may choose new targets for the copy.",
            ],
            |d, _| {
                on(d, When::Never, vec![], vec![Effect::CopySpellNewTargets]);
                let copy = Effect::CopyNextInstantOrSorceryThisTurn(0);
                let mut a = Ability::new(vec![], vec![copy, Effect::StopUnlessCondition, copy]);
                a.condition = Some(Condition::Attacked);
                d.spell = Some(a);
            },
        ),
        // The discount as Dwarven Mauler's.
        "Fervent Champion" => s(
            &[
                "Whenever this creature attacks, another target attacking Knight you control gets +1/+0 until end of turn.",
                "Equip abilities you activate that target this creature cost {3} less to activate.",
            ],
            |d, _| {
                let knight = Filter { other: true, attacking: true, subtype: Some("Knight"), ..YOUR_CREATURE };
                on(d, When::Attacks, vec![knight], vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }]);
                d.lp_f.equip_discount_targeting_self = 3;
            },
        ),
        "Flensing Raptor" => s(
            &[
                "Toxic 1",
                "When this creature enters, another target creature you control with toxic gets +1/+1 and gains flying until end of turn.",
            ],
            |d, _| {
                d.toxic = 1;
                let toxic = Filter { grpd_with_toxic: true, other: true, ..YOUR_CREATURE };
                let effects = vec![Effect::Pump { slot: 0, power: 1, toughness: 1 }, Effect::Grant { slot: 0, keywords: Keywords::FLYING }];
                on(d, When::Enters, vec![toxic], effects);
            },
        ),
        // As Glasspool Mimic; plot as Outcaster Trailblazer's.
        "Visage Bandit" => s(
            &[
                "You may have this creature enter as a copy of a creature you control, except it's a Shapeshifter Rogue in addition to its other types.",
                "Plot {2}{U}",
            ],
            |d, _| {
                d.enter_as_copy = true;
                d.copy_only_yours = true;
                d.zones.copy_adds_subtypes = &["Shapeshifter", "Rogue"];
                let n = activated(d, "{2}{U}", false, vec![], vec![]);
                d.activated[n].plot = true;
                d.activated[n].sorcery = true;
            },
        ),
        // Charge counters as Spawning Pit's; the draw counts them by last-known information.
        "Culling Dais" => s(
            &["{T}, Sacrifice a creature: Put a charge counter on this artifact.", "{1}, Sacrifice this artifact: Draw a card for each charge counter on this artifact."],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![Effect::KindCounterSelf(1)]);
                d.activated[n].sacrifice_creature = true;
                let n = activated(d, "{1}", false, vec![], vec![run(N::Source(Stat::KindCounters), Do::Draw(W::You))]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Cartouche of Knowledge; the return as two abilities, one per zone.
        "Skyblade's Boon" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +1/+1 and has flying.",
                "{2}{W}: Return Skyblade's Boon to its owner's hand. Activate only if Skyblade's Boon is on the battlefield or in your graveyard.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 1, 1, Keywords::FLYING);
                activated(d, "{2}{W}", false, vec![], vec![Effect::BounceSelf]);
                let n = activated(d, "{2}{W}", false, vec![], vec![Effect::ReturnSelfToHand]);
                d.activated[n].from_graveyard = true;
            },
        ),
        // Two slots of one "target" word, of different card types, as Finale of Promise.
        "Shreds of Sanity" => s(
            &["Return up to one target instant card and up to one target sorcery card from your graveyard to your hand, then discard a card. Exile Shreds of Sanity."],
            |d, _| {
                let card = Filter { instant_or_sorcery: true, grpc_other_spell_type: true, ..graveyard_cards(false, Controller::You) };
                let effects = vec![Effect::Bounce(0), Effect::Bounce(1), discard(1), Effect::ExileSourceSpell];
                d.spell = Some(up_to(vec![card, card], effects));
            },
        ),
        // As Demonic Consultation, behind a Spellshaper's cost.
        "Divining Witch" => s(
            &["{1}{B}, {T}, Discard a card: Choose a card name. Exile the top six cards of your library, then reveal cards from the top of your library until you reveal a card with the chosen name. Put that card into your hand and exile all other cards revealed this way."],
            |d, _| {
                let n = activated(d, "{1}{B}", true, vec![], vec![Effect::DemonicConsultation]);
                d.activated[n].discard_any_card = true;
            },
        ),
        // The cast trigger as Writhing Chrysalis's, behind Desecrate Reality's colorless check; the
        // land back as Glasspool Shore's.
        "Drowner of Truth // Drowned Jungle" => s(
            &[
                "Devoid",
                "When you cast this spell, if {C} was spent to cast it, create two 0/1 colorless Eldrazi Spawn creature tokens with \"Sacrifice this token: Add {C}.\"",
                "Back: This land enters tapped.",
                "Back: {T}: Add {G} or {U}.",
            ],
            |d, t| {
                d.colors = [false; 5]; // Devoid (CR 702.114a)
                let spawn = Effect::CreateToken { who: Who::You, def: t.eldrazi_spawn, n: 2 };
                conditional(d, When::CastThisSpell, Condition::ColorlessSpentAtLeast(1), vec![], vec![spawn]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Drowned Jungle");
                b.enters_tapped = true;
                b.mana = Some(ManaSource::of(&[Color::Green, Color::Blue]));
            },
        ),
        "Mr. Orfeo, the Boulder" => s(&["Whenever you attack, double target creature's power until end of turn."], |d, _| {
            on(d, When::YouAttack, vec![CREATURE], vec![Effect::DoublePower(0)]);
        }),
        // The delayed trigger as Grim Javelineer's; yours and theirs can't overlap.
        "Time to Feed" => s(
            &["Choose target creature an opponent controls. When that creature dies this turn, you gain 3 life. Target creature you control fights that creature."],
            |d, _| {
                let effects = vec![Effect::DelayedWhenSlotDiesThisTurn { slot: 0, trigger: 0 }, Effect::FightBetween { a: 1, b: 0 }];
                spell(d, vec![OPP_CREATURE, YOUR_CREATURE], effects);
                on(d, When::Never, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
            },
        ),
        // As Archetype of Endurance.
        "Archetype of Finality" => s(
            &["Creatures you control have deathtouch.", "Creatures your opponents control lose deathtouch and can't have or gain deathtouch."],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::DEATHTOUCH);
                d.lp_pb.g9_opp_lose = Keywords::DEATHTOUCH;
            },
        ),
        // As Blatant Thievery, up to one each.
        "Bilbo's Burglaring" => s(&["For each opponent, gain control of up to one target artifact that player controls."], |d, _| {
            let f = Filter { controller: Controller::Opponent, ..ARTIFACT };
            let mut a = Ability::new(per_player(f, bolt_core::LpPdSlot::EachUpTo), per_slot(f, |k| Effect::GainControlBecomesSubtypes(k, &[])));
            a.min_targets = Some(0);
            d.spell = Some(a);
        }),
        // The gift as Bilbo's Gambit's (cast kicked for nothing).
        "Crumb and Get It" => s(
            &[
                "Gift a Food",
                "Target creature you control gets +2/+2 until end of turn. If the gift was promised, that creature also gains indestructible until end of turn.",
            ],
            |d, t| {
                d.kicker = Some(ManaCost::default());
                let pump = Effect::Pump { slot: 0, power: 2, toughness: 2 };
                spell(d, vec![YOUR_CREATURE], vec![pump]);
                let gift = Effect::LaneLpB(LpBEffect::GiftToken(t.food));
                let indestructible = Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE };
                d.kicked_spell = Some(Ability::new(vec![YOUR_CREATURE], vec![gift, pump, indestructible]));
            },
        ),
        // Amass X as Barad-dur's; the grant as Dinosaur Stampede's, once per type.
        "Assault on Osgiliath" => s(
            &["Amass Orcs X, then Goblins and Orcs you control gain double strike and haste until end of turn."],
            |d, t| {
                let amass = Effect::LaneLpPd(bolt_core::LpPdEffect::AmassX { subtype: "Orc", def: t.orc_army });
                let k = Keywords::DOUBLE_STRIKE.with(Keywords::HASTE);
                let grant = |sub| Effect::LaneLpB(LpBEffect::PumpSubtypeGrant { sub, power: 0, toughness: 0, keywords: k });
                spell(d, vec![], vec![amass, grant("Goblin"), grant("Orc")]);
            },
        ),
        // The granted trigger as Pain 101's, returning it untapped under its owner's control.
        "Demonic Gifts" => s(
            &["Until end of turn, target creature gets +2/+0 and gains \"When this creature dies, return it to the battlefield under its owner's control.\""],
            |d, _| {
                let effects = vec![Effect::Pump { slot: 0, power: 2, toughness: 0 }, Effect::GrantDiesTrigger { slot: 0, trigger: 0 }];
                spell(d, vec![CREATURE], effects);
                on(d, When::Never, vec![graveyard_cards(true, Controller::Any)], vec![Effect::ReanimateUnderOwner(0)]);
            },
        ),
        _ => None,
    }
}

pub const W5_N_SCRIPTED: &[&str] = &[
    "Llanowar Scout",
    "Ironpaw Aspirant",
    "Rendclaw Trow",
    "Illusionist's Stratagem",
    "Light of Hope",
    "Dragon Hatchling",
    "Clash of Wills",
    "Cloudkin Seer",
    "Fear of Surveillance",
    "Basilica Guards",
    "Soured Springs",
    "Battered Golem",
    "Bloodbriar",
    "Gurmag Angler",
    "Highland Weald",
    "Primal Druid",
    "Warden of Geometries",
    "Demon of Catastrophes",
    "Basal Thrull",
    "Prizefight",
    "Dusk Rose Reliquary",
    "Prey Upon",
    "Territorial Scythecat",
    "Blink of an Eye",
    "Samite Herbalist",
    "Witching Well",
    "Skewer the Critics",
    "Scythe Leopard",
    "Serra's Blessing",
    "Dimir Infiltrator",
    "Ministrant of Obligation",
    "Dragonlair Spider",
    "Golgari Germination",
    "Trostani, Three Whispers",
    "Enter the Unknown",
    "Thunderous Snapper",
    "Leonin Elder",
    "Staff of the Death Magus",
    "Plundering Barbarian",
    "Rabbit Battery",
    "Haunted Crossroads",
    "Board the Weatherlight",
    "Denethor, Ruling Steward",
    "Werefox Bodyguard",
    "Court Street Denizen",
    "Kederekt Leviathan",
    "Captain's Call",
    "Augury Owl",
    "Omen of the Sea",
    "Ulcerate",
    "Condescend",
    "Cryptic Annelid",
    "Goblin Lookout",
    "Mangara of Corondor",
    "Doomed Dissenter",
    "Ray of Revelation",
    "Hell Mongrel",
    "Seller of Songbirds",
    "Obsessive Search",
    "Glimmerburst",
    "Gleaming Geardrake",
    "Bronzeplate Boar",
    "Pillar of Flame",
    "Birthday Escape",
    "Dinosaur Stampede",
    "Elite Guardmage",
    "Ranger's Guile",
    "Faithless Salvaging",
    "Death's Shadow",
    "Aerie Ouphes",
    "Hulk, Brutal Brawler",
    "Ghoulcaller's Chant",
    "Haunt of the Dead Marshes",
    "Tamiyo's Epiphany",
    "Omen of the Dead",
    "Ionize",
    "Clarion Spirit",
    "Thud",
    "Morbid Curiosity",
    "Inner Fire",
    "Price of Progress",
    "Wing Storm",
    "Spider-Man, Miles Morales",
    "Frantic Confrontation",
    "Terra Eternal",
    "Stormclaw Rager",
    "Extruder",
    "Vilespawn Spider",
    "Drannith Ruins",
    "Furyborn Hellkite",
    "Wildfire Elemental",
    "Captain America, Skybound",
    "Cerebral Vortex",
    "Archangel's Light",
    "Aspect of Hydra",
    "Higure, the Still Wind",
    "Otherworldly Journey",
    "Katilda and Lier",
    "Black Widow, Intel Expert",
    "Green Goblin, Back for More",
    "Meteoric Mace",
    "Clout of the Dominus",
    "Retrofitted Transmogrant",
    "Wondrous Revival",
    "Bohn, Beguiling Balladeer",
    "Wiccan, Young Avenger",
    "Brutalizer Exarch",
    "The Duke, Rebel Sentry",
    "Silverclad Ferocidons",
    "Might of Old Krosa",
    "Seton, Krosan Protector",
    "Howl of the Horde",
    "Fervent Champion",
    "Flensing Raptor",
    "Visage Bandit",
    "Culling Dais",
    "Skyblade's Boon",
    "Shreds of Sanity",
    "Divining Witch",
    "Drowner of Truth // Drowned Jungle",
    "Mr. Orfeo, the Boulder",
    "Time to Feed",
    "Archetype of Finality",
    "Bilbo's Burglaring",
    "Crumb and Get It",
    "Assault on Osgiliath",
    "Demonic Gifts",
];
