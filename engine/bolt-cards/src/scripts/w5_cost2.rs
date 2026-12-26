//! Cards push 5, lane cost2: the parked cost cards core lane cost2's pieces unlock (bolt-core
//! game/w5c_cost2.rs: waterbend, sneak on permanent spells, "cast using web-slinging", cost
//! conditions, sacrifice and exile costs), with core lanes meta4 (object costs, web-slinging) and
//! post1 (lane D counts). Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json.
//! Tests: tests/w5_cost2.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{W3cACount, W3cAStat, W3cAWhat, W3cAWho};
use bolt_core::game::w3c_d::{W3cDAmount, W3cDCond, W3cDCount};
use bolt_core::{LpPaEffect, W3cBCond, W3cBEffect, W3cHCount};
use bolt_core::{
    W5cCost2Act, W5cCost2Card, W5cCost2Check, W5cCost2Cond, W5cCost2Effect, W5cCost2If, W5cCost2Kind,
    W5cCost2Sac, W5cCost2Waterbend, W5cM4Act, W5cM4Cost, W5cM4Kind, W5cM4Need, W5cM4Way, W5cM4What,
    W5cSmallCond,
};

fn mana(s: &str) -> ManaCost {
    ManaCost::parse(s).expect("a mana cost")
}

/// Core lane meta4's object cost.
fn cost(d: &mut CardDef, way: W5cM4Way, what: W5cM4What, act: W5cM4Act) {
    d.lp_pb.w5c_meta4.cost = Some(W5cM4Cost {
        way,
        what,
        act,
        need: W5cM4Need::Count(1),
    });
}

/// "Web-slinging {cost}": cast it for `mana` returning a tapped creature you control to its owner's
/// hand (core lane meta4's alternative cost).
fn web_slinging(d: &mut CardDef, m: &str) {
    let way = W5cM4Way::Alternative {
        mana: mana(m),
        your_turn: false,
    };
    cost(
        d,
        way,
        W5cM4What::Permanent(W5cM4Kind::TappedCreature),
        W5cM4Act::ReturnToHand,
    );
}

/// "Sneak {cost}" on a permanent spell: it enters tapped and attacking.
fn sneak(d: &mut CardDef, m: &str) {
    d.lp_pb.sneak = ManaCost::parse(m);
    d.lp_pb.w5c_cost2.sneak_enters_attacking = true;
}

/// "Waterbend {N}: ..." (`tap`: with {T}); returns its number.
fn waterbend(d: &mut CardDef, n: &str, tap: bool, targets: Vec<Filter>, effects: Vec<Effect>) -> usize {
    let i = activated(d, n, tap, targets, effects);
    d.activated[i].w5c_cost2.waterbend = true;
    i
}

/// "As an additional cost to cast this spell, [you may] waterbend {n}."
fn waterbend_spell(d: &mut CardDef, n: u8, optional: bool) {
    d.lp_pb.w5c_cost2.waterbend = Some(W5cCost2Waterbend { n, optional });
}

/// "This spell costs {n} less to cast if [cond]" (lane D, with this lane's condition).
fn less_if(d: &mut CardDef, cond: W5cCost2Cond, n: u8) {
    d.mana_ext.w3c_d.reduction = Some(W3cDAmount::If(W3cDCond::W5cCost2(cond), n));
}

/// "This spell costs {n} less to cast for each" of a lane A count (core lane post1's count).
fn less_per(d: &mut CardDef, count: &'static W3cACount, n: u8) {
    d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::W5cPost1(count), n));
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn token(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

/// "Sacrifice [kind]" in an activation cost, named with `Action::ActivateWith`.
fn sacrifice(d: &mut CardDef, n: usize, sac: W5cCost2Sac) {
    d.activated[n].w5c_cost2.sacrifice = Some(sac);
}

const ARTIFACT_OR_CREATURE: Filter = Filter {
    players: false,
    planeswalkers: false,
    artifacts: true,
    ..Filter::ANY
};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    controller: Controller::Any,
    ..Filter::ANY
};

