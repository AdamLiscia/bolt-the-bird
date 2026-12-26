//! Cards push 5, core lane branch: the cards its pieces unlock (bolt-core game/w5c_branch.rs):
//! "if X, Y" / "otherwise" branches on what happened this turn, on the source spell and on a
//! target, optional sacrifices on resolution ("you may sacrifice ... If/When you do"), returns
//! with "if you can't", and the top card to the battlefield or the hand. Card text:
//! assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_branch.rs (cards) and
//! tests/w5_core_branch.rs (the pieces).
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cAWhat, W3cAWho as W,
};
use bolt_core::{
    G13Effect, LpPbEffect, S13Effect, W3cBAct, W3cBCond, W3cBEffect, W3cBWho, W5cBranchEffect, W5cBranchIf,
    W5cBranchKinds, W5cBranchSlot, W5cBranchTest, W5cBranchTo, W5cSmallKinds,
};

fn lane(e: W5cBranchEffect) -> Effect {
    Effect::LaneW5cBranch(e)
}

fn cond(c: W5cBranchIf) -> Condition {
    Condition::W5cBranch(c)
}

/// The card uses this lane's pieces (turns its tracking on).
fn mine(d: &mut CardDef) {
    d.lp_pb.w5c_branch.on = true;
}

fn is(c: W5cBranchIf) -> W5cBranchTest {
    W5cBranchTest::Is(c)
}

fn slot(s: u8, check: W5cBranchSlot) -> W5cBranchTest {
    W5cBranchTest::Slot(s, check)
}

fn not(t: W5cBranchTest) -> W5cBranchTest {
    W5cBranchTest::Not(Box::leak(Box::new(t)))
}

