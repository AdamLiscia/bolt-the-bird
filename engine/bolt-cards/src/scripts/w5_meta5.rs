//! Cards push 5, lane meta5: the Standard and Modern meta cards core lane meta5's pieces unlock
//! (bolt-core game/w5c_meta5.rs): domain and history counts, 2^X, "for every N", branches on
//! resolution, look at the top X, reveal until, a target's mana value against a count, and
//! Ensnaring Bridge. A few cards here need only pieces that already existed.
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_meta5.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBAct, W3cBCond, W3cBEffect, W3cBWho};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::{
    W5cMeta5Cond as Cond, W5cMeta5Count as K, W5cMeta5Effect, W5cMeta5If, W5cMeta5Reveal, W5cMeta5Target,
};

fn leak<T>(v: T) -> &'static T {
    Box::leak(Box::new(v))
}

fn effects(v: Vec<Effect>) -> &'static [Effect] {
    Box::leak(v.into_boxed_slice())
}

/// A lane-meta5 count.
const fn m5(k: K) -> N {
    N::W5cMeta5(k)
}

/// Domain: the basic land types among lands you control.
const DOMAIN: N = m5(K::Domain(W::You));

/// Count on resolution, then do it (lane A).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// "If `cond`, `then`. Otherwise, `otherwise`." (checked as the branch is reached).
fn if_(cond: Cond, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW5cMeta5(W5cMeta5Effect::If {
        cond: leak(cond),
        then: effects(then),
        otherwise: effects(otherwise),
    })
}

/// "Look at the top X cards of your library", X `n` as it resolves.
fn look(n: N, pick: Pick, rest: LookRest) -> Effect {
    Effect::LaneW5cMeta5(W5cMeta5Effect::LookAtTop {
        count: leak(n),
        pick,
        to: LookTo::Hand,
        rest,
    })
}

/// "[this] gets +power/+toughness for each ...", continuously.
fn per(d: &mut CardDef, power: i32, toughness: i32, n: N) {
    static_on(d, Scope::This, false, Keywords::NONE);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.toughness, s.scale) = (power, toughness, Some(n.scale()));
}

const NONLAND_PERMANENT: Filter = Filter {
    controller: Controller::Any,
    ..OPP_NONLAND
};

