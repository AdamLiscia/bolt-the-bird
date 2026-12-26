//! Cards push 5, core lane cost1: the cards its pieces unlock (bolt-core game/w5c_cost1.rs):
//! activation costs paid with objects, sneak on permanents, "Kicker—Sacrifice an artifact or
//! creature", creature-type and graveyard counts, plus cost reductions the earlier lanes' pieces
//! already price (lane D with lane post1's counts, lane meta4's object costs). Card text:
//! assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_cost1.rs (cards) and
//! tests/w5_core_cost1.rs (the pieces).
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::{
    LpHEffect, W3cBCond, W3cBEffect, W3cDAmount, W3cDCond, W3cDCount, W5cCost1Act, W5cCost1Count, W5cCost1Do,
    W5cCost1From, W5cCost1If, W5cCost1Kind, W5cM4Act, W5cM4Cost, W5cM4Kind, W5cM4Need, W5cM4Way, W5cM4What,
    W5cSmallCond,
};

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn cost(s: &str) -> ManaCost {
    ManaCost::parse(s).expect("a mana cost")
}

/// "This spell costs {N} less to cast for each ..." (lane D, any lane A count).
fn less_per(d: &mut CardDef, count: &'static N, n: u8) {
    d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::W5cPost1(count), n));
}

/// "This spell costs {N} less to cast if [a count is at least `at_least`]."
fn less_if(d: &mut CardDef, count: &'static N, at_least: i32, n: u8) {
    let cond = W3cDCond::W5cPost1(W5cSmallCond::CountAtLeast(count, at_least));
    d.mana_ext.w3c_d.reduction = Some(W3cDAmount::If(cond, n));
}

/// An activated ability with an object cost; returns its number.
fn activated_with(
    d: &mut CardDef,
    mana: &str,
    tap: bool,
    pay: W5cCost1Act,
    targets: Vec<Filter>,
    effects: Vec<Effect>,
) -> usize {
    let n = activated(d, mana, tap, targets, effects);
    d.activated[n].w5c_cost1 = Some(pay);
    n
}

fn pay(act: W5cCost1Do, from: W5cCost1From, kind: W5cCost1Kind, n: u8) -> W5cCost1Act {
    W5cCost1Act::new(act, from, kind, n)
}

/// "Sneak [cost]" on a permanent card: it enters tapped and attacking.
fn sneak(d: &mut CardDef, c: &str) {
    d.lp_pb.sneak = ManaCost::parse(c);
    d.lp_pb.w5c_cost1.sneak_enters_attacking = true;
}

fn cond(c: W3cBCond) -> &'static W3cBCond {
    Box::leak(Box::new(c))
}

fn fx(v: Vec<Effect>) -> &'static [Effect] {
    Box::leak(v.into_boxed_slice())
}

/// "If [condition], `then`; otherwise `otherwise`." (lane B, checked as it resolves).
fn branch(c: Condition, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: cond(W3cBCond::Holds(c)),
        then: fx(then),
        otherwise: fx(otherwise),
    })
}

const CREATURE_OR_PLANESWALKER_TARGET: Filter = Filter {
    planeswalkers: true,
    ..CREATURE
};