const OPP_NONLAND_ANY: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    nonland_permanents: true,
    controller: Controller::Any,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- sneak on a permanent spell ----
        "Splinter, Hamato Yoshi" => s(&["Sneak {B}", "Other Ninjas you control get +1/+1."], |d, _| {
            sneak(d, "{B}");
            lord(d, "Ninja");
        }),
        "Foot Ninjas" => s(
            &["Sneak {3}{W/B}", "When this creature enters, you gain 3 life."],
            |d, _| {
                sneak(d, "{3}{W/B}");
                on(d, When::Enters, vec![], vec![gain(3)]);
            },
        ),
        "Oroku Saki, Shredder Rising" => s(
            &[
                "Sneak {1}{B}",
                "Whenever Oroku Saki deals combat damage to a player, you draw a card and lose 1 life.",
            ],
            |d, _| {
                sneak(d, "{1}{B}");
                let lose = Effect::LoseLife { who: Who::You, n: 1 };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1), lose]);
            },
        ),
        // ---- waterbend on an activated ability ----
        "Waterbender Ascension" => s(
            &[
                "Whenever a creature you control deals combat damage to a player, put a quest counter on this enchantment. Then if it has four or more quest counters on it, draw a card.",
                "Waterbend {4}: Target creature can't be blocked this turn.",
            ],
            |d, _| {
                let four = W3cBEffect::If {
                    cond: &W3cBCond::Holds(Condition::SourceQuestCountersAtLeast(4)),
                    then: &[Effect::Draw { who: Who::You, n: 1 }],
                    otherwise: &[],
                };
                let quest = vec![Effect::QuestCounterSelf, Effect::LaneW3cB(four)];
                on(d, When::YourCreatureDealsCombatDamageToPlayer, vec![], quest);
                let unblockable = Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE };
                waterbend(d, "{4}", false, vec![CREATURE], vec![unblockable]);
            },
        ),
        "Katara, Bending Prodigy" => s(
            &[
                "At the beginning of your end step, if Katara is tapped, put a +1/+1 counter on her.",
                "Waterbend {6}: Draw a card.",
            ],
            |d, _| {
                let end = When::EndStep { your_turn_only: true };
                conditional(d, end, Condition::SourceTapped, vec![], vec![Effect::CountersSelf { n: 1 }]);
                waterbend(d, "{6}", false, vec![], vec![draw(1)]);
            },
        ),
        "North Pole Patrol" => s(
            &[
                "{T}: Untap another target permanent you control.",
                "Waterbend {3}, {T}: Tap target creature an opponent controls.",
            ],
            |d, _| {
                let yours = Filter {
                    other: true,
                    controller: Controller::You,
                    ..PERMANENT
                };
                activated(d, "", true, vec![yours], vec![Effect::UntapTarget(0)]);
                waterbend(d, "{3}", true, vec![OPP_CREATURE], vec![Effect::Tap(0)]);
            },
        ),
        "Water Tribe Rallier" => s(
            &["Waterbend {5}: Look at the top four cards of your library. You may reveal a creature card with power 3 or less from among them and put it into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                // The reveal isn't modelled.
                let look = Effect::LookAtTop {
                    n: 4,
                    pick: Pick::CreaturePowerAtMost(3),
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                waterbend(d, "{5}", false, vec![], vec![look]);
            },
        ),
        "Flexible Waterbender" => s(
            &["Waterbend {3}: This creature has base power and toughness 5/2 until end of turn."],
            |d, _| {
                // Only its base power and toughness change (as Marsh Flitter's).
                let base = Effect::BecomeCreatureUntilEotWith {
                    power: 5,
                    toughness: 2,
                    subtypes: &[],
                    keywords: Keywords::NONE,
                    colors: None,
                    artifact: false,
                    all_creature_types: false,
                };
                waterbend(d, "{3}", false, vec![], vec![base]);
            },
        ),
        "Foggy Swamp Vinebender" => s(
            &[
                "This creature can't be blocked by creatures with power 2 or less.",
                "Waterbend {5}: Put a +1/+1 counter on this creature. Activate only during your turn.",
            ],
            |d, _| {
                d.not_blocked_by_power_at_most = Some(2);
                let n = waterbend(d, "{5}", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
                d.activated[n].your_turn_only = true;
            },
        ),
        "Geyser Leaper" => s(&["Waterbend {4}: Draw a card, then discard a card."], |d, _| {
            waterbend(d, "{4}", false, vec![], vec![draw(1), discard(1)]);
        }),
        "Giant Koi" => s(
            &["Waterbend {3}: This creature can't be blocked this turn.", "Islandcycling {2}"],
            |d, _| {
                let unblockable = Effect::GrantSelf { keywords: Keywords::UNBLOCKABLE };
                waterbend(d, "{3}", false, vec![], vec![unblockable]);
                let island = SearchFor::LandTypes { types: land_types(&["Island"]), basic: false };
                let n = activated(d, "{2}", false, vec![], vec![search(island, SearchTo::Hand)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        // ---- waterbend as a spell's additional cost ----
        "Benevolent River Spirit" => s(
            &[
                "As an additional cost to cast this spell, waterbend {5}.",
                "Flying, ward {2}",
                "When this creature enters, scry 2.",
            ],
            |d, _| {
                waterbend_spell(d, 5, false);
                d.keywords = d.keywords.with(Keywords::FLYING);
                d.ward = ManaCost::parse("{2}");
                on(d, When::Enters, vec![], vec![Effect::Scry { n: 2 }]);
            },
        ),
        "Ruinous Waterbending" => s(
            &[
                "As an additional cost to cast this spell, you may waterbend {4}.",
                "All creatures get -2/-2 until end of turn. If this spell's additional cost was paid, whenever a creature dies this turn, you gain 1 life.",
            ],
            |d, _| {
                // Paid: the kicked cast (`kicked_spell`), with a delayed trigger for the turn.
                waterbend_spell(d, 4, true);
                let shrink = [
                    Effect::PumpAll { who: Who::You, power: -2, toughness: -2 },
                    Effect::PumpAll { who: Who::EachOpponent, power: -2, toughness: -2 },
                ];
                spell(d, vec![], shrink.to_vec());
                let mut paid = shrink.to_vec();
                paid.push(Effect::DelayedThisTurn { when: When::CreatureDiesThisTurn, trigger: 0 });
                d.kicked_spell = Some(Ability::new(vec![], paid));
                on(d, When::Never, vec![], vec![gain(1)]);
            },
        ),
        "Spirit Water Revival" => s(
            &[
                "As an additional cost to cast this spell, you may waterbend {6}.",
                "Draw two cards. If this spell's additional cost was paid, instead shuffle your graveyard into your library, draw seven cards, and you have no maximum hand size for the rest of the game.",
                "Exile Spirit Water Revival.",
            ],
            |d, _| {
                waterbend_spell(d, 6, true);
                spell(d, vec![], vec![draw(2), Effect::ExileSourceSpell]);
                let no_max = Effect::LaneW4cMass(bolt_core::W4cMassEffect::NoMaximumHandSize);
                let paid = vec![Effect::OwnerShufflesGraveyardIntoLibrary, draw(7), no_max, Effect::ExileSourceSpell];
                d.kicked_spell = Some(Ability::new(vec![], paid));
            },
        ),
        // ---- web-slinging (meta4), and "cast using web-slinging" ----
        "Silk, Web Weaver" => s(
            &[
                "Web-slinging {1}{G}{W}",
                "Whenever you cast a creature spell, create a 1/1 green and white Human Citizen creature token.",
                "{3}{G}{W}: Creatures you control get +2/+2 and gain vigilance until end of turn.",
            ],
            |d, t| {
                web_slinging(d, "{1}{G}{W}");
                on(d, When::YouCastCreature, vec![], vec![token(t.grown("human_citizen_1_1_green_white"), 1)]);
                let pump = Effect::PumpAll { who: Who::You, power: 2, toughness: 2 };
                let vigilance = Effect::GrantAll { who: Who::You, keywords: Keywords::VIGILANCE };
                activated(d, "{3}{G}{W}", false, vec![], vec![pump, vigilance]);
            },
        ),
        "Spider-Man India" => s(
            &[
                "Web-slinging {1}{G}{W}",
                "Pavitr's Sevā — Whenever you cast a creature spell, put a +1/+1 counter on target creature you control. It gains flying until end of turn.",
            ],
            |d, _| {
                web_slinging(d, "{1}{G}{W}");
                let grow = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Grant { slot: 0, keywords: Keywords::FLYING }];
                on(d, When::YouCastCreature, vec![YOUR_CREATURE], grow);
            },
        ),
        "Spider-UK" => s(
            &[
                "Web-slinging {2}{W}",
                "At the beginning of your end step, if two or more creatures entered the battlefield under your control this turn, you draw a card and gain 2 life.",
            ],
            |d, _| {
                web_slinging(d, "{2}{W}");
                let two = Condition::W3cHAtLeast(W3cHCount::CreaturesEnteredUnderYouThisTurn, 2);
                conditional(d, When::EndStep { your_turn_only: true }, two, vec![], vec![draw(1), gain(2)]);
            },
        ),
        "Spiders-Man, Heroic Horde" => s(
            &[
                "Web-slinging {4}{G}{G}",
                "When Spiders-Man enters, if they were cast using web-slinging, you gain 3 life and create two 2/1 green Spider creature tokens with reach.",
            ],
            |d, t| {
                web_slinging(d, "{4}{G}{G}");
                d.lp_pb.w5c_cost2.web_cast_matters = true;
                let web = Condition::W5cCost2(W5cCost2If::CastUsingWebSlinging);
                let spiders = token(t.grown("spider_2_1_green_reach"), 2);
                conditional(d, When::Enters, web, vec![], vec![gain(3), spiders]);
            },
        ),
        "Spider-Man, Brooklyn Visionary" => s(
            &[
                "Web-slinging {2}{G}",
                "When Spider-Man enters, search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                web_slinging(d, "{2}{G}");
                on(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]);
            },
        ),
        "Spider-Man, Web-Slinger" => s(&["Web-slinging {W}"], |d, _| web_slinging(d, "{W}")),
        // ---- cost conditions ----
        "Mental Modulation" => s(
            &[
                "This spell costs {1} less to cast during your turn.",
                "Tap target artifact or creature.",
                "Draw a card.",
            ],
            |d, _| {
                less_if(d, W5cCost2Cond::YourTurn, 1);
                spell(d, vec![ARTIFACT_OR_CREATURE], vec![Effect::Tap(0), draw(1)]);
            },
        ),
        "Swampsnare Trap" => s(
            &[
                "This spell costs {1} less to cast if it targets a creature with flying.",
                "Enchant creature",
                "Enchanted creature gets -5/-3.",
            ],
            |d, _| {
                less_if(d, W5cCost2Cond::Targets(W5cCost2Check::CreatureWithFlying), 1);
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, -5, -3, Keywords::NONE);
            },
        ),
        "Grow Extra Arms" => s(
            &[
                "This spell costs {1} less to cast if it targets a Spider.",
                "Target creature gets +4/+4 until end of turn.",
            ],
            |d, _| {
                less_if(d, W5cCost2Cond::Targets(W5cCost2Check::Subtype("Spider")), 1);
                spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 4, toughness: 4 }]);
            },
        ),
        "Roadside Blowout" => s(
            &[
                "This spell costs {2} less to cast if it targets a permanent with mana value 1.",
                "Return target creature or Vehicle an opponent controls to its owner's hand.",
                "Draw a card.",
            ],
            |d, _| {
                less_if(d, W5cCost2Cond::Targets(W5cCost2Check::PermanentManaValue(1)), 2);
                let target = Filter {
                    artifacts: true,
                    grpc_creature_or_vehicle: true,
                    ..OPP_CREATURE
                };
                spell(d, vec![target], vec![Effect::Bounce(0), draw(1)]);
            },
        ),
        "Razorlash Transmogrant" => s(
            &[
                "This creature can't block.",
                "{4}{B}{B}: Return this card from your graveyard to the battlefield with a +1/+1 counter on it. This ability costs {4} less to activate if an opponent controls four or more nonbasic lands.",
            ],
            |d, _| {
                d.cant_block = true;
                let back = Effect::LaneW5cCost2(W5cCost2Effect::ReturnSelfFromGraveyardWithCounter);
                let n = activated(d, "{4}{B}{B}", false, vec![], vec![back]);
                d.activated[n].from_graveyard = true;
                let nonbasic = W3cAWhat {
                    land: true,
                    nonbasic: true,
                    ..W3cAWhat::ANY
                };
                let cond = W3cDCond::W5cCost2(W5cCost2Cond::AnOpponentControlsAtLeast(nonbasic, 4));
                d.activated[n].w3c_d_less = Some(W3cDAmount::If(cond, 4));
            },
        ),
        "Thaumaton Torpedo" => s(
            &["{6}, {T}, Sacrifice this artifact: Destroy target nonland permanent. This ability costs {3} less to activate if you attacked with a Spacecraft this turn."],
            |d, _| {
                let n = activated(d, "{6}", true, vec![OPP_NONLAND_ANY], vec![Effect::Destroy(0)]);
                d.activated[n].sacrifice_self = true;
                let cond = W3cDCond::W5cCost2(W5cCost2Cond::AttackedWithThisTurn("Spacecraft"));
                d.activated[n].w3c_d_less = Some(W3cDAmount::If(cond, 3));
            },
        ),
        // ---- sacrifice and exile costs ----
        "Nyxborn Behemoth" => s(
            &[
                "This spell costs {X} less to cast, where X is the total mana value of noncreature enchantments you control.",
                "{1}{G}, Sacrifice another enchantment: This creature gains indestructible until end of turn.",
            ],
            |d, _| {
                static MV: W3cACount = W3cACount::Total(
                    W3cAStat::ManaValue,
                    W3cAWho::You,
                    W3cAWhat {
                        enchantment: true,
                        noncreature: true,
                        ..W3cAWhat::ANY
                    },
                );
                less_per(d, &MV, 1);
                let tough = Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE };
                let n = activated(d, "{1}{G}", false, vec![], vec![tough]);
                sacrifice(d, n, W5cCost2Sac::AnotherEnchantment);
            },
        ),
        "Ice Cream Kitty" => s(
            &[
                "{2}, Sacrifice another creature or token: Draw a card. Activate only as a sorcery.",
                "{2}, {T}, Sacrifice this creature: You gain 3 life.",
            ],
            |d, _| {
                let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
                d.activated[n].sorcery = true;
                sacrifice(d, n, W5cCost2Sac::AnotherCreatureOrToken);
                let n = activated(d, "{2}", true, vec![], vec![gain(3)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Reclamation Specialist" => s(&["{1}, Sacrifice an artifact creature: Draw a card."], |d, _| {
            let n = activated(d, "{1}", false, vec![], vec![draw(1)]);
            sacrifice(d, n, W5cCost2Sac::ArtifactCreature);
        }),
        "Slagdrill Scrapper" => s(&["{2}, {T}, Sacrifice another artifact or land: Draw a card."], |d, _| {
            let n = activated(d, "{2}", true, vec![], vec![draw(1)]);
            sacrifice(d, n, W5cCost2Sac::AnotherArtifactOrLand);
        }),
        "Rust Harvester" => s(
            &["{2}, {T}, Exile an artifact card from your graveyard: Put a +1/+1 counter on this creature, then it deals damage equal to its power to any target."],
            |d, _| {
                let hit = Effect::LaneLpPa(LpPaEffect::DamageSourcePowerAnyTarget(0));
                let n = activated(d, "{2}", true, vec![Filter::ANY], vec![Effect::CountersSelf { n: 1 }, hit]);
                d.activated[n].exile_graveyard_card = true;
                d.activated[n].w5c_cost2.exile_card = Some(W5cCost2Card::Artifact);
            },
        ),
        "Earthrumbler" => s(
            &[
                "Exile an artifact or creature card from your graveyard: This Vehicle becomes an artifact creature until end of turn.",
                "Crew 3",
            ],
            |d, _| {
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].exile_graveyard_card = true;
                d.activated[n].w5c_cost2.exile_card = Some(W5cCost2Card::ArtifactOrCreature);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 3;
            },
        ),
        // ---- core lane meta4's object costs ----
        "Stomped by the Foot" => s(
            &[
                "Kicker—Sacrifice an artifact or creature.",
                "Target creature gets -2/-2 until end of turn. If this spell was kicked, that creature gets -5/-5 until end of turn instead.",
            ],
            |d, _| {
                let what = W5cM4What::Permanent(W5cM4Kind::ArtifactOrCreature);
                cost(d, W5cM4Way::May, what, W5cM4Act::Sacrifice);
                spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -2, toughness: -2 }]);
                let kicked = Effect::Pump { slot: 0, power: -5, toughness: -5 };
                d.kicked_spell = Some(Ability::new(vec![CREATURE], vec![kicked]));
            },
        ),
        "Vayne's Treachery" => s(
            &[
                "Kicker—Sacrifice an artifact or creature.",
                "Target creature gets -2/-2 until end of turn. If this spell was kicked, that creature gets -6/-6 until end of turn instead.",
            ],
            |d, _| {
                let what = W5cM4What::Permanent(W5cM4Kind::ArtifactOrCreature);
                cost(d, W5cM4Way::May, what, W5cM4Act::Sacrifice);
                spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -2, toughness: -2 }]);
                let kicked = Effect::Pump { slot: 0, power: -6, toughness: -6 };
                d.kicked_spell = Some(Ability::new(vec![CREATURE], vec![kicked]));
            },
        ),
        "Pumpkin Bombardment" => s(
            &[
                "As an additional cost to cast this spell, discard a card or pay {2}.",
                "Pumpkin Bombardment deals 3 damage to target creature.",
            ],
            |d, _| {
                let what = W5cM4What::HandCard(W5cM4Kind::Any);
                cost(d, W5cM4Way::OrPay(mana("{2}")), what, W5cM4Act::Discard);
                spell(d, vec![CREATURE], vec![damage(3, Recipient::Target(0))]);
            },
        ),
        "Magmatic Insight" => s(
            &["As an additional cost to cast this spell, discard a land card.", "Draw two cards."],
            |d, _| {
                let what = W5cM4What::HandCard(W5cM4Kind::W5cCost2(W5cCost2Kind::Land));
                cost(d, W5cM4Way::Additional, what, W5cM4Act::Discard);
                spell(d, vec![], vec![draw(2)]);
            },
        ),
        // ---- lane D counts (core lane post1) ----
        "Rime Chill" => s(
            &[
                "Vivid — This spell costs {1} less to cast for each color among permanents you control.",
                "Tap up to two target creatures. Put a stun counter on each of them.",
                "Draw a card.",
            ],
            |d, _| {
                static COLORS: W3cACount = W3cACount::ColorsAmong(W3cAWho::You, W3cAWhat::ANY);
                less_per(d, &COLORS, 1);
                let effects = vec![Effect::TapAndStun(0), Effect::TapAndStun(1), draw(1)];
                d.spell = Some(up_to(vec![CREATURE, CREATURE], effects));
            },
        ),
        "Wildvine Pummeler" => s(
            &["Vivid — This spell costs {1} less to cast for each color among permanents you control."],
            |d, _| {
                static COLORS: W3cACount = W3cACount::ColorsAmong(W3cAWho::You, W3cAWhat::ANY);
                less_per(d, &COLORS, 1);
            },
        ),
        "Fungal Colossus" => s(
            &["This spell costs {X} less to cast, where X is the number of differently named lands you control."],
            |d, _| {
                static NAMES: W3cACount =
                    W3cACount::DistinctNames(W3cAWho::You, W3cAWhat { land: true, ..W3cAWhat::ANY });
                less_per(d, &NAMES, 1);
            },
        ),
        "Survey Mechan" => s(
            &["{10}, Sacrifice this creature: It deals 3 damage to any target. Target player draws three cards and gains 3 life. This ability costs {X} less to activate, where X is the number of differently named lands you control."],
            |d, _| {
                static NAMES: W3cACount =
                    W3cACount::DistinctNames(W3cAWho::You, W3cAWhat { land: true, ..W3cAWhat::ANY });
                let effects = vec![
                    damage(3, Recipient::Target(0)),
                    Effect::Draw { who: Who::TargetPlayer(1), n: 3 },
                    Effect::GainLife { who: Who::TargetPlayer(1), n: 3 },
                ];
                let n = activated(d, "{10}", false, vec![Filter::ANY, Filter::PLAYER], effects);
                d.activated[n].sacrifice_self = true;
                d.activated[n].w3c_d_less = Some(W3cDAmount::Per(W3cDCount::W5cPost1(&NAMES), 1));
            },
        ),
        "Sanguine Indulgence" => s(
            &[
                "This spell costs {3} less to cast if you've gained 3 or more life this turn.",
                "Return up to two target creature cards from your graveyard to your hand.",
            ],
            |d, _| {
                static GAINED: W3cACount = W3cACount::LifeGained(W3cAWho::You);
                let cond = W3cDCond::W5cPost1(W5cSmallCond::CountAtLeast(&GAINED, 3));
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::If(cond, 3));
                let card = graveyard_cards(true, Controller::You);
                d.spell = Some(up_to(vec![card, card], vec![Effect::Bounce(0), Effect::Bounce(1)]));
            },
        ),
        "Tamiyo's Logbook" => s(
            &["{5}{U}, {T}: Draw a card. This ability costs {1} less to activate for each other artifact you control."],
            |d, _| {
                static OTHERS: W3cACount = W3cACount::Permanents(
                    W3cAWho::You,
                    W3cAWhat {
                        artifact: true,
                        other: true,
                        ..W3cAWhat::ANY
                    },
                );
                let n = activated(d, "{5}{U}", true, vec![], vec![draw(1)]);
                d.activated[n].w3c_d_less = Some(W3cDAmount::Per(W3cDCount::W5cPost1(&OTHERS), 1));
            },
        ),
        "Pteramander" => s(
            &["{7}{U}: Adapt 4. This ability costs {1} less to activate for each instant and sorcery card in your graveyard."],
            |d, _| {
                static SPELLS: W3cACount = W3cACount::Cards(
                    W3cAWho::You,
                    W3cAWhat {
                        instant: true,
                        sorcery: true,
                        ..W3cAWhat::ANY
                    },
                );
                let n = activated(d, "{7}{U}", false, vec![], vec![Effect::AdaptSelf(4)]);
                d.activated[n].w3c_d_less = Some(W3cDAmount::Per(W3cDCount::W5cPost1(&SPELLS), 1));
            },
        ),
        "Starport Security" => s(
            &["{3}{W}, {T}: Tap another target creature. This ability costs {2} less to activate if you control a creature with a +1/+1 counter on it."],
            |d, _| {
                static COUNTERED: W3cACount = W3cACount::Permanents(
                    W3cAWho::You,
                    W3cAWhat {
                        creature: true,
                        plus_counter: true,
                        ..W3cAWhat::ANY
                    },
                );
                let other = Filter { other: true, ..CREATURE };
                let n = activated(d, "{3}{W}", true, vec![other], vec![Effect::Tap(0)]);
                let cond = W3cDCond::W5cPost1(W5cSmallCond::CountAtLeast(&COUNTERED, 1));
                d.activated[n].w3c_d_less = Some(W3cDAmount::If(cond, 2));
            },
        ),
        "Own the Day" => s(
            &[
                "Battlefront — This spell costs {1} less to cast for each opponent you attacked this turn.",
                "Untap all creatures that attacked this turn. After this main phase, there is an additional combat phase followed by an additional main phase.",
            ],
            |d, _| {
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::OpponentsYouAttackedThisTurn, 1));
                spell(d, vec![], vec![Effect::UntapCreaturesAttackedThisTurn, Effect::AdditionalCombatAndMain]);
            },
        ),
        "Terrific Team-Up" => s(
            &[
                "This spell costs {2} less to cast if you control a permanent with mana value 4 or greater.",
                "One or two target creatures you control each get +1/+0 until end of turn. They each deal damage equal to their power to target creature an opponent controls.",
            ],
            |d, _| {
                let cond = W3cDCond::W5cPost1(W5cSmallCond::ControlPermanentManaValueAtLeast(4));
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::If(cond, 2));
                // The opponent's creature is slot 0 (as Allies at Last's); one or two of yours after it.
                let pump = |slot| Effect::Pump { slot, power: 1, toughness: 0 };
                let bite = |from| Effect::Bite { from, to: 0 };
                let effects = vec![pump(1), pump(2), bite(1), bite(2)];
                let mut a = Ability::new(vec![OPP_CREATURE, YOUR_CREATURE, YOUR_CREATURE], effects);
                a.min_targets = Some(2);
                d.spell = Some(a);
            },
        ),
        _ => None,
    }
}