/// "If `test`, `then`. Otherwise, `otherwise`."
fn branch(test: W5cBranchTest, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    lane(W5cBranchEffect::If {
        test: Box::leak(Box::new(test)),
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

/// "You may [choose]. If you do, `then`. If you don't, `otherwise`." (lane B's `May`).
fn may_then(then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::May {
        who: W3cBWho::You,
        act: W3cBAct::Choose,
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

/// "You may sacrifice a [kinds]. If you do (or "When you do"), `then`." Nothing is asked without
/// one to sacrifice.
fn may_sacrifice(kinds: W5cBranchKinds, then: Vec<Effect>) -> Effect {
    let mut yes = vec![lane(W5cBranchEffect::SacrificeOne(kinds))];
    yes.extend(then);
    branch(
        is(W5cBranchIf::CanSacrifice(kinds)),
        vec![may_then(yes, vec![])],
        vec![],
    )
}

fn kinds() -> W5cBranchKinds {
    W5cBranchKinds::ANY
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn lose(n: i32) -> Effect {
    Effect::LoseLife { who: Who::You, n }
}

fn mill(n: u8) -> Effect {
    Effect::Mill { who: Who::You, n }
}

fn token(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

/// "{cost}: Return this card from your graveyard to the battlefield with a finality counter on
/// it. Activate only if [c]."
fn finality_return(d: &mut CardDef, cost: &str, c: W5cBranchIf) {
    let n = activated(
        d,
        cost,
        false,
        vec![],
        vec![lane(W5cBranchEffect::ReturnSourceWithFinality)],
    );
    d.activated[n].from_graveyard = true;
    d.activated[n].lpa_only_if = Some(cond(c));
}

/// "Station" (CR 702.184), as w3_s10's.
fn station(d: &mut CardDef, at: u8) {
    let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
    d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
    d.activated[n].sorcery = true;
    d.activated[n].amount_from_victim_power = true;
    d.station_creature_at = at;
}

/// A static "+P/+T for each" on this object (as w3_s14's `self_scale`).
fn self_scale(d: &mut CardDef, scale: Scale, power: i32, toughness: i32) {
    static_on(d, Scope::This, false, Keywords::NONE);
    let st = d.statics.last_mut().expect("just added");
    st.power = power;
    st.toughness = toughness;
    st.scale = Some(scale);
}

/// The top card of your library: if it's one of `kinds`, you may put it onto the battlefield (`to`);
/// if you don't, it goes to your hand.
fn top_may_else_hand(kinds: W5cBranchKinds, to: W5cBranchTo) -> Effect {
    let hand = lane(W5cBranchEffect::TopTo(W5cBranchTo::Hand));
    branch(
        is(W5cBranchIf::TopOfLibrary(kinds)),
        vec![may_then(vec![lane(W5cBranchEffect::TopTo(to))], vec![hand])],
        vec![hand],
    )
}

/// "Defender ... can attack as though it didn't have defender" while `c` (lane post1's piece).
fn attacks_despite_defender_if(d: &mut CardDef, c: W5cBranchIf) {
    d.lp_pb.w5c_post1.attacks_despite_defender_if = Some(cond(c));
}

const ARTIFACT_OR_CREATURE: Filter = Filter {
    artifacts: true,
    ..CREATURE
};

const ARTIFACT_ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    artifacts: true,
    enchantments: true,
    ..Filter::ANY
};

const ARTIFACT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    artifacts: true,
    ..Filter::ANY
};

const ATTACKING: Filter = Filter {
    attacking: true,
    ..CREATURE
};

const ART: W5cBranchKinds = W5cBranchKinds {
    artifact: true,
    ..W5cBranchKinds::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- what happened this turn ----
        "Miles O'Brien, Transporter Ops" => s(
            &[
                "When Miles O'Brien enters, return up to one other target creature or artifact you control to its owner's hand.",
                "At the beginning of each end step, if a permanent was returned to your hand from the battlefield this turn, draw a card.",
            ],
            |d, _| {
                mine(d);
                let other = Filter {
                    other: true,
                    controller: Controller::You,
                    ..ARTIFACT_OR_CREATURE
                };
                d.triggers.push(Trigger {
                    when: When::Enters,
                    ability: up_to(vec![other], vec![Effect::Bounce(0)]),
                });
                let returned = cond(W5cBranchIf::ReturnedToYourHandThisTurn);
                conditional(d, When::EndStep { your_turn_only: false }, returned, vec![], vec![draw(1)]);
            },
        ),
        "Sulu, Space Swashbuckler" => s(
            &["Whenever Sulu becomes tapped, if an Equipment or Spacecraft entered the battlefield under your control this turn, draw a card."],
            |d, _| {
                mine(d);
                d.keywords = d.keywords.with(Keywords::FIRST_STRIKE);
                let gear = W5cBranchKinds {
                    subtypes: &["Equipment", "Spacecraft"],
                    ..kinds()
                };
                let c = cond(W5cBranchIf::EnteredUnderYouThisTurn(gear));
                conditional(d, When::BecomesTapped, c, vec![], vec![draw(1)]);
            },
        ),
        "Targ Wrangler" => s(
            &["At the beginning of your end step, if this creature attacked this turn, sacrifice a nonland permanent."],
            |d, _| {
                mine(d);
                d.keywords = d.keywords.with(Keywords::MENACE);
                let nonland = W5cBranchKinds { nonland: true, ..kinds() };
                let c = cond(W5cBranchIf::SourceAttackedThisTurn);
                let sac = lane(W5cBranchEffect::SacrificeOne(nonland));
                conditional(d, When::EndStep { your_turn_only: true }, c, vec![], vec![sac]);
            },
        ),
        // Mode 2's "if" is checked as it resolves (not an intervening "if").
        "Federation Field Medic" => s(
            &[
                "When this creature enters, choose one \u{2014}",
                "\u{2022} Put a +1/+1 counter on target creature. It gains vigilance until end of turn.",
                "\u{2022} Draw a card if you control a permanent with a counter on it.",
            ],
            |d, _| {
                mine(d);
                d.keywords = d.keywords.with(Keywords::VIGILANCE);
                let vigilance = Effect::Grant { slot: 0, keywords: Keywords::VIGILANCE };
                let counter = Ability::new(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, vigilance]);
                let draw_if = branch(is(W5cBranchIf::ControlPermanentWithCounter), vec![draw(1)], vec![]);
                let mut enters = Ability::new(vec![], vec![]);
                enters.modes = vec![counter, Ability::new(vec![], vec![draw_if])];
                d.triggers.push(Trigger { when: When::Enters, ability: enters });
            },
        ),
        // The mill and pick as Something Worth Saving's (w3_s8).
        "First Contact" => s(
            &["Mill four cards. You may put a permanent card from among them into your hand. If this spell is the first spell you've cast this game, you gain 2 life."],
            |d, _| {
                mine(d);
                let first = branch(is(W5cBranchIf::FirstSpellThisGame), vec![gain(2)], vec![]);
                spell(d, vec![], vec![Effect::LaneS13(S13Effect::MillMayReturnPermanent(4)), first]);
            },
        ),
        "Proctor of Potential" => s(
            &[
                "Whenever this creature or another creature you control enters, surveil 1.",
                "{W}{U}: Return this card from your graveyard to the battlefield with a finality counter on it. Activate only if you've scried or surveilled this turn.",
            ],
            |d, _| {
                mine(d);
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 1 }]);
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::Surveil { n: 1 }]);
                finality_return(d, "{W}{U}", W5cBranchIf::ScriedOrSurveilledThisTurn);
            },
        ),
        "Desperate Futurescribe" => s(
            &["At the beginning of combat on your turn, another target creature you control gets +1/+1 until end of turn. If you've scried or surveilled this turn, put a +1/+1 counter on that creature instead."],
            |d, _| {
                mine(d);
                d.keywords = d.keywords.with(Keywords::FLYING);
                let another = Filter { other: true, ..YOUR_CREATURE };
                let pump = Effect::Pump { slot: 0, power: 1, toughness: 1 };
                let counter = Effect::Counters { slot: 0, n: 1 };
                let e = branch(is(W5cBranchIf::ScriedOrSurveilledThisTurn), vec![counter], vec![pump]);
                on(d, When::BeginCombatYourTurn, vec![another], vec![e]);
            },
        ),
        // Attacking despite defender is lane post1's piece, with this lane's condition.
        "Surveillance Phantasm" => s(
            &[
                "As long as you've scried or surveilled this turn, this creature can attack as though it didn't have defender.",
                "{3}{U}: Surveil 1.",
            ],
            |d, _| {
                mine(d);
                d.keywords = d.keywords.with(Keywords::DEFENDER).with(Keywords::FLYING).with(Keywords::VIGILANCE);
                attacks_despite_defender_if(d, W5cBranchIf::ScriedOrSurveilledThisTurn);
                activated(d, "{3}{U}", false, vec![], vec![Effect::Surveil { n: 1 }]);
            },
        ),
        "Mechan Shieldmate" => s(
            &["As long as an artifact entered the battlefield under your control this turn, this creature can attack as though it didn't have defender."],
            |d, _| {
                mine(d);
                d.keywords = d.keywords.with(Keywords::DEFENDER);
                attacks_despite_defender_if(d, W5cBranchIf::EnteredUnderYouThisTurn(ART));
            },
        ),
        // Prowess as Lightshell Duo's (scripts.rs).
        "Grim Repriser" => s(
            &[
                "Prowess",
                "{B}{R}: Return this card from your graveyard to the battlefield with a finality counter on it. Activate only if an opponent has been dealt noncombat damage this turn.",
            ],
            |d, _| {
                mine(d);
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                finality_return(d, "{B}{R}", W5cBranchIf::OpponentDealtNoncombatThisTurn);
            },
        ),
        "Iron Man, Master of Machines" => s(
            &[
                "Iron Man gets +1/+0 for each other artifact you control.",
                "Whenever Iron Man attacks, if an artifact entered the battlefield under your control this turn, draw a card.",
            ],
            |d, _| {
                mine(d);
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::VIGILANCE);
                static OTHER_ARTIFACTS: N = N::Permanents(W::You, W3cAWhat { artifact: true, other: true, ..W3cAWhat::ANY });
                self_scale(d, Scale::W3cA(&OTHER_ARTIFACTS), 1, 0);
                let c = cond(W5cBranchIf::EnteredUnderYouThisTurn(ART));
                conditional(d, When::Attacks, c, vec![], vec![draw(1)]);
            },
        ),
        // The flicker as Chief Kyle's (trc_ta).
        "Ennis, Debate Moderator" => s(
            &[
                "When Ennis enters, exile up to one other target creature you control. Return that card to the battlefield under its owner's control at the beginning of the next end step.",
                "At the beginning of your end step, if one or more cards were put into exile this turn, put a +1/+1 counter on Ennis.",
            ],
            |d, _| {
                mine(d);
                let another = Filter { other: true, ..YOUR_CREATURE };
                d.triggers.push(Trigger {
                    when: When::Enters,
                    ability: up_to(vec![another], vec![Effect::Flicker(0)]),
                });
                let c = cond(W5cBranchIf::CardsExiledThisTurn);
                conditional(d, When::EndStep { your_turn_only: true }, c, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Living History" => s(
            &[
                "When this enchantment enters, create a 2/2 red and white Spirit creature token.",
                "Whenever you attack, if a card left your graveyard this turn, target attacking creature gets +2/+0 until end of turn.",
            ],
            |d, t| {
                mine(d);
                on(d, When::Enters, vec![], vec![token(t.grown("spirit_2_2_red_white"), 1)]);
                let c = cond(W5cBranchIf::CardLeftYourGraveyardThisTurn);
                let pump = Effect::Pump { slot: 0, power: 2, toughness: 0 };
                conditional(d, When::YouAttack, c, vec![ATTACKING], vec![pump]);
            },
        ),
        "Primary Research" => s(
            &[
                "When this enchantment enters, return target nonland permanent card with mana value 3 or less from your graveyard to the battlefield.",
                "At the beginning of your end step, if a card left your graveyard this turn, draw a card.",
            ],
            |d, _| {
                mine(d);
                let card = Filter {
                    permanent_cards: true,
                    nonland_cards: true,
                    max_mana_value: Some(3),
                    ..graveyard_cards(false, Controller::You)
                };
                on(d, When::Enters, vec![card], vec![Effect::Reanimate(0)]);
                let c = cond(W5cBranchIf::CardLeftYourGraveyardThisTurn);
                conditional(d, When::EndStep { your_turn_only: true }, c, vec![], vec![draw(1)]);
            },
        ),
        "West Wind Avatar" => s(
            &[
                "Whenever this creature enters or attacks, you may sacrifice a token or a land. If you do, you gain 3 life.",
                "Disappear \u{2014} At the beginning of your end step, if a permanent left the battlefield under your control this turn, draw a card.",
            ],
            |d, _| {
                mine(d);
                d.keywords = d.keywords.with(Keywords::TRAMPLE);
                let token_or_land = W5cBranchKinds { token: true, land: true, ..kinds() };
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![may_sacrifice(token_or_land, vec![gain(3)])]);
                }
                conditional(d, When::EndStep { your_turn_only: true }, Condition::W3cFRevolt, vec![], vec![draw(1)]);
            },
        ),
        // ---- the source spell ----
        "Moment of Glory" => s(
            &[
                "Put a +1/+1 counter on target creature you control. If this spell was cast from a graveyard, also put a +1/+1 counter on each other creature you control.",
                "Flashback {4}{W}",
            ],
            |d, _| {
                mine(d);
                d.flashback = ManaCost::parse("{4}{W}");
                let others = W3cAEffect::Run(
                    N::Fixed(1),
                    Do::Counters(On::EachBut(0, W::You, W3cAWhat::CREATURE)),
                )
                .effect();
                let also = branch(is(W5cBranchIf::CastFromGraveyard), vec![others], vec![]);
                spell(d, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, also]);
            },
        ),
        "Antiquities on the Loose" => s(
            &[
                "Create two 2/2 red and white Spirit creature tokens. Then if this spell was cast from anywhere other than your hand, put a +1/+1 counter on each Spirit you control.",
                "Flashback {4}{W}{W}",
            ],
            |d, t| {
                mine(d);
                d.flashback = ManaCost::parse("{4}{W}{W}");
                let spirits = W3cAEffect::Run(N::Fixed(1), Do::Counters(On::Each(W::You, W3cAWhat::sub(&["Spirit"])))).effect();
                let then = branch(is(W5cBranchIf::CastNotFromHand), vec![spirits], vec![]);
                spell(d, vec![], vec![token(t.grown("spirit_2_2_red_white"), 2), then]);
            },
        ),
        // ---- a target, checked before it's moved ("its mana value was") ----
        // The draw names the creature's controller as it last existed (lane A's `W::Slot`).
        "Prophesied End" => s(
            &["Destroy target creature. If it wasn't attacking, its controller draws a card."],
            |d, _| {
                mine(d);
                let destroy = W3cAEffect::Destroy(On::Slot(0)).effect();
                let they_draw = W3cAEffect::Run(N::Fixed(1), Do::Draw(W::Slot(0))).effect();
                let e = branch(
                    not(slot(0, W5cBranchSlot::Attacking)),
                    vec![destroy, they_draw],
                    vec![destroy],
                );
                spell(d, vec![CREATURE], vec![e]);
            },
        ),
        "Budding Insurgent" => s(
            &["Sacrifice this creature: Destroy target artifact or enchantment. If that permanent was a legendary enchantment, draw a card. Activate only as a sorcery."],
            |d, _| {
                mine(d);
                d.keywords = d.keywords.with(Keywords::VIGILANCE);
                let e = branch(
                    slot(0, W5cBranchSlot::LegendaryEnchantment),
                    vec![Effect::Destroy(0), draw(1)],
                    vec![Effect::Destroy(0)],
                );
                let n = activated(d, "", false, vec![ARTIFACT_ENCHANTMENT], vec![e]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Tainted Treats" => s(
            &["Destroy target artifact or creature. If its mana value was 4 or less, create a Food token."],
            |d, t| {
                mine(d);
                let e = branch(
                    slot(0, W5cBranchSlot::ManaValueAtMost(4)),
                    vec![Effect::Destroy(0), token(t.food, 1)],
                    vec![Effect::Destroy(0)],
                );
                spell(d, vec![ARTIFACT_OR_CREATURE], vec![e]);
            },
        ),
        "Seedship Impact" => s(
            &["Destroy target artifact or enchantment. If its mana value was 2 or less, create a Lander token."],
            |d, t| {
                mine(d);
                let e = branch(
                    slot(0, W5cBranchSlot::ManaValueAtMost(2)),
                    vec![Effect::Destroy(0), token(t.lander, 1)],
                    vec![Effect::Destroy(0)],
                );
                spell(d, vec![ARTIFACT_ENCHANTMENT], vec![e]);
            },
        ),
        "Wakandan Royal Guard" => s(
            &["When this creature enters, put a +1/+1 counter on target creature. If that creature is another Hero, put two +1/+1 counters on it instead."],
            |d, _| {
                mine(d);
                d.keywords = d.keywords.with(Keywords::VIGILANCE);
                let e = branch(
                    slot(0, W5cBranchSlot::OtherWithSubtype("Hero")),
                    vec![Effect::Counters { slot: 0, n: 2 }],
                    vec![Effect::Counters { slot: 0, n: 1 }],
                );
                on(d, When::Enters, vec![CREATURE], vec![e]);
            },
        ),
        // The Cat check is lane B's `SlotHasSubtype`.
        "Ingenious Leonin" => s(
            &["{3}{W}: Put a +1/+1 counter on another target attacking creature you control. If that creature is a Cat, it gains first strike until end of turn."],
            |d, _| {
                mine(d);
                let another = Filter { other: true, attacking: true, ..YOUR_CREATURE };
                let first_strike = Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE };
                let cat = Effect::LaneW3cB(W3cBEffect::If {
                    cond: &W3cBCond::SlotHasSubtype { slot: 0, sub: "Cat" },
                    then: vec![first_strike].leak(),
                    otherwise: &[],
                });
                activated(d, "{3}{W}", false, vec![another], vec![Effect::Counters { slot: 0, n: 1 }, cat]);
            },
        ),
        // ---- library and graveyard ----
        "Risen Reef" => s(
            &["Whenever this creature or another Elemental you control enters, look at the top card of your library. If it's a land card, you may put it onto the battlefield tapped. If you don't put the card onto the battlefield, put it into your hand."],
            |d, _| {
                mine(d);
                let land = W5cBranchKinds { land: true, ..kinds() };
                let e = top_may_else_hand(land, W5cBranchTo::BattlefieldTapped);
                on(d, When::Enters, vec![], vec![e]);
                on(d, When::AnotherYouControlEntersWithSubtype("Elemental"), vec![], vec![e]);
            },
        ),
        // The reveal isn't modelled.
        "Matter Reshaper" => s(
            &["When this creature dies, reveal the top card of your library. You may put that card onto the battlefield if it's a permanent card with mana value 3 or less. Otherwise, put that card into your hand."],
            |d, _| {
                mine(d);
                let small = W5cBranchKinds { permanent: true, mv_at_most: Some(3), ..kinds() };
                on(d, When::Dies, vec![], vec![top_may_else_hand(small, W5cBranchTo::Battlefield)]);
            },
        ),
        "Temporal Conqueror" => s(
            &["When this creature enters, mill three cards. Then return a land card from your graveyard to your hand. If you can't, create a Treasure token."],
            |d, t| {
                mine(d);
                let land = W5cBranchKinds { land: true, ..kinds() };
                let back = lane(W5cBranchEffect::ReturnCardElse {
                    kinds: land,
                    otherwise: vec![token(t.treasure, 1)].leak(),
                });
                on(d, When::Enters, vec![], vec![mill(3), back]);
            },
        ),
        "Roots of Wisdom" => s(
            &["Mill three cards, then return a land card or Elf card from your graveyard to your hand. If you can't, draw a card."],
            |d, _| {
                mine(d);
                let land_or_elf = W5cBranchKinds { land: true, subtypes: &["Elf"], ..kinds() };
                let back = lane(W5cBranchEffect::ReturnCardElse { kinds: land_or_elf, otherwise: vec![draw(1)].leak() });
                spell(d, vec![], vec![mill(3), back]);
            },
        ),
        // ---- optional and mandatory sacrifices on resolution ----
        // The search as Ignite the Beacon's (w5_z3); the reveal isn't modelled.
        "Entrust the Spark" => s(
            &["You may sacrifice a planeswalker. If you do, search your library for a planeswalker card, put it onto the battlefield, then shuffle."],
            |d, _| {
                mine(d);
                let walker = W5cBranchKinds { planeswalker: true, ..kinds() };
                let find = Effect::Search {
                    what: SearchFor::W5cSmallAnyOf(W5cSmallKinds { planeswalker: true, ..W5cSmallKinds::default() }),
                    to: SearchTo::Battlefield { tapped: false },
                    n: 1,
                    kicked_n: None,
                };
                spell(d, vec![], vec![may_sacrifice(walker, vec![find])]);
            },
        ),
        "Larval Scoutlander" => s(
            &[
                "When this Spacecraft enters, you may sacrifice a land or Lander. If you do, search your library for up to two basic land cards, put them onto the battlefield tapped, then shuffle.",
                "Station",
                "7+ | Flying",
            ],
            |d, _| {
                mine(d);
                let land_or_lander = W5cBranchKinds { land: true, subtypes: &["Lander"], ..kinds() };
                let find = Effect::Search {
                    what: SearchFor::BasicLand,
                    to: SearchTo::Battlefield { tapped: true },
                    n: 2,
                    kicked_n: None,
                };
                on(d, When::Enters, vec![], vec![may_sacrifice(land_or_lander, vec![find])]);
                station(d, 7);
                d.keywords = d.keywords.with(Keywords::FLYING);
            },
        ),
        // "When you do": trigger 1, a reflexive trigger (CR 603.12).
        "Winter, Tormented Loner" => s(
            &[
                "When Winter enters, you may sacrifice a creature or planeswalker. When you do, each opponent sacrifices a creature of their choice.",
                "Winter gets +1/+0 for each creature and planeswalker card in your graveyard.",
            ],
            |d, _| {
                mine(d);
                let victim = W5cBranchKinds { creature: true, planeswalker: true, ..kinds() };
                on(d, When::Enters, vec![], vec![may_sacrifice(victim, vec![Effect::Reflexive(1)])]);
                let each = Effect::SacrificeCreatures { who: Who::EachOpponent, n: 1 };
                on(d, When::Never, vec![], vec![each]);
                static CARDS: N = N::Cards(W::You, W3cAWhat { creature: true, planeswalker: true, ..W3cAWhat::ANY });
                self_scale(d, Scale::W3cA(&CARDS), 1, 0);
            },
        ),
        "General Traag, Heart of Stone" => s(
            &["When General Traag enters, you may sacrifice another artifact. When you do, General Traag deals 4 damage to target creature."],
            |d, _| {
                mine(d);
                d.keywords = d.keywords.with(Keywords::TRAMPLE);
                let another = W5cBranchKinds { artifact: true, other: true, ..kinds() };
                on(d, When::Enters, vec![], vec![may_sacrifice(another, vec![Effect::Reflexive(1)])]);
                on(d, When::Never, vec![CREATURE], vec![damage(4, Recipient::Target(0))]);
            },
        ),
        "Gastal Blockbuster" => s(
            &["When this creature enters, you may sacrifice a creature or Vehicle. When you do, destroy target artifact an opponent controls."],
            |d, _| {
                mine(d);
                let victim = W5cBranchKinds { creature: true, subtypes: &["Vehicle"], ..kinds() };
                on(d, When::Enters, vec![], vec![may_sacrifice(victim, vec![Effect::Reflexive(1)])]);
                let theirs = Filter { controller: Controller::Opponent, ..ARTIFACT };
                on(d, When::Never, vec![theirs], vec![Effect::Destroy(0)]);
            },
        ),
        "Selfcraft Mechan" => s(
            &["When this creature enters, you may sacrifice an artifact. When you do, put a +1/+1 counter on target creature and draw a card."],
            |d, _| {
                mine(d);
                on(d, When::Enters, vec![], vec![may_sacrifice(ART, vec![Effect::Reflexive(1)])]);
                on(d, When::Never, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, draw(1)]);
            },
        ),
        "Xathrid Demon" => s(
            &["At the beginning of your upkeep, sacrifice a creature other than this creature, then each opponent loses life equal to the sacrificed creature's power. If you can't sacrifice a creature, tap this creature and you lose 7 life."],
            |d, _| {
                mine(d);
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::TRAMPLE);
                let other = W5cBranchKinds { creature: true, other: true, ..kinds() };
                let e = branch(
                    is(W5cBranchIf::CanSacrifice(other)),
                    vec![
                        lane(W5cBranchEffect::SacrificeOne(other)),
                        lane(W5cBranchEffect::OpponentsLoseSacrificedPower),
                    ],
                    vec![Effect::TapSelf, lose(7)],
                );
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![e]);
            },
        ),
        "Gowron, Eager for Battle" => s(
            &[
                "Whenever another creature dies, put a +1/+1 counter on Gowron.",
                "Sacrifice another creature: Gowron gains trample until end of turn. If you sacrificed a Klingon this way, you draw a card and lose 1 life.",
            ],
            |d, _| {
                mine(d);
                d.lp_pb.w5c_branch.watch_subtypes = &["Klingon"];
                on(d, When::AnotherCreatureDies, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let klingon = branch(W5cBranchTest::ExtraHadSubtype("Klingon"), vec![draw(1), lose(1)], vec![]);
                let trample = Effect::GrantSelf { keywords: Keywords::TRAMPLE };
                let n = activated(d, "", false, vec![], vec![trample, klingon]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].victim_in_extra = true;
            },
        ),
        "Quickling" => s(
            &["When this creature enters, sacrifice it unless you return another creature you control to its owner's hand."],
            |d, _| {
                mine(d);
                d.keywords = d.keywords.with(Keywords::FLASH).with(Keywords::FLYING);
                let another = W5cBranchKinds { creature: true, other: true, ..kinds() };
                let back = lane(W5cBranchEffect::ReturnOne(another));
                let e = branch(
                    is(W5cBranchIf::Control(another)),
                    vec![may_then(vec![back], vec![Effect::SacrificeSource])],
                    vec![Effect::SacrificeSource],
                );
                on(d, When::Enters, vec![], vec![e]);
            },
        ),
        "Demon Wall" => s(
            &[
                "As long as this creature has a counter on it, it can attack as though it didn't have defender.",
                "{5}{B}: Put two +1/+1 counters on this creature.",
            ],
            |d, _| {
                mine(d);
                d.keywords = d.keywords.with(Keywords::DEFENDER).with(Keywords::MENACE);
                attacks_despite_defender_if(d, W5cBranchIf::SourceHasACounter);
                activated(d, "{5}{B}", false, vec![], vec![Effect::CountersSelf { n: 2 }]);
            },
        ),
        // The additional cost as Deadly Dispute's (blc_c); the sacrificed permanent is the spell's
        // `extra`.
        "Hellish Sideswipe" => s(
            &[
                "As an additional cost to cast this spell, sacrifice an artifact or creature.",
                "Destroy target creature or Vehicle. If the sacrificed permanent was a Vehicle, draw a card.",
            ],
            |d, _| {
                mine(d);
                d.lp_pb.w5c_branch.watch_subtypes = &["Vehicle"];
                d.extra_cost = Some(ExtraCost::SacrificeArtifactOrCreature);
                let creature_or_vehicle = Filter { artifacts: true, grpc_creature_or_vehicle: true, ..CREATURE };
                let vehicle = branch(W5cBranchTest::ExtraHadSubtype("Vehicle"), vec![draw(1)], vec![]);
                spell(d, vec![creature_or_vehicle], vec![Effect::Destroy(0), vehicle]);
            },
        ),
        // A graveyard card can't be kept from exile here, so "exiled this way" is the target's kind.
        "Deathgorge Scavenger" => s(
            &["Whenever this creature enters or attacks, you may exile target card from a graveyard. If a creature card is exiled this way, you gain 2 life. If a noncreature card is exiled this way, this creature gets +1/+1 until end of turn."],
            |d, _| {
                mine(d);
                let e = branch(
                    slot(0, W5cBranchSlot::Creature),
                    vec![Effect::Exile(0), gain(2)],
                    vec![Effect::Exile(0), Effect::PumpSelf { power: 1, toughness: 1 }],
                );
                for when in [When::Enters, When::Attacks] {
                    may(d, when, vec![graveyard_cards(false, Controller::Any)], vec![e]);
                }
            },
        ),
        "Sold Out" => s(
            &["Exile target creature. If it was dealt damage this turn, create a Clue token."],
            |d, t| {
                mine(d);
                let e = branch(
                    slot(0, W5cBranchSlot::DealtDamageThisTurn),
                    vec![Effect::Exile(0), token(t.clue, 1)],
                    vec![Effect::Exile(0)],
                );
                spell(d, vec![CREATURE], vec![e]);
            },
        ),
        // The draw names the creature's controller as it last existed (lane A's `W::Slot`).
        "Faller's Faithful" => s(
            &["When this creature enters, destroy up to one other target creature. If that creature wasn't dealt damage this turn, its controller draws two cards."],
            |d, _| {
                mine(d);
                let destroy = W3cAEffect::Destroy(On::Slot(0)).effect();
                let they_draw = W3cAEffect::Run(N::Fixed(2), Do::Draw(W::Slot(0))).effect();
                let e = branch(
                    not(slot(0, W5cBranchSlot::DealtDamageThisTurn)),
                    vec![destroy, they_draw],
                    vec![destroy],
                );
                let other = Filter { other: true, ..CREATURE };
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![other], vec![e]) });
            },
        ),
        "Depressurize" => s(
            &["Target creature gets -3/-0 until end of turn. Then if that creature's power is 0 or less, destroy it."],
            |d, _| {
                mine(d);
                let then = branch(slot(0, W5cBranchSlot::PowerAtMost(0)), vec![Effect::Destroy(0)], vec![]);
                spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -3, toughness: 0 }, then]);
            },
        ),
        // Recruit as Bard's Company's (pg_grow_r13_pb); the check reads the spell before it's
        // countered.
        "Sound the Trumpets" => s(
            &["Counter target spell. If that spell's mana value was 2 or less, recruit."],
            |d, t| {
                mine(d);
                let recruit = Effect::LaneLpPb(LpPbEffect::G13(G13Effect::Recruit(t.human_soldier)));
                let e = branch(
                    slot(0, W5cBranchSlot::ManaValueAtMost(2)),
                    vec![Effect::Counter(0), recruit],
                    vec![Effect::Counter(0)],
                );
                spell(d, vec![SPELL], vec![e]);
            },
        ),
        _ => None,
    }
}