static DIFFERENT_LANDS: N = N::DistinctNames(W::You, What::LAND);

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- cost reductions from a count (lane D) ----
        "Primeval Protector" => s(
            &[
                "This spell costs {1} less to cast for each creature your opponents control.",
                "When this creature enters, put a +1/+1 counter on each other creature you control.",
            ],
            |d, _| {
                static THEIRS: N = N::Permanents(W::Opponents, What::CREATURE);
                less_per(d, &THEIRS, 1);
                let others = On::Each(W::You, What { other: true, ..What::CREATURE });
                on(d, When::Enters, vec![], vec![run(N::Fixed(1), Do::Counters(others))]);
            },
        ),
        "Cloak and Phaser" => s(
            &[
                "Strange new worlds — This spell costs {X} less to cast, where X is the number of differently named lands you control.",
                "Create two 2/2 black Romulan creature tokens. Draw two cards, then discard a card.",
            ],
            |d, t| {
                less_per(d, &DIFFERENT_LANDS, 1);
                let romulans = Effect::CreateToken { who: Who::You, def: t.grown("romulan_2_2_black"), n: 2 };
                spell(d, vec![], vec![romulans, draw(2), discard(1)]);
            },
        ),
        "Blood for the Blood God!" => s(
            &[
                "This spell costs {1} less to cast for each creature that died this turn.",
                "Discard your hand, then draw eight cards. Blood for the Blood God! deals 8 damage to each opponent. Exile Blood for the Blood God!",
            ],
            |d, _| {
                static DIED: N = N::CreaturesDied(W::Everyone, false);
                d.subsystems.w3c_a.counts_deaths = true;
                less_per(d, &DIED, 1);
                let effects = vec![Effect::YouDiscardHand, draw(8), damage(8, Recipient::EachOpponent), Effect::ExileSourceSpell];
                spell(d, vec![], effects);
            },
        ),
        "Wrath of the Bloodmane" => s(
            &[
                "This spell costs {1} less to cast if you control a legendary creature.",
                "Wrath of the Bloodmane deals 4 damage to target creature or planeswalker.",
            ],
            |d, _| {
                static LEGENDS: N = N::Permanents(W::You, What { legendary: true, ..What::CREATURE });
                less_if(d, &LEGENDS, 1, 1);
                spell(d, vec![CREATURE_OR_PLANESWALKER_TARGET], vec![damage(4, Recipient::Target(0))]);
            },
        ),
        "Dreaded Bat-Cloud" => s(&["This spell costs {3} less to cast if a creature died this turn."], |d, _| {
            static DIED: N = N::CreaturesDied(W::Everyone, false);
                d.subsystems.w3c_a.counts_deaths = true;
            less_if(d, &DIED, 1, 3);
        }),
        "Hour of Revelation" => s(
            &[
                "This spell costs {3} less to cast if there are ten or more nonland permanents on the battlefield.",
                "Destroy all nonland permanents.",
            ],
            |d, _| {
                static NONLAND: N = N::Permanents(W::Everyone, What { nonland: true, ..What::ANY });
                less_if(d, &NONLAND, 10, 3);
                spell(d, vec![], vec![Effect::LaneLpH(LpHEffect::DestroyAllNonland)]);
            },
        ),
        "Punishing Punch" => s(
            &[
                "This spell costs {2} less to cast if there are two or more creature cards in your graveyard.",
                "Target creature you control deals damage equal to twice its power to target creature an opponent controls.",
            ],
            |d, _| {
                static GRAVEYARD: N = N::Cards(W::You, What::CREATURE);
                less_if(d, &GRAVEYARD, 2, 2);
                let hit = run(N::Times(2, &N::It(Stat::Power)), Do::DamageBy(On::Slot(0), To::Slot(1)));
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![hit]);
            },
        ),
        "The Lord of the Eagles" => s(
            &["This spell costs {X} less to cast, where X is the total power of creatures you control with flying."],
            |d, _| {
                static FLIERS: N = N::Total(
                    Stat::Power,
                    W::You,
                    What { keywords: Some(Keywords::FLYING), ..What::CREATURE },
                );
                less_per(d, &FLIERS, 1);
            },
        ),
        "Orysa, Tide Choreographer" => s(
            &[
                "This spell costs {3} less to cast if creatures you control have total toughness 10 or greater.",
                "When Orysa enters, draw two cards.",
            ],
            |d, _| {
                static TOUGHNESS: N = N::Total(Stat::Toughness, W::You, What::CREATURE);
                less_if(d, &TOUGHNESS, 10, 3);
                on(d, When::Enters, vec![], vec![draw(2)]);
            },
        ),
        "Valiant Changeling" => s(
            &[
                "This spell costs {1} less to cast for each creature type among creatures you control. This effect can't reduce the amount of mana this spell costs by more than {5}.",
                "Changeling",
            ],
            |d, _| {
                static TYPES: N = N::W5cCost1(W5cCost1Count::CreatureTypesAmongYourCreatures);
                static AT_MOST_5: N = N::W5cCost1(W5cCost1Count::AtMost(&TYPES, 5));
                d.changeling = true;
                less_per(d, &AT_MOST_5, 1);
            },
        ),
        "Wilt in the Heat" => s(
            &[
                "This spell costs {2} less to cast if one or more cards left your graveyard this turn.",
                "Wilt in the Heat deals 5 damage to target creature. If that creature would die this turn, exile it instead.",
            ],
            |d, _| {
                static LEFT: N = N::W5cCost1(W5cCost1Count::CardLeftYourGraveyardThisTurn);
                less_if(d, &LEFT, 1, 2);
                spell(d, vec![CREATURE], vec![Effect::ExileIfDiesThisTurn(0), damage(5, Recipient::Target(0))]);
            },
        ),
        // ---- activation reductions (lane D) ----
        "Suus Mahna Practitioner" => s(
            &["Strange new worlds — {4}{U}, {T}: Tap target creature. This ability costs {X} less to activate, where X is the number of differently named lands you control."],
            |d, _| {
                let n = activated(d, "{4}{U}", true, vec![CREATURE], vec![Effect::Tap(0)]);
                d.activated[n].w3c_d_less = Some(W3cDAmount::Per(W3cDCount::W5cPost1(&DIFFERENT_LANDS), 1));
            },
        ),
        "Astute Terraformer" => s(
            &["Strange new worlds — {6}: This creature gets +2/+2 until end of turn. This ability costs {X} less to activate, where X is the number of differently named lands you control. Activate only once each turn."],
            |d, _| {
                let n = activated(d, "{6}", false, vec![], vec![Effect::PumpSelf { power: 2, toughness: 2 }]);
                d.activated[n].w3c_d_less = Some(W3cDAmount::Per(W3cDCount::W5cPost1(&DIFFERENT_LANDS), 1));
                d.activated[n].once_each_turn = true;
            },
        ),
        "Warp Speed" => s(
            &[
                "Lands you control enter untapped.",
                "When this enchantment enters, search your library for a basic land card or Planet card, reveal it, put it into your hand, then shuffle.",
                "Strange new worlds — {7}{U}{U}, Sacrifice this enchantment: Draw two cards. This ability costs {X} less to activate, where X is the number of differently named lands you control.",
            ],
            |d, _| {
                d.mana_ext.your_lands_enter_untapped = true;
                on(d, When::Enters, vec![], vec![search(SearchFor::LpPaBasicLandOr("Planet"), SearchTo::Hand)]);
                let n = activated(d, "{7}{U}{U}", false, vec![], vec![draw(2)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].w3c_d_less = Some(W3cDAmount::Per(W3cDCount::W5cPost1(&DIFFERENT_LANDS), 1));
            },
        ),
        // Page counters are its kind counters (`Object::kind_counters`), as Mazemind Tome's.
        "Diary of Dreams" => s(
            &[
                "Whenever you cast an instant or sorcery spell, put a page counter on this artifact.",
                "{5}, {T}: Draw a card. This ability costs {1} less to activate for each page counter on this artifact.",
            ],
            |d, _| {
                static PAGES: N = N::Source(Stat::KindCounters);
                on(d, When::YouCastInstantOrSorcery, vec![], vec![Effect::KindCounterSelf(1)]);
                let n = activated(d, "{5}", true, vec![], vec![draw(1)]);
                d.activated[n].w3c_d_less = Some(W3cDAmount::Per(W3cDCount::W5cPost1(&PAGES), 1));
            },
        ),
        // ---- additional costs ----
        "Eject the Warp Core" => s(
            &[
                "Kicker—Sacrifice an artifact or creature.",
                "Target creature gets -2/-2 until end of turn. If this spell was kicked, that creature gets -6/-6 until end of turn instead.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::W5cCost1KickerSacrificeArtifactOrCreature);
                spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -2, toughness: -2 }]);
                d.kicked_spell = Some(Ability::new(vec![CREATURE], vec![Effect::Pump { slot: 0, power: -6, toughness: -6 }]));
            },
        ),
        // The object cost as lane meta4's "[object] or pay [mana]".
        "Soaring Stoneglider" => s(
            &["As an additional cost to cast this spell, exile two cards from your graveyard or pay {1}{W}."],
            |d, _| {
                d.lp_pb.w5c_meta4.cost = Some(W5cM4Cost {
                    way: W5cM4Way::OrPay(cost("{1}{W}")),
                    what: W5cM4What::GraveyardCard(W5cM4Kind::Any),
                    act: W5cM4Act::Exile,
                    need: W5cM4Need::Count(2),
                });
            },
        ),
        // ---- activation costs paid with objects ----
        "Spark Reaper" => s(&["{3}, Sacrifice a creature or planeswalker: You gain 1 life and draw a card."], |d, _| {
            let sac = pay(W5cCost1Do::Sacrifice, W5cCost1From::Permanents, W5cCost1Kind::CreatureOrPlaneswalker, 1);
            activated_with(d, "{3}", false, sac, vec![], vec![gain(1), draw(1)]);
        }),
        "Edgar, Ancient Bloodlord" => s(
            &[
                "Whenever another creature or planeswalker you control dies, you gain 1 life.",
                "{2}, Sacrifice another creature or planeswalker: Put a +1/+1 counter on Edgar. He gains menace until end of turn.",
            ],
            |d, _| {
                for when in [When::AnotherCreatureYouControlDies, When::PlaneswalkerYouControlDies] {
                    on(d, when, vec![], vec![gain(1)]);
                }
                let sac = pay(W5cCost1Do::Sacrifice, W5cCost1From::OtherPermanents, W5cCost1Kind::CreatureOrPlaneswalker, 1);
                let grow = vec![Effect::CountersSelf { n: 1 }, Effect::GrantSelf { keywords: Keywords::MENACE }];
                activated_with(d, "{2}", false, sac, vec![], grow);
            },
        ),
        "Marwyn, the Clearcutter" => s(&["{2}, {T}, Sacrifice an artifact or land: Draw a card."], |d, _| {
            let sac = pay(W5cCost1Do::Sacrifice, W5cCost1From::Permanents, W5cCost1Kind::ArtifactOrLand, 1);
            activated_with(d, "{2}", true, sac, vec![], vec![draw(1)]);
        }),
        "Knight of the Last Breath" => s(
            &[
                "{3}, Sacrifice another nontoken creature: Create a 1/1 white and black Spirit creature token with flying.",
                "Afterlife 3",
            ],
            |d, t| {
                let sac = pay(W5cCost1Do::Sacrifice, W5cCost1From::OtherPermanents, W5cCost1Kind::NontokenCreature, 1);
                let spirit = Effect::CreateToken { who: Who::You, def: t.spirit_wb, n: 1 };
                activated_with(d, "{3}", false, sac, vec![], vec![spirit]);
                on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit_wb, n: 3 }]);
            },
        ),
        "Hostile Desert" => s(
            &[
                "{T}: Add {C}.",
                "{2}, Exile a land card from your graveyard: This land becomes a 3/4 Elemental creature until end of turn. It's still a land.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let exile = pay(W5cCost1Do::Exile, W5cCost1From::YourGraveyard, W5cCost1Kind::Land, 1);
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 3,
                    toughness: 4,
                    subtypes: &["Elemental"],
                    keywords: Keywords::NONE,
                    colors: None,
                    artifact: false,
                    all_creature_types: false,
                };
                activated_with(d, "{2}", false, exile, vec![], vec![animate]);
            },
        ),
        "Postmortem Professor" => s(
            &[
                "This creature can't block.",
                "Whenever this creature attacks, each opponent loses 1 life and you gain 1 life.",
                "{1}{B}, Exile an instant or sorcery card from your graveyard: Return this card from your graveyard to the battlefield.",
            ],
            |d, _| {
                d.cant_block = true;
                on(d, When::Attacks, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, gain(1)]);
                let exile = pay(W5cCost1Do::Exile, W5cCost1From::YourGraveyard, W5cCost1Kind::InstantOrSorcery, 1);
                let n = activated_with(d, "{1}{B}", false, exile, vec![], vec![Effect::ReturnSelfFromGraveyard]);
                d.activated[n].from_graveyard = true;
            },
        ),
        "Lys Alana Scarblade" => s(
            &["{T}, Discard an Elf card: Target creature gets -X/-X until end of turn, where X is the number of Elves you control."],
            |d, _| {
                let discard = pay(W5cCost1Do::Discard, W5cCost1From::Hand, W5cCost1Kind::Subtype("Elf"), 1);
                let elves = N::Permanents(W::You, What { subtypes: &["Elf"], ..What::ANY });
                let shrink = run(elves, Do::Pump { on: On::Slot(0), power: -1, toughness: -1 });
                activated_with(d, "", true, discard, vec![CREATURE], vec![shrink]);
            },
        ),
        "Night Soil" => s(
            &["{1}, Exile two creature cards from a single graveyard: Create a 1/1 green Saproling creature token."],
            |d, t| {
                let exile = pay(W5cCost1Do::Exile, W5cCost1From::SingleGraveyard, W5cCost1Kind::Creature, 2);
                let saproling = Effect::CreateToken { who: Who::You, def: t.saproling, n: 1 };
                activated_with(d, "{1}", false, exile, vec![], vec![saproling]);
            },
        ),
        "Halo Fountain" => s(
            &[
                "{W}, {T}, Untap a tapped creature you control: Create a 1/1 green and white Citizen creature token.",
                "{W}{W}, {T}, Untap two tapped creatures you control: Draw a card.",
                "{W}{W}{W}{W}{W}, {T}, Untap fifteen tapped creatures you control: You win the game.",
            ],
            |d, t| {
                let untap = |n| pay(W5cCost1Do::Untap, W5cCost1From::Permanents, W5cCost1Kind::TappedCreature, n);
                let citizen = Effect::CreateToken { who: Who::You, def: t.citizen, n: 1 };
                activated_with(d, "{W}", true, untap(1), vec![], vec![citizen]);
                activated_with(d, "{W}{W}", true, untap(2), vec![], vec![draw(1)]);
                activated_with(d, "{W}{W}{W}{W}{W}", true, untap(15), vec![], vec![Effect::WinTheGame]);
            },
        ),
        "Key to the Side-Door" => s(
            &[
                "{2}, {T}: Target creature can't be blocked this turn.",
                "{1}, {T}, Discard a legendary card with the same name as a legendary permanent you control: Draw two cards.",
            ],
            |d, _| {
                activated(d, "{2}", true, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
                let discard = pay(W5cCost1Do::Discard, W5cCost1From::Hand, W5cCost1Kind::LegendaryNamedLikeYourLegendary, 1);
                activated_with(d, "{1}", true, discard, vec![], vec![draw(2)]);
            },
        ),
        "Daniels, Temporal Agent" => s(
            &[
                "When Daniels enters, return target creature card from your graveyard to your hand.",
                "{2}, Put this card from your graveyard on the bottom of your library: You gain 2 life.",
            ],
            |d, _| {
                on(d, When::Enters, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]);
                let bottom = pay(W5cCost1Do::Bottom, W5cCost1From::This, W5cCost1Kind::Any, 1);
                let n = activated_with(d, "{2}", false, bottom, vec![], vec![gain(2)]);
                d.activated[n].from_graveyard = true;
            },
        ),
        // ---- sneak on permanents ----
        "Donatello, Gadget Master" => s(
            &[
                "Sneak {1}{U}",
                "Whenever Donatello deals combat damage to a player, create a token that's a copy of target artifact you control.",
            ],
            |d, _| {
                sneak(d, "{1}{U}");
                let yours = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    artifacts: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                let copy = Effect::CopyToken { slot: Some(0), haste_and_sacrifice: false, extra_subtype: None };
                on(d, When::DealsCombatDamageToPlayer, vec![yours], vec![copy]);
            },
        ),
        "Raphael, the Nightwatcher" => s(
            &["Sneak {1}{R}{R}", "Attacking creatures you control have double strike."],
            |d, _| {
                sneak(d, "{1}{R}{R}");
                static_on(d, Scope::YourAttackingCreatures, false, Keywords::DOUBLE_STRIKE);
            },
        ),
        "Karai, Future of the Foot" => s(
            &[
                "Sneak {2}{W}{B}",
                "Whenever Karai deals combat damage to a player, return target creature card from your graveyard to your hand. If her sneak cost was paid this turn, instead return that card to the battlefield.",
            ],
            |d, _| {
                sneak(d, "{2}{W}{B}");
                let paid = Condition::W5cCost1(W5cCost1If::SneakCostPaidThisTurn);
                let back = branch(paid, vec![Effect::Reanimate(0)], vec![Effect::Bounce(0)]);
                on(d, When::DealsCombatDamageToPlayer, vec![graveyard_cards(true, Controller::You)], vec![back]);
            },
        ),
        "Leonardo, Leader in Blue" => s(
            &[
                "Sneak {3}{W}{W}",
                "When Leonardo enters, if his sneak cost was paid, creatures you control get +2/+0 until end of turn.",
                "{1}{W}: Leonardo gains first strike until end of turn.",
            ],
            |d, _| {
                sneak(d, "{3}{W}{W}");
                let paid = Condition::W5cCost1(W5cCost1If::SneakCostPaid);
                conditional(d, When::Enters, paid, vec![], vec![Effect::PumpAll { who: Who::You, power: 2, toughness: 0 }]);
                activated(d, "{1}{W}", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::FIRST_STRIKE }]);
            },
        ),
        "Shredder, Unrelenting" => s(
            &[
                "Sneak {3}{B}",
                "Whenever Shredder enters or attacks, another target creature you control gains deathtouch until end of turn.",
            ],
            |d, _| {
                sneak(d, "{3}{B}");
                let other = Filter { other: true, ..YOUR_CREATURE };
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![other], vec![Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH }]);
                }
            },
        ),
        "Turncoat Kunoichi" => s(
            &[
                "Sneak {2}{W}{B}",
                "When this creature enters, choose target creature an opponent controls. Exile that creature until this creature leaves the battlefield. If this creature's sneak cost was paid, instead exile the chosen creature.",
            ],
            |d, _| {
                sneak(d, "{2}{W}{B}");
                let paid = Condition::W5cCost1(W5cCost1If::SneakCostPaid);
                let exile = branch(paid, vec![Effect::Exile(0)], vec![Effect::ExileUntilSourceLeaves(0)]);
                on(d, When::Enters, vec![OPP_CREATURE], vec![exile]);
            },
        ),
        _ => None,
    }
}

pub const W5_COST1_SCRIPTED: &[&str] = &[
    "Primeval Protector",
    "Cloak and Phaser",
    "Blood for the Blood God!",
    "Wrath of the Bloodmane",
    "Dreaded Bat-Cloud",
    "Hour of Revelation",
    "Punishing Punch",
    "The Lord of the Eagles",
    "Orysa, Tide Choreographer",
    "Valiant Changeling",
    "Wilt in the Heat",
    "Suus Mahna Practitioner",
    "Astute Terraformer",
    "Warp Speed",
    "Diary of Dreams",
    "Eject the Warp Core",
    "Soaring Stoneglider",
    "Spark Reaper",
    "Edgar, Ancient Bloodlord",
    "Marwyn, the Clearcutter",
    "Knight of the Last Breath",
    "Hostile Desert",
    "Postmortem Professor",
    "Lys Alana Scarblade",
    "Night Soil",
    "Halo Fountain",
    "Key to the Side-Door",
    "Daniels, Temporal Agent",
    "Donatello, Gadget Master",
    "Raphael, the Nightwatcher",
    "Karai, Future of the Foot",
    "Leonardo, Leader in Blue",
    "Shredder, Unrelenting",
    "Turncoat Kunoichi",
];