pub const W5_COST2_SCRIPTED: &[&str] = &[
    "Splinter, Hamato Yoshi",
    "Foot Ninjas",
    "Oroku Saki, Shredder Rising",
    "Waterbender Ascension",
    "Katara, Bending Prodigy",
    "North Pole Patrol",
    "Water Tribe Rallier",
    "Flexible Waterbender",
    "Foggy Swamp Vinebender",
    "Geyser Leaper",
    "Giant Koi",
    "Benevolent River Spirit",
    "Ruinous Waterbending",
    "Spirit Water Revival",
    "Silk, Web Weaver",
    "Spider-Man India",
    "Spider-UK",
    "Spiders-Man, Heroic Horde",
    "Spider-Man, Brooklyn Visionary",
    "Spider-Man, Web-Slinger",
    "Mental Modulation",
    "Swampsnare Trap",
    "Grow Extra Arms",
    "Roadside Blowout",
    "Razorlash Transmogrant",
    "Thaumaton Torpedo",
    "Nyxborn Behemoth",
    "Ice Cream Kitty",
    "Reclamation Specialist",
    "Slagdrill Scrapper",
    "Rust Harvester",
    "Earthrumbler",
    "Stomped by the Foot",
    "Vayne's Treachery",
    "Pumpkin Bombardment",
    "Magmatic Insight",
    "Rime Chill",
    "Wildvine Pummeler",
    "Fungal Colossus",
    "Survey Mechan",
    "Sanguine Indulgence",
    "Tamiyo's Logbook",
    "Pteramander",
    "Starport Security",
    "Own the Day",
    "Terrific Team-Up",
];