pub const W5_BRANCH_SCRIPTED: &[&str] = &[
    "Miles O'Brien, Transporter Ops",
    "Sulu, Space Swashbuckler",
    "Targ Wrangler",
    "Federation Field Medic",
    "First Contact",
    "Proctor of Potential",
    "Desperate Futurescribe",
    "Surveillance Phantasm",
    "Mechan Shieldmate",
    "Grim Repriser",
    "Iron Man, Master of Machines",
    "Ennis, Debate Moderator",
    "Living History",
    "Primary Research",
    "West Wind Avatar",
    "Moment of Glory",
    "Antiquities on the Loose",
    "Prophesied End",
    "Budding Insurgent",
    "Tainted Treats",
    "Seedship Impact",
    "Wakandan Royal Guard",
    "Ingenious Leonin",
    "Risen Reef",
    "Matter Reshaper",
    "Temporal Conqueror",
    "Roots of Wisdom",
    "Entrust the Spark",
    "Larval Scoutlander",
    "Winter, Tormented Loner",
    "General Traag, Heart of Stone",
    "Gastal Blockbuster",
    "Selfcraft Mechan",
    "Xathrid Demon",
    "Gowron, Eager for Battle",
    "Quickling",
    "Demon Wall",
    "Hellish Sideswipe",
    "Deathgorge Scavenger",
    "Sold Out",
    "Faller's Faithful",
    "Depressurize",
    "Sound the Trumpets",
];
