//! Cards push 4, core lane trek: the last Star Trek and Reality Fracture cards (bolt-core
//! game/w4c_trek.rs). Card text: assets/TRC_oracle.json, assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_trek.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::card::W3cEnter;
use bolt_core::effect::{W3cCEffect, W3cSpell, W3cTimes, W3cWhen, W3cWhich};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAMana, W3cAOn as On, W3cAStat as Stat, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::game::w3c_c::{w3c_nonlegendary, w3c_set_pt};
use bolt_core::{LpPaEffect, LpVEffect, W4cTrekEffect};
use bolt_core::{W3cHCount as Count, W3cHEffect as Op, W3cHFrom as At, W3cHKinds as Kinds};

const ARTIFACT_OR_CREATURE: Filter = Filter {
    players: false,
    planeswalkers: false,
    artifacts: true,
    ..Filter::ANY
};
const OTHER_YOURS: Filter = Filter {
    other: true,
    ..YOUR_CREATURE
};
const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);
const YOUR_END: When = When::EndStep { your_turn_only: true };
/// The land names of "differently named lands you control".
const LAND_NAMES: N = N::DistinctNames(W::You, What::LAND);
const DRAW: Effect = Effect::Draw { who: Who::You, n: 1 };

/// Turns the engine lane's hooks on; every card that needs one calls it.
fn lane(d: &mut CardDef) -> &mut bolt_core::W4cTrekExt {
    d.mana_ext.w4c_trek.on = true;
    &mut d.mana_ext.w4c_trek
}

fn trek(e: W4cTrekEffect) -> Effect {
    Effect::LaneW4cTrek(e)
}

/// Count on resolution, then do it (game/w3c_a.rs).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

const fn put_self(kind: Kinds) -> Effect {
    Effect::LaneW3cH(Op::Put {
        on: At::Source,
        kind,
        n: 1,
    })
}

/// Station (CR 702.184), an artifact creature at `at`+ (0: never), as trc_ta's.
fn station(d: &mut CardDef, at: u8) {
    let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
    d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
    d.activated[n].sorcery = true;
    d.activated[n].amount_from_victim_power = true;
    d.station_creature_at = at;
}

fn triggers_up_to_one(d: &mut CardDef, when: When, target: Filter, effect: Effect) {
    let ability = up_to(vec![target], vec![effect]);
    d.triggers.push(Trigger { when, ability });
}