const CREATURE_PLANESWALKER_OR_VEHICLE: Filter = Filter {
    artifacts: true,
    planeswalkers: true,
    w5c_meta5: W5cMeta5Target::CreaturePlaneswalkerOrVehicle,
    ..CREATURE
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- look at the top X ----
        "Consult the Star Charts" => s(
            &[
                "Kicker {1}{U}",
                "Look at the top X cards of your library, where X is the number of lands you control. Put one of those cards into your hand. If this spell was kicked, put two of those cards into your hand instead. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                let lands = N::Permanents(W::You, What::LAND);
                d.kicker = ManaCost::parse("{1}{U}");
                spell(d, vec![], vec![look(lands, Pick::Any, LookRest::W5cMeta5BottomRandomTakeOne)]);
                let two = look(lands, Pick::Any, LookRest::W5cMeta5BottomRandomTakeTwo);
                d.kicked_spell = Some(Ability::new(vec![], vec![two]));
            },
        ),
        "Fomori Vault" => s(
            &[
                "{T}: Add {C}.",
                "{3}, {T}, Discard a card: Look at the top X cards of your library, where X is the number of artifacts you control. Put one of those cards into your hand and the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let artifacts = N::Permanents(W::You, What::ARTIFACT);
                let e = look(artifacts, Pick::Any, LookRest::W5cMeta5BottomRandomTakeOne);
                let n = activated(d, "{3}", true, vec![], vec![e]);
                d.activated[n].discard_cost = true;
            },
        ),
        "Flow State" => s(
            &["Look at the top three cards of your library. Put one of them into your hand and the rest on the bottom of your library in any order. If there is an instant card and a sorcery card in your graveyard, instead put two of them into your hand and the rest on the bottom of your library in any order."],
            |d, _| {
                let instant = N::Cards(W::You, What { instant: true, ..What::ANY });
                let sorcery = N::Cards(W::You, What { sorcery: true, ..What::ANY });
                let both = Cond::All(Box::leak(Box::new([Cond::CountAtLeast(leak(instant), 1), Cond::CountAtLeast(leak(sorcery), 1)])));
                let at = |rest| Effect::LookAtTop { n: 3, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: rest };
                spell(d, vec![], vec![if_(both, vec![at(LookRest::LpPaBottomTakeTwo)], vec![at(LookRest::BottomAnyOrderTakeOne)])]);
            },
        ),
        // ---- branches ----
        "Torch the Tower" => s(
            &[
                "Bargain",
                "Torch the Tower deals 2 damage to target creature or planeswalker. If this spell was bargained, instead it deals 3 damage to that permanent and you scry 1.",
                "If a permanent dealt damage by Torch the Tower would die this turn, exile it instead.",
            ],
            |d, _| {
                // The exile rider as Fiery Annihilation's (w3_s23): on the one permanent it damages.
                d.extra_cost = Some(ExtraCost::LpPaBargain);
                let bargained = vec![damage(3, Recipient::Target(0)), Effect::Scry { n: 1 }];
                let hit = if_(Cond::Bargained, bargained, vec![damage(2, Recipient::Target(0))]);
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![hit, Effect::ExileIfDiesThisTurn(0)]);
            },
        ),
        "Violent Urge" => s(
            &[
                "Target creature gets +1/+0 and gains first strike until end of turn.",
                "Delirium — If there are four or more card types among cards in your graveyard, that creature gains double strike until end of turn.",
            ],
            |d, _| {
                let double = vec![Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE }];
                let effects = vec![
                    Effect::Pump { slot: 0, power: 1, toughness: 0 },
                    Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE },
                    if_(Cond::Delirium, double, vec![]),
                ];
                spell(d, vec![CREATURE], effects);
            },
        ),
        "Boomerang Basics" => s(
            &["Return target nonland permanent to its owner's hand. If you controlled that permanent, draw a card."],
            |d, _| {
                // Who controlled it is read just before it leaves.
                let mine = if_(Cond::YouControlSlot(0), vec![Effect::Bounce(0), draw(1)], vec![Effect::Bounce(0)]);
                spell(d, vec![NONLAND_PERMANENT], vec![mine]);
            },
        ),
        "Quag Feast" => s(
            &["Choose target creature, planeswalker, or Vehicle. Mill two cards, then destroy the chosen permanent if its mana value is less than or equal to the number of cards in your graveyard."],
            |d, _| {
                let yard = N::Cards(W::You, What::ANY);
                let destroy = if_(Cond::SlotManaValueAtMost(0, leak(yard)), vec![Effect::Destroy(0)], vec![]);
                let mill = Effect::Mill { who: Who::You, n: 2 };
                spell(d, vec![CREATURE_PLANESWALKER_OR_VEHICLE], vec![mill, destroy]);
            },
        ),
        "Cut Propulsion" => s(
            &["Target creature deals damage to itself equal to its power. If that creature has flying, it deals twice that much damage to itself instead."],
            |d, _| {
                let power = N::Slot(0, Stat::Power);
                let itself = Do::DamageBy(On::Slot(0), To::Slot(0));
                let twice = vec![run(N::Times(2, leak(power)), itself)];
                let flying = if_(Cond::SlotHasKeywords(0, Keywords::FLYING), twice, vec![run(power, itself)]);
                spell(d, vec![CREATURE], vec![flying]);
            },
        ),
        "The Misty Mountains Cold" => s(
            &["I, II, III, IV — Create a Treasure token. Then if you control four or more Treasures, sacrifice this Saga. If you do, create a 6/6 red Dragon creature token with flying."],
            |d, t| {
                let treasures = N::Permanents(W::You, What::sub(&["Treasure"]));
                let dragon = Effect::CreateToken { who: Who::You, def: t.dragon_6_6, n: 1 };
                let sac = Effect::LaneW3cB(W3cBEffect::Must {
                    who: W3cBWho::You,
                    act: W3cBAct::SacrificeSource,
                    then: effects(vec![dragon]),
                    otherwise: &[],
                });
                for n in 1..=4 {
                    let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                    let then = if_(Cond::CountAtLeast(leak(treasures), 4), vec![sac], vec![]);
                    chapter(d, n, Ability::new(vec![], vec![treasure, then]));
                }
            },
        ),
        "Raven Eagle" => s(
            &[
                "Whenever this creature enters or attacks, exile up to one target card from a graveyard. If a creature card is exiled this way, create a Clue token.",
                "Whenever you draw your second card each turn, each opponent loses 1 life and you gain 1 life.",
            ],
            |d, t| {
                // Whether it's a creature card is read just before it's exiled (exiling a card from a
                // graveyard can't fail).
                for when in [When::Enters, When::Attacks] {
                    let clue = Effect::CreateToken { who: Who::You, def: t.clue, n: 1 };
                    let exile = Effect::LaneW3cB(W3cBEffect::If {
                        cond: leak(W3cBCond::SlotIsCreature(0)),
                        then: effects(vec![Effect::Exile(0), clue]),
                        otherwise: effects(vec![Effect::Exile(0)]),
                    });
                    let ability = up_to(vec![graveyard_cards(false, Controller::Any)], vec![exile]);
                    d.triggers.push(Trigger { when, ability });
                }
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                on(d, When::YouDrawSecond, vec![], drain);
            },
        ),
        "Emergency Eject" => s(
            &["Destroy target nonland permanent. Its controller creates a Lander token."],
            |d, t| {
                // Lane A's slot player: the destroyed permanent's controller as it last existed.
                let destroy = W3cAEffect::Destroy(On::Slot(0)).effect();
                let lander = run(N::Fixed(1), Do::Tokens { who: W::Slot(0), def: t.lander });
                spell(d, vec![NONLAND_PERMANENT], vec![destroy, lander]);
            },
        ),
        // ---- counts ----
        "Tribal Flames" => s(
            &["Domain — Tribal Flames deals X damage to any target, where X is the number of basic land types among lands you control."],
            |d, _| spell(d, vec![Filter::ANY], vec![run(DOMAIN, Do::Damage(To::Slot(0)))]),
        ),
        "Territorial Kavu" => s(
            &[
                "Domain — Territorial Kavu's power and toughness are each equal to the number of basic land types among lands you control.",
                "Whenever this creature attacks, choose one —",
                "• Discard a card. If you do, draw a card.",
                "• Exile up to one target card from a graveyard.",
            ],
            |d, _| {
                d.subsystems.w3c_a.cda = Some((Some(DOMAIN), Some(DOMAIN)));
                let loot = Effect::LaneW3cB(W3cBEffect::Must {
                    who: W3cBWho::You,
                    act: W3cBAct::Discard(1),
                    then: effects(vec![draw(1)]),
                    otherwise: &[],
                });
                let exile = up_to(vec![graveyard_cards(false, Controller::Any)], vec![Effect::Exile(0)]);
                on_modal(d, When::Attacks, None, vec![Ability::new(vec![], vec![loot]), exile]);
            },
        ),
        "Seasoned Pyromancer" => s(
            &[
                "When this creature enters, discard two cards, then draw two cards. For each nonland card discarded this way, create a 1/1 red Elemental creature token.",
                "{3}{R}{R}, Exile this card from your graveyard: Create two 1/1 red Elemental creature tokens.",
            ],
            |d, t| {
                d.lp_pb.w5c_meta5.tracks = true;
                let nonland = m5(K::DiscardedThisWay { who: W::You, nonland: true });
                let elementals = run(nonland, Do::Tokens { who: W::You, def: t.elemental_1 });
                on(d, When::Enters, vec![], vec![discard(2), draw(2), elementals]);
                let two = Effect::CreateToken { who: Who::You, def: t.elemental_1, n: 2 };
                let n = activated(d, "{3}{R}{R}", false, vec![], vec![two]);
                d.activated[n].from_graveyard = true;
                d.activated[n].exile_self = true;
            },
        ),
        "Obsessive Pursuit" => s(
            &[
                "When this enchantment enters and at the beginning of your upkeep, you lose 1 life and create a Clue token.",
                "Whenever you attack, put X +1/+1 counters on target attacking creature, where X is the number of permanents you've sacrificed this turn. If X is three or more, that creature gains lifelink until end of turn.",
            ],
            |d, t| {
                d.lp_pb.w5c_meta5.tracks = true;
                for when in [When::Enters, When::Upkeep { your_turn_only: true }] {
                    let clue = Effect::CreateToken { who: Who::You, def: t.clue, n: 1 };
                    on(d, when, vec![], vec![Effect::LoseLife { who: Who::You, n: 1 }, clue]);
                }
                let sacrificed = m5(K::Sacrificed(W::You));
                let lifelink = vec![Effect::Grant { slot: 0, keywords: Keywords::LIFELINK }];
                let effects = vec![
                    run(sacrificed, Do::Counters(On::Slot(0))),
                    if_(Cond::CountAtLeast(leak(sacrificed), 3), lifelink, vec![]),
                ];
                on(d, When::YouAttack, vec![Filter { attacking: true, ..CREATURE }], effects);
            },
        ),
        "Dark Matter Manipulator" => s(
            &["When this creature enters, mill three cards.", "This creature gets +2/+0 for every seven cards in your graveyard."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
                per(d, 2, 0, m5(K::PerEvery(7, leak(N::Cards(W::You, What::ANY)))));
            },
        ),
        "Mathemagics" => s(
            &["Target player draws 2ˣ cards."],
            |d, _| spell(d, vec![Filter::PLAYER], vec![run(m5(K::PowerOfTwo(&N::X)), Do::Draw(W::Slot(0)))]),
        ),
        "Cruel Calculations" => s(
            &["Draw X cards, where X is the number of cards that were put into target player's graveyard from their library this turn."],
            |d, _| {
                d.lp_pb.w5c_meta5.tracks = true;
                spell(d, vec![Filter::PLAYER], vec![run(m5(K::Milled(W::Slot(0))), Do::Draw(W::You))]);
            },
        ),
        "Kutzil's Flanker" => s(
            &[
                "When this creature enters, choose one —",
                "• Put a +1/+1 counter on this creature for each creature that left the battlefield under your control this turn.",
                "• You gain 2 life and scry 2.",
                "• Exile target player's graveyard.",
            ],
            |d, _| {
                d.lp_pb.w5c_meta5.tracks = true;
                let left = run(m5(K::CreaturesLeft(W::You)), Do::Counters(On::Source));
                let modes = vec![
                    Ability::new(vec![], vec![left]),
                    Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 2 }, Effect::Scry { n: 2 }]),
                    Ability::new(vec![Filter::PLAYER], vec![Effect::ExileGraveyard { who: Who::TargetPlayer(0) }]),
                ];
                on_modal(d, When::Enters, None, modes);
            },
        ),
        "Gev, Scaled Scorch" => s(
            &[
                "Ward—Pay 2 life.",
                "Other creatures you control enter with an additional +1/+1 counter on them for each opponent who lost life this turn.",
                "Whenever you cast a Lizard spell, Gev deals 1 damage to target opponent.",
            ],
            |d, _| {
                d.ward_life = Some(2);
                d.subsystems.w3c_a.others_enter_counters = Some((What::CREATURE, m5(K::LostLife(W::Opponents))));
                let opponent = Filter { controller: Controller::Opponent, ..Filter::PLAYER };
                on(d, When::YouCastSubtype("Lizard"), vec![opponent], vec![damage(1, Recipient::Target(0))]);
            },
        ),
        "Darklight Phoenix" => s(
            &["At the beginning of combat on your turn, if two or more creatures died this turn, return this card from your graveyard to the battlefield."],
            |d, _| {
                d.subsystems.w3c_a.counts_deaths = true;
                let died = W5cMeta5If::CountAtLeast(&N::CreaturesDied(W::Everyone, false), 2);
                let back = vec![Effect::ReturnSelfFromGraveyard];
                conditional(d, When::BeginCombatYourTurnFromGraveyard, Condition::W5cMeta5(died), vec![], back);
            },
        ),
        "Omnath, Locus of Creation" => s(
            &[
                "When Omnath enters, draw a card.",
                "Landfall — Whenever a land you control enters, you gain 4 life if this is the first time this ability has resolved this turn. If it's the second time, add {R}{G}{W}{U}. If it's the third time, Omnath deals 4 damage to each opponent and each planeswalker you don't control.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                let first = effects(vec![Effect::GainLife { who: Who::You, n: 4 }]);
                let mana = [Color::Red, Color::Green, Color::White, Color::Blue].map(|color| Effect::AddMana { color, n: 1 });
                let second = effects(mana.to_vec());
                let each = To::EachPlayerAndTheir(W::Opponents, What::PLANESWALKER);
                let third = effects(vec![run(N::Fixed(4), Do::Damage(each))]);
                let nth: &'static [&'static [Effect]] = Box::leak(Box::new([first, second, third]));
                on(d, When::LandYouControlEnters, vec![], vec![Effect::LaneW5cMeta5(W5cMeta5Effect::Nth(nth))]);
            },
        ),
        // ---- target restrictions against a count ----
        "Drown in the Loch" => s(
            &[
                "Choose one —",
                "• Counter target spell with mana value less than or equal to the number of cards in its controller's graveyard.",
                "• Destroy target creature with mana value less than or equal to the number of cards in its controller's graveyard.",
            ],
            |d, _| {
                let r = W5cMeta5Target::MvAtMostItsControllersGraveyard;
                modes(
                    d,
                    vec![
                        Ability::new(vec![Filter { w5c_meta5: r, ..SPELL }], vec![Effect::Counter(0)]),
                        Ability::new(vec![Filter { w5c_meta5: r, ..CREATURE }], vec![Effect::Destroy(0)]),
                    ],
                );
            },
        ),
        "Spellstutter Sprite" => s(
            &["When this creature enters, counter target spell with mana value X or less, where X is the number of Faeries you control."],
            |d, _| {
                let faeries = N::Permanents(W::You, What::sub(&["Faerie"]));
                let spell = Filter { w5c_meta5: W5cMeta5Target::MvAtMost(leak(faeries)), ..SPELL };
                on(d, When::Enters, vec![spell], vec![Effect::Counter(0)]);
            },
        ),
        // ---- reveal until, exile until ----
        "Madcap Experiment" => s(
            &["Reveal cards from the top of your library until you reveal an artifact card. Put that card onto the battlefield and the rest on the bottom of your library in a random order. Madcap Experiment deals damage to you equal to the number of cards revealed this way."],
            |d, _| {
                let e = W5cMeta5Effect::RevealUntil(W5cMeta5Reveal::ArtifactToBattlefield);
                spell(d, vec![], vec![Effect::LaneW5cMeta5(e)]);
            },
        ),
        "Goblin Charbelcher" => s(
            &["{3}, {T}: Reveal cards from the top of your library until you reveal a land card. This artifact deals damage equal to the number of nonland cards revealed this way to any target. If the revealed land card was a Mountain, this artifact deals double that damage instead. Put the revealed cards on the bottom of your library in any order."],
            |d, _| {
                let e = W5cMeta5Effect::RevealUntil(W5cMeta5Reveal::LandDamage);
                activated(d, "{3}", true, vec![Filter::ANY], vec![Effect::LaneW5cMeta5(e)]);
            },
        ),
        "Tasha's Hideous Laughter" => s(
            &["Each opponent exiles cards from the top of their library until that player has exiled cards with total mana value 20 or greater."],
            |d, _| spell(d, vec![], vec![Effect::LaneW5cMeta5(W5cMeta5Effect::OpponentsExileUntilManaValue(20))]),
        ),
        // ---- static ----
        "Ensnaring Bridge" => s(
            &["Creatures with power greater than the number of cards in your hand can't attack."],
            |d, _| d.lp_pb.w5c_meta5.bridge = true,
        ),
        // As Ostrich-Horse (w3_s14): the milled cards as Ainok Wayfarer's look-and-mill.
        "Fallaji Archaeologist" => s(
            &["When this creature enters, mill three cards. You may put a noncreature, nonland card from among the cards milled this way into your hand. If you don't, put a +1/+1 counter on this creature."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 3,
                    pick: Pick::NoncreatureNonland,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::GraveyardElseCounter,
                };
                on(d, When::Enters, vec![], vec![look]);
            },
        ),
        // ---- second batch ----
        "Gleaming Bastion" => s(
            &["{T}: Add {C}.", "{T}: Add {W} or {U}. Activate only if this land entered this turn or if you control a basic land."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.lp_pb.w5c_meta5.colors_if_new_or_basic = [true, true, false, false, false];
            },
        ),
        "Training Compound" => s(
            &["{T}: Add {C}.", "{T}: Add {R} or {G}. Activate only if this land entered this turn or if you control a basic land."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.lp_pb.w5c_meta5.colors_if_new_or_basic = [false, false, false, true, true];
            },
        ),
        "Kroxa, Titan of Death's Hunger" => s(
            &[
                "When Kroxa enters, sacrifice it unless it escaped.",
                "Whenever Kroxa enters or attacks, each opponent discards a card, then each opponent who didn't discard a nonland card this way loses 3 life.",
                "Escape—{B}{B}{R}{R}, Exile five other cards from your graveyard.",
            ],
            |d, _| {
                d.lp_pb.w5c_meta5.tracks = true;
                on(d, When::Enters, vec![], vec![Effect::SacrificeSourceUnlessEscaped]);
                // For each opponent: 3 if they discarded no nonland card in this resolution.
                let nonland = leak(m5(K::DiscardedThisWay { who: W::Each, nonland: true }));
                let three = N::Times(3, leak(m5(K::Zero(nonland))));
                for when in [When::Enters, When::Attacks] {
                    let effects = vec![Effect::Discard { who: Who::EachOpponent, n: 1 }, run(three, Do::LoseLife(W::Opponents))];
                    on(d, when, vec![], effects);
                }
                d.mana_ext.escape = Some((ManaCost::parse("{B}{B}{R}{R}").expect("cost"), 5, 0));
            },
        ),
        "Fear of Missing Out" => s(
            &[
                "When this creature enters, discard a card, then draw a card.",
                "Delirium — Whenever this creature attacks for the first time each turn, if there are four or more card types among cards in your graveyard, untap target creature. After this phase, there is an additional combat phase.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![discard(1), draw(1)]);
                let effects = vec![Effect::UntapTarget(0), Effect::AdditionalCombatAfterThisPhase];
                let delirium = Condition::W5cMeta5(W5cMeta5If::Delirium);
                conditional(d, When::AttacksFirstTimeEachTurn, delirium, vec![CREATURE], effects);
            },
        ),
        "Hexhaven Invigorator" => s(
            &["Whenever this creature is dealt damage, you may search your library for up to that many land cards, put them onto the battlefield tapped, then shuffle."],
            |d, _| {
                let lands = W5cMeta5Effect::SearchN { count: &N::Amount, what: SearchFor::Land, to: SearchTo::Battlefield { tapped: true } };
                may(d, When::DealtDamage, vec![], vec![Effect::LaneW5cMeta5(lands)]);
            },
        ),
        _ => None,
    }
}

pub const W5_META5_SCRIPTED: &[&str] = &[
    "Consult the Star Charts",
    "Fomori Vault",
    "Flow State",
    "Torch the Tower",
    "Violent Urge",
    "Boomerang Basics",
    "Quag Feast",
    "Cut Propulsion",
    "The Misty Mountains Cold",
    "Raven Eagle",
    "Emergency Eject",
    "Tribal Flames",
    "Territorial Kavu",
    "Seasoned Pyromancer",
    "Obsessive Pursuit",
    "Dark Matter Manipulator",
    "Mathemagics",
    "Cruel Calculations",
    "Kutzil's Flanker",
    "Gev, Scaled Scorch",
    "Darklight Phoenix",
    "Omnath, Locus of Creation",
    "Drown in the Loch",
    "Spellstutter Sprite",
    "Madcap Experiment",
    "Goblin Charbelcher",
    "Tasha's Hideous Laughter",
    "Ensnaring Bridge",
    "Fallaji Archaeologist",
    "Gleaming Bastion",
    "Training Compound",
    "Kroxa, Titan of Death's Hunger",
    "Fear of Missing Out",
    "Hexhaven Invigorator",
];