fn borgs(t: &Tokens, n: u8) -> Effect {
    let def = t.grown("borg_1_1_artifact");
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- existing pieces only ----
        "Deliver from Chaos" => s(
            &["Exile target artifact or creature. Create X 1/1 colorless Borg artifact creature tokens, where X is that permanent's mana value."],
            |d, t| {
                // The mana value it had on the battlefield (CR 608.2h).
                let def = t.grown("borg_1_1_artifact");
                let make = run(N::Slot(0, Stat::ManaValue), Do::Tokens { who: W::You, def });
                spell(d, vec![ARTIFACT_OR_CREATURE], vec![W3cAEffect::Exile(On::Slot(0)).effect(), make]);
            },
        ),
        "Kes, Evolving Telepath" => s(
            &["At the beginning of your end step, put a time counter on Kes, then draw X cards, where X is the number of time counters on her. Then if she has nine or more time counters on her, sacrifice her."],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let count = Count::OnSource(Kinds::TIME);
                let draws = Effect::LaneW3cH(Op::With { count, e: &DRAW });
                let then: &[Effect] = &[Effect::SacrificeSource];
                let last = Effect::LaneW3cH(Op::If { count, at_least: 9, then, otherwise: &[] });
                on(d, YOUR_END, vec![], vec![put_self(Kinds::TIME), draws, last]);
            },
        ),
        "Colossal Clone Master" => s(
            &["Strange new worlds \u{2014} You may have this creature enter as a copy of any creature on the battlefield, except it isn't legendary and it has \"This creature's power and toughness are each equal to the number of differently named lands you control.\""],
            |d, _| {
                // The copied creature's own characteristic-defining power and toughness aren't
                // copied (CR 707.9d).
                d.gr_pc.w3c_c.enter = Some(W3cEnter::creature(|c| {
                    w3c_nonlegendary(c);
                    w3c_set_pt(c, 0, 0);
                    c.lp_q.pt_controller_life = false;
                    c.mana_ext.pt_per_land_controlled_not_owned = false;
                    c.gr_pd.pt_card_types_in_graveyards = false;
                    c.gr_pc.pt_per_opponents_poison = false;
                    c.subsystems.w3c_a.cda = Some((Some(LAND_NAMES), Some(LAND_NAMES)));
                }));
            },
        ),
        "The Beacon of Kahless" => s(
            &[
                "{T}: Add one mana of any color.",
                "Battlefront \u{2014} {T}: Choose a color. Add an amount of mana of that color equal to the number of opponents you attacked this turn.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                let add = W3cAEffect::Mana(N::OpponentsAttacked, W3cAMana::OneColor).effect();
                activated(d, "", true, vec![], vec![add]);
            },
        ),
        "Kor, Cause of Vengeance" => s(
            &["Whenever you attack, you may sacrifice another creature. If you do, draw a card, then Klingons and Warriors you control get +2/+2 until end of turn."],
            |d, _| {
                let them = On::Each(W::You, What { creature: true, ..What::sub(&["Klingon", "Warrior"]) });
                let pump = run(N::Fixed(1), Do::Pump { on: them, power: 2, toughness: 2 });
                on(d, When::YouAttack, vec![], vec![Effect::MaySacrificeAnother, DRAW, pump]);
            },
        ),
        "Conquest Mission" => s(
            &["Whenever a nontoken artifact you control enters, put a quest counter on this enchantment. Create a 1/1 colorless Borg artifact creature token. If this enchantment has six or more quest counters on it, create two of those tokens instead."],
            |d, t| {
                d.lp_pb.w3c_h.on = true;
                let which = W3cWhich {
                    creature: false,
                    artifact: true,
                    nontoken: true,
                    yours: Some(true),
                    ..W3cWhich::CREATURE
                };
                // The two branches name a token, so they're built here (one pair per card pool).
                let two: &'static [Effect] = Box::leak(Box::new([borgs(t, 2)]));
                let one: &'static [Effect] = Box::leak(Box::new([borgs(t, 1)]));
                let count = Count::OnSource(Kinds::QUEST);
                let make = Effect::LaneW3cH(Op::If { count, at_least: 6, then: two, otherwise: one });
                on(d, When::W3cC(W3cWhen::Enters(which)), vec![], vec![put_self(Kinds::QUEST), make]);
            },
        ),
        "Supplementation Node" => s(
            &["Artifact creatures you control have \"Whenever this creature deals combat damage to a player, put a +1/+1 counter on it.\""],
            |d, _| {
                let which = W3cWhich { artifact: true, yours: Some(true), ..W3cWhich::CREATURE };
                let grow = Effect::LaneLpV(LpVEffect::CounterOnExtra);
                on(d, When::W3cC(W3cWhen::HitsAPlayer(which)), vec![], vec![grow]);
            },
        ),
        "Spot, Felis catus" => s(
            &[
                "Whenever Spot or another nontoken legendary permanent you control enters, create a Food token.",
                "{4}, Sacrifice a Food: Destroy target artifact.",
            ],
            |d, t| {
                let food = Effect::CreateToken { who: Who::You, def: t.food, n: 1 };
                on(d, When::Enters, vec![], vec![food]);
                let which = W3cWhich {
                    other: true,
                    creature: false,
                    nontoken: true,
                    legendary: true,
                    yours: Some(true),
                    ..W3cWhich::CREATURE
                };
                on(d, When::W3cC(W3cWhen::Enters(which)), vec![], vec![food]);
                let n = activated(d, "{4}", false, vec![ARTIFACT], vec![Effect::Destroy(0)]);
                d.activated[n].sacrifice_subtype = Some("Food");
            },
        ),
        // ---- discarding ----
        "Thirst for Knowledge" => s(
            &["Draw three cards. Then discard two cards unless you discard an artifact card."],
            |d, _| {
                let discard = trek(W4cTrekEffect::Discard { n: Some(2), unless_artifact: true });
                spell(d, vec![], vec![draw(3), discard]);
            },
        ),
        "Seven of Nine, Tertiary Adjunct" => s(
            &["That Is Irrelevant \u{2014} {T}: Draw a card, then discard a card. When you discard a nonland card this way, put two charge counters on up to one target artifact."],
            |d, _| {
                let discard = trek(W4cTrekEffect::Discard { n: Some(1), unless_artifact: false });
                let then = trek(W4cTrekEffect::ReflexiveIfNonlandDiscarded(0));
                activated(d, "", true, vec![], vec![DRAW, discard, then]);
                let charge = Effect::LaneLpPa(LpPaEffect::ChargeCounter(0));
                let ability = up_to(vec![ARTIFACT], vec![charge, charge]);
                d.triggers.push(Trigger { when: When::Never, ability });
            },
        ),
        "Occult Epiphany" => s(
            &["Draw X cards, then discard X cards. Create a 1/1 white Spirit creature token with flying for each card type among cards discarded this way."],
            |d, t| {
                let discard = trek(W4cTrekEffect::Discard { n: None, unless_artifact: false });
                let make = trek(W4cTrekEffect::TokensPerDiscardedType { def: t.spirit_1 });
                spell(d, vec![], vec![Effect::DrawX, discard, make]);
            },
        ),
        // ---- counters and +1/+1 ----
        "Ambassador K'Ehleyr" => s(
            &["Parley \u{2014} At the beginning of combat on your turn, each player reveals the top card of their library, then draws a card. For each nonland card revealed this way, put a +1/+1 counter on Ambassador K'Ehleyr."],
            |d, _| on(d, When::BeginCombatYourTurn, vec![], vec![trek(W4cTrekEffect::ParleyCounters)]),
        ),
        "B'Elanna Torres, Scrapper" => s(
            &["{2}, {T}: Surveil 2, then you may reveal the top card of your library. If an artifact card is revealed this way, draw a card. If you don't draw a card this way, put two +1/+1 counters on B'Elanna Torres."],
            |d, _| {
                let reveal = trek(W4cTrekEffect::MayRevealTopArtifactDraws { n: 2 });
                activated(d, "{2}", true, vec![], vec![Effect::Surveil { n: 2 }, reveal]);
            },
        ),
        "Guinan, Ancient Advisor" => s(
            &["{1}, {T}: Put a +1/+1 counter on each creature you control that entered this turn. If you put two or more +1/+1 counters on creatures this way, draw a card."],
            |d, _| {
                activated(d, "{1}", true, vec![], vec![trek(W4cTrekEffect::CountersOnEnteredDrawIfTwo)]);
            },
        ),
        "Martok, Hero of the Empire" => s(
            &["Battlefront \u{2014} Whenever you attack, put a +1/+1 counter on each of up to X target creatures you control, where X is the number of opponents you attacked this turn."],
            |d, _| {
                // "Up to X" (as Crackle with Power): a slot for each opponent there can be, no more
                // than X of them filled.
                const UP_TO: usize = bolt_core::game::MAX_SEATS - 1;
                lane(d).x_is_opponents_attacked = true;
                let what = Filter { up_to_x: true, ..YOUR_CREATURE };
                let grow = (0..UP_TO as u8).map(|slot| Effect::Counters { slot, n: 1 }).collect();
                let ability = up_to(vec![what; UP_TO], grow);
                d.triggers.push(Trigger { when: When::YouAttack, ability });
            },
        ),
        // ---- mana ----
        "Command Chair" => s(
            &[
                "This artifact enters tapped.",
                "{T}: Add three mana of any one color.",
                "{T}: Add X mana of any one color, where X is the greatest mana value among commanders you control.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&Color::ALL));
                d.mana_amount = 3;
                activated(d, "", true, vec![], vec![trek(W4cTrekEffect::ManaGreatestCommanderMv)]);
            },
        ),
        "Queen's Diamond" => s(
            &[
                "{T}: Choose a color. Add one mana of that color for each charge counter on Queen's Diamond. Spend this mana only to cast your commander.",
                "Station",
                "8+ | Flying, vigilance, haste",
            ],
            |d, _| {
                activated(d, "", true, vec![], vec![trek(W4cTrekEffect::ManaPerChargeForCommander)]);
                station(d, 8);
                d.keywords = d.keywords.with(Keywords::FLYING.with(Keywords::VIGILANCE).with(Keywords::HASTE));
            },
        ),
        "Omnath, Locus of the Void" => s(
            &[
                "Omnath gets +1/+1 for each unspent mana you have.",
                "If you would lose unspent mana, that mana becomes colorless instead.",
                "Landfall \u{2014} Whenever a land you control enters, add {C}{C}.",
            ],
            |d, _| {
                lane(d);
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness, st.scale) = (1, 1, Some(Scale::W4cTrekUnspentMana));
                d.unspent_mana_becomes_colorless = true;
                on(d, When::LandYouControlEnters, vec![], vec![Effect::AddColorless(2)]);
            },
        ),
        // ---- keywords and protection ----
        "Borg Incursion" => s(
            &["Create two 1/1 colorless Borg artifact creature tokens, then artifact creatures you control gain protection from the color of your choice until end of turn."],
            |d, t| {
                let protect = trek(W4cTrekEffect::ArtifactCreaturesProtectionFromChosenColor);
                spell(d, vec![], vec![borgs(t, 2), protect]);
            },
        ),
        "Concerted Effort" => s(
            &["At the beginning of each upkeep, creatures you control gain flying until end of turn if a creature you control has flying. The same is true for fear, first strike, double strike, landwalk, protection, trample, and vigilance."],
            |d, _| {
                lane(d);
                let share = trek(W4cTrekEffect::ShareKeywords);
                on(d, When::Upkeep { your_turn_only: false }, vec![], vec![share]);
            },
        ),
        "Darksteel Angel" => s(
            &[
                "You can't lose the game and your opponents can't win the game.",
                "Creatures you control can't have -1/-1 counters put on them.",
            ],
            |d, _| {
                d.cant_lose = true; // as Platinum Angel
                lane(d).yours_no_minus_counters = true;
            },
        ),
        // ---- searching, revealing, putting onto the battlefield ----
        "Captain Kirk, Boldly Going" => s(
            &[
                "Spacecraft creatures you control get +3/+3.",
                "Whenever Captain Kirk enters or attacks, search your library and/or graveyard for a basic land card or a card named Starship Enterprise, reveal it, and put it into your hand. If you search your library this way, shuffle.",
            ],
            |d, _| {
                // Spacecraft isn't a creature type, so Kirk himself never is one.
                static_on(d, Scope::OtherYourSubtype("Spacecraft"), false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness) = (3, 3);
                let find = trek(W4cTrekEffect::SearchBasicOrNamed("Starship Enterprise"));
                on(d, When::Enters, vec![], vec![find]);
                on(d, When::Attacks, vec![], vec![find]);
            },
        ),
        "The Sword of Kahless" => s(
            &[
                "Equipped creature gets +2/+2 and has \"Whenever this creature attacks, look at the top five cards of your library. You may put a Klingon or Warrior creature card from among them onto the battlefield. Put the rest on the bottom of your library in a random order.\"",
                "Equip {2}",
            ],
            |d, _| {
                lane(d);
                attached(d, false, 2, 2, Keywords::NONE);
                let look = Effect::LookAtTop {
                    n: 5,
                    pick: Pick::W4cTrekCreatureOfAny(&["Klingon", "Warrior"]),
                    chosen_to: LookTo::Battlefield,
                    rest_to: LookRest::BottomRandom,
                };
                on(d, When::W4cTrekEquippedCreaturesOwnAttack, vec![], vec![look]);
                equip(d, "{2}");
            },
        ),
        "Starfleet Communicator" => s(
            &[
                "When you cast this spell, copy it.",
                "Equipped creature has \"Whenever this creature attacks, draw X cards, then you may put up to X land cards from your hand onto the battlefield tapped, where X is the number of other creatures you control with a Communicator attached to them.\"",
                "Equip {1}",
            ],
            |d, _| {
                lane(d);
                let copy = W3cCEffect::CopySpell {
                    of: W3cSpell::This,
                    n: W3cTimes::N(1),
                    rider: None,
                    gains: None,
                };
                on(d, When::CastThisSpell, vec![], vec![Effect::LaneW3cC(copy)]);
                let go = trek(W4cTrekEffect::DrawThenLandsPerEquipped("Communicator"));
                on(d, When::W4cTrekEquippedCreaturesOwnAttack, vec![], vec![go]);
                equip(d, "{1}");
            },
        ),
        "Transwarp Hub" => s(
            &[
                "When this Spacecraft enters, mill five cards. You may put up to two artifact cards from among them into your hand.",
                "Station",
                "3+ | {T}: Target creature can't be blocked this turn.",
            ],
            |d, _| {
                let mill = trek(W4cTrekEffect::MillUpToArtifactsToHand { n: 5, up_to: 2 });
                on(d, When::Enters, vec![], vec![mill]);
                station(d, 0);
                let slip = Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE };
                let n = activated(d, "", true, vec![CREATURE], vec![slip]);
                d.activated[n].min_kind_counters = 3;
            },
        ),
        "U.S.S. Farragut, Bold Explorer" => s(
            &[
                "Landfall \u{2014} Whenever a land you control enters, you may put a creature card from your hand onto the battlefield. That creature gains haste. At the beginning of the next end step, put it on the bottom of your library. When you do, draw a card.",
                "Station",
                "7+ | Flying",
            ],
            |d, _| {
                lane(d);
                let put = trek(W4cTrekEffect::MayPutHastyCreature { trigger: 1 });
                on(d, When::LandYouControlEnters, vec![], vec![put]);
                on(d, When::Never, vec![], vec![trek(W4cTrekEffect::BottomThatCard { then: 2 })]);
                on(d, When::Never, vec![], vec![DRAW]);
                station(d, 7);
                d.keywords = d.keywords.with(Keywords::FLYING);
            },
        ),
        "Unification" => s(
            &[
                "I \u{2014} The owner of up to one target creature draws two cards, then shuffles that creature into their library.",
                "II \u{2014} You may put a Spacecraft card from your hand or graveyard onto the battlefield.",
                "III \u{2014} You and target opponent each draw two cards.",
            ],
            |d, _| {
                let away = trek(W4cTrekEffect::OwnerDrawsThenShufflesIn { slot: 0, n: 2 });
                chapter(d, 1, up_to(vec![CREATURE], vec![away]));
                let put = trek(W4cTrekEffect::MayPutSubtypeFromHandOrGraveyard("Spacecraft"));
                chapter(d, 2, Ability::new(vec![], vec![put]));
                let theirs = Effect::Draw { who: Who::TargetPlayer(0), n: 2 };
                chapter(d, 3, Ability::new(vec![OPPONENT], vec![draw(2), theirs]));
            },
        ),
        "Jhoira, Weatherlight Corsair" => s(
            &["Whenever Jhoira enters or attacks, target opponent reveals cards from the top of their library until they reveal a historic permanent card. You put that card onto the battlefield under your control and lose life equal to that permanent's mana value. That player puts the rest of the revealed cards on the bottom of their library in a random order."],
            |d, _| {
                let take = trek(W4cTrekEffect::RevealHistoricUnderYou { slot: 0 });
                on(d, When::Enters, vec![OPPONENT], vec![take]);
                on(d, When::Attacks, vec![OPPONENT], vec![take]);
            },
        ),
        // ---- goad ----
        "Kang, Suspicious Captain" => s(
            &[
                "When Kang enters, choose target creature an opponent controls. Kang and that creature are goaded for as long as you control Kang.",
                "Whenever one or more goaded creatures attack, put a +1/+1 counter on target creature you control.",
            ],
            |d, _| {
                lane(d);
                let goad = trek(W4cTrekEffect::GoadSourceAndSlotWhileYouControl { slot: 0 });
                on(d, When::Enters, vec![OPP_CREATURE], vec![goad]);
                let grow = Effect::Counters { slot: 0, n: 1 };
                on(d, When::W4cTrekGoadedCreaturesAttack, vec![YOUR_CREATURE], vec![grow]);
            },
        ),
        "Koloth, Tribble Hunter" => s(
            &[
                "At the beginning of your end step, each player creates two 1/1 white Tribble creature tokens with \"This token can't block.\"",
                "All Tribbles get +1/+0 and are goaded.",
            ],
            |d, t| {
                lane(d).goads_subtype = Some("Tribble");
                let def = t.grown("tribble_1_1_white_cant_block");
                let make = run(N::Fixed(2), Do::Tokens { who: W::Everyone, def });
                on(d, YOUR_END, vec![], vec![make]);
                static_on(d, Scope::LpJSubtypeCreatures("Tribble"), false, Keywords::NONE);
                d.statics.last_mut().expect("just added").power = 1;
            },
        ),
        "Dack Fayden, Helping Hand" => s(
            &["When Dack Fayden enters, reveal cards from the top of your library until you reveal X creature cards, where X is the number of opponents you have. Put those creature cards onto the battlefield, then shuffle. They're goaded for the rest of the game. For each of those permanents, choose a different opponent. Each opponent gains control of the permanent for which they were chosen."],
            |d, _| on(d, When::Enters, vec![], vec![trek(W4cTrekEffect::RevealCreaturesForOpponents)]),
        ),
        // ---- the rest ----
        "T'Pring, Never Parted" => s(
            &["Kal-if-fee \u{2014} When T'Pring enters, choose another target creature you control and target creature an opponent controls. You may have the chosen creatures fight each other. Whenever a creature that fought this way dies this turn, you draw a card."],
            |d, _| {
                let fight = trek(W4cTrekEffect::MayFightThenWatch { trigger: 1 });
                on(d, When::Enters, vec![OTHER_YOURS, OPP_CREATURE], vec![fight]);
                on(d, When::Never, vec![], vec![DRAW]);
            },
        ),
        "The Guardian of Forever" => s(
            &["{4}, Sacrifice another nontoken creature: Return that card to the battlefield under its owner's control at the beginning of the next end step."],
            |d, _| {
                lane(d).sacrifices_nontoken = true;
                let back = trek(W4cTrekEffect::ReturnSacrificedNextEnd);
                let n = activated(d, "{4}", false, vec![], vec![back]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].victim_in_extra = true;
            },
        ),
        "U.S.S. Defiant, Mirror Migrant" => s(
            &[
                "When U.S.S. Defiant enters, it and up to one target creature you control phase out.",
                "Station",
                "8+ | Flying",
            ],
            |d, _| {
                let away = trek(W4cTrekEffect::PhaseOutSourceAndSlot { slot: 0 });
                triggers_up_to_one(d, When::Enters, YOUR_CREATURE, away);
                station(d, 8);
                d.keywords = d.keywords.with(Keywords::FLYING);
            },
        ),
        "Teferi's Reproach" => s(
            &[
                "Choose target opponent. Until that player's next turn, they gain protection from everything and their life total can't change. All nonland permanents they control phase out.",
                "Exile Teferi's Reproach.",
            ],
            |d, _| {
                lane(d);
                let away = trek(W4cTrekEffect::ProtectLockAndPhaseOut { slot: 0 });
                spell(d, vec![OPPONENT], vec![away, Effect::ExileSourceSpell]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_TREK_SCRIPTED: &[&str] = &[
    "Deliver from Chaos",
    "Kes, Evolving Telepath",
    "Colossal Clone Master",
    "The Beacon of Kahless",
    "Kor, Cause of Vengeance",
    "Conquest Mission",
    "Supplementation Node",
    "Spot, Felis catus",
    "Thirst for Knowledge",
    "Seven of Nine, Tertiary Adjunct",
    "Occult Epiphany",
    "Ambassador K'Ehleyr",
    "B'Elanna Torres, Scrapper",
    "Guinan, Ancient Advisor",
    "Martok, Hero of the Empire",
    "Command Chair",
    "Queen's Diamond",
    "Omnath, Locus of the Void",
    "Borg Incursion",
    "Concerted Effort",
    "Darksteel Angel",
    "Captain Kirk, Boldly Going",
    "The Sword of Kahless",
    "Starfleet Communicator",
    "Transwarp Hub",
    "U.S.S. Farragut, Bold Explorer",
    "Unification",
    "Jhoira, Weatherlight Corsair",
    "Kang, Suspicious Captain",
    "Koloth, Tribble Hunter",
    "Dack Fayden, Helping Hand",
    "T'Pring, Never Parted",
    "The Guardian of Forever",
    "U.S.S. Defiant, Mirror Migrant",
    "Teferi's Reproach",
];
