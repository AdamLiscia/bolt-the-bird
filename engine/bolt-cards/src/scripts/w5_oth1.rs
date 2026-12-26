//! Cards push 5, core lane oth1: the cards its pieces unlock (bolt-core game/w5c_oth1.rs):
//! triggers (dies by subtype, once-each-turn batches, the monarch changing hands, explore, cast
//! colors, first enchantment, damage to a player, a player losing, loyalty activations, attacks with
//! a keyword or while saddled), blocking and attack rules, activation conditions, a mill
//! replacement and a few effects. Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json.
//! Tests: tests/w5_oth1.rs (cards) and tests/w5_core_oth1.rs (the pieces).
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cATo as To, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::{W5cOth1Effect, W5cOth1Ext, W5cOth1If, W5cOth1When as OW};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

fn when(w: OW) -> When {
    When::LaneW5cOth1(w)
}

fn cond(c: W5cOth1If) -> Condition {
    Condition::W5cOth1(c)
}

fn lane(e: W5cOth1Effect) -> Effect {
    Effect::LaneW5cOth1(e)
}

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

fn ext(d: &mut CardDef) -> &mut W5cOth1Ext {
    &mut d.lp_pb.w5c_oth1
}

/// Bit masks for [`OW::OpponentCastsColors`] (`Color` order, WUBRG).
const BLUE: u8 = 1 << 1;
const BLACK: u8 = 1 << 2;

/// Saddle N (as The Gitrog's).
fn saddle(d: &mut CardDef, n: u8) {
    let k = activated(d, "", false, vec![], vec![Effect::BecomeSaddled]);
    d.activated[k].saddle = n;
    d.activated[k].sorcery = true;
    d.activated[k].victim_in_extra = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- dies triggers ----
        // Menace from its oracle keywords. Its own death counts (a nontoken Knight you control).
        "Locthwain Lancer" => s(
            &["Whenever a nontoken Knight you control dies, each opponent loses 1 life and you draw a card."],
            |d, _| {
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, draw(1)];
                on(d, when(OW::NontokenSubtypeYouControlDies("Knight")), vec![], drain);
            },
        ),
        // The Thopter as Thopter Assembly's (1/1 colorless flier).
        "Thopter Shop" => s(
            &[
                "Whenever one or more artifact creatures you control die, draw a card. This ability triggers only once each turn.",
                "{2}{W}, {T}: Create a 1/1 colorless Thopter artifact creature token with flying.",
            ],
            |d, t| {
                on(d, when(OW::ArtifactCreaturesYouControlDieOnceEachTurn), vec![], vec![draw(1)]);
                let thopter = Effect::CreateToken { who: Who::You, def: t.thopter, n: 1 };
                activated(d, "{2}{W}", true, vec![], vec![thopter]);
            },
        ),
        // Flying from its oracle keywords.
        "Great Fierce Bee" => s(
            &["Whenever one or more other creatures die, scry 1."],
            |d, _| on(d, when(OW::OtherCreaturesDie), vec![], vec![Effect::Scry { n: 1 }]),
        ),
        // ---- the monarch ----
        "Knights of the Black Rose" => s(
            &[
                "When this creature enters, you become the monarch.",
                "Whenever an opponent becomes the monarch, if you were the monarch as the turn began, that player loses 2 life and you gain 2 life.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                let drain = vec![
                    Effect::LoseLife { who: Who::ThatPlayer, n: 2 },
                    Effect::GainLife { who: Who::You, n: 2 },
                ];
                on(d, when(OW::OpponentBecomesMonarchIfYouWere), vec![], drain);
            },
        ),
        "Azure Fleet Admiral" => s(
            &[
                "When this creature enters, you become the monarch.",
                "This creature can't be blocked by creatures the monarch controls.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                ext(d).unblockable_by_monarch = true;
            },
        ),
        // ---- enters triggers ----
        // Flying from its oracle keywords; its power as it enters (after enters-with counters).
        "Serra Redeemer" => s(
            &["Whenever another creature you control with power 2 or less enters, put two +1/+1 counters on that creature."],
            |d, _| {
                let it = Filter { triggering: true, ..CREATURE };
                let w = when(OW::AnotherCreatureYouControlEntersWithPowerAtMost(2));
                on(d, w, vec![it], vec![Effect::Counters { slot: 0, n: 2 }]);
            },
        ),
        "HYDRA Assault Robot" => s(
            &["Whenever another Villain and/or artifact you control enters, this creature deals 1 damage to target opponent."],
            |d, _| {
                let w = when(OW::AnotherSubtypeOrArtifactYouControlEnters("Villain"));
                on(d, w, vec![OPPONENT], vec![damage(1, Recipient::Target(0))]);
            },
        ),
        // ---- attack triggers ----
        // For Mirrodin! as Kemba's Banner's.
        "Glimmer Lens" => s(
            &[
                "For Mirrodin!",
                "Whenever equipped creature and at least one other creature attack, draw a card.",
                "Equip {1}{W}",
            ],
            |d, t| {
                let rebel = Effect::CreateToken { who: Who::You, def: t.rebel, n: 1 };
                on(d, When::Enters, vec![], vec![rebel, Effect::AttachToCreated]);
                on(d, when(OW::EquippedAndAnotherAttack), vec![], vec![draw(1)]);
                equip(d, "{1}{W}");
            },
        ),
        // Suspect as Hot Pursuit's (lane O).
        "J. Jonah Jameson" => s(
            &[
                "When J. Jonah Jameson enters, suspect up to one target creature.",
                "Whenever a creature you control with menace attacks, create a Treasure token.",
            ],
            |d, t| {
                let suspect = Effect::LaneLpO(bolt_core::LpOEffect::Suspect(0));
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![CREATURE], vec![suspect]) });
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                on(d, when(OW::CreatureYouControlWithKeywordAttacks(Keywords::MENACE)), vec![], vec![treasure]);
            },
        ),
        // The counter cost as Mindless Automaton's; saddle as The Gitrog's.
        "District Mascot" => s(
            &[
                "This creature enters with a +1/+1 counter on it.",
                "{1}{G}, Remove two +1/+1 counters from this creature: Destroy target artifact.",
                "Whenever this creature attacks while saddled, put a +1/+1 counter on it.",
                "Saddle 1",
            ],
            |d, _| {
                d.enters_counters = Some((1, Condition::Always));
                let n = activated(d, "{1}{G}", false, vec![ARTIFACT], vec![Effect::Destroy(0)]);
                d.activated[n].remove_plus_counters = 2;
                on(d, when(OW::AttacksWhileSaddled), vec![], vec![Effect::CountersSelf { n: 1 }]);
                saddle(d, 1);
            },
        ),
        // ---- explore, casts, damage, losing, loyalty ----
        "Merfolk Cave-Diver" => s(
            &["Whenever a creature you control explores, this creature gets +1/+0 until end of turn and can't be blocked this turn."],
            |d, _| {
                let fx = vec![
                    Effect::PumpSelf { power: 1, toughness: 0 },
                    Effect::GrantSelf { keywords: Keywords::UNBLOCKABLE },
                ];
                on(d, when(OW::CreatureYouControlExplores), vec![], fx);
            },
        ),
        "Mold Adder" => s(
            &["Whenever an opponent casts a blue or black spell, you may put a +1/+1 counter on this creature."],
            |d, _| may(d, when(OW::OpponentCastsColors(BLUE | BLACK)), vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        // The scale as Ethereal Armor's (`Scale::PerEnchantmentYouControl`).
        "Tuvasa the Sunlit" => s(
            &[
                "Tuvasa gets +1/+1 for each enchantment you control.",
                "Whenever you cast your first enchantment spell each turn, draw a card.",
            ],
            |d, _| {
                d.statics.push(Static {
                    subtype: None,
                    lose_abilities: false,
                    base_pt: None,
                    protection: [false; 5],
                    scale: Some(Scale::PerEnchantmentYouControl),
                    scope: Scope::This,
                    your_turn_only: false,
                    condition: None,
                    power: 1,
                    toughness: 1,
                    keywords: Keywords::NONE,
                    set_colors: None,
                    becomes_land: false,
                });
                on(d, when(OW::YouCastFirstEnchantmentEachTurn), vec![], vec![draw(1)]);
            },
        ),
        // Flying from its oracle keywords; the pinger as Prodigal Pyromancer's.
        "Niv-Mizzet, Dracogenius" => s(
            &[
                "Whenever Niv-Mizzet deals damage to a player, you may draw a card.",
                "{U}{R}: Niv-Mizzet deals 1 damage to any target.",
            ],
            |d, _| {
                may(d, when(OW::DealsDamageToPlayer), vec![], vec![draw(1)]);
                activated(d, "{U}{R}", false, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
            },
        ),
        // Menace from its oracle keywords.
        "Master of Barbs" => s(
            &["Whenever one or more opponents are dealt noncombat damage, creatures you control get +1/+0 until end of turn."],
            |d, _| {
                let pump = Effect::PumpAll { who: Who::You, power: 1, toughness: 0 };
                on(d, when(OW::OpponentsDealtNoncombatDamage), vec![], vec![pump]);
            },
        ),
        // Flying and trample from its oracle keywords.
        "Blood Tyrant" => s(
            &[
                "At the beginning of your upkeep, each player loses 1 life. Put a +1/+1 counter on this creature for each 1 life lost this way.",
                "Whenever a player loses the game, put five +1/+1 counters on this creature.",
            ],
            |d, _| {
                let drain = lane(W5cOth1Effect::EachPlayerLosesCountersPerLoss(1));
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![drain]);
                on(d, when(OW::PlayerLosesGame), vec![], vec![Effect::CountersSelf { n: 5 }]);
            },
        ),
        // The Cadet as Wesley Crusher's; the +1 as Cavalier of Flame's; the -3 as two damage runs
        // (each opponent's creatures, and your nontoken ones).
        "Ajani Unrelenting" => s(
            &[
                "Whenever you activate a loyalty ability, create a 2/2 colorless Wizard Soldier creature token named Cadet.",
                "+1: Creatures you control get +1/+0 and gain haste until end of turn.",
                "\u{2212}2: Discard your hand, then draw a card for each creature you control.",
                "\u{2212}3: Ajani deals 4 damage to each creature except for tokens you control.",
            ],
            |d, t| {
                let cadet = Effect::CreateToken { who: Who::You, def: t.grown("cadet"), n: 1 };
                on(d, when(OW::YouActivateLoyalty), vec![], vec![cadet]);
                let pump = vec![
                    Effect::PumpAll { who: Who::You, power: 1, toughness: 0 },
                    Effect::GrantAll { who: Who::You, keywords: Keywords::HASTE },
                ];
                loyalty(d, 1, Ability::new(vec![], pump));
                let draws = run(N::Permanents(W::You, What::CREATURE), Do::Draw(W::You));
                loyalty(d, -2, Ability::new(vec![], vec![Effect::YouDiscardHand, draws]));
                let theirs = run(N::Fixed(4), Do::Damage(To::Objects(On::Each(W::Opponents, What::CREATURE))));
                let mine = What { nontoken: true, ..What::CREATURE };
                let yours = run(N::Fixed(4), Do::Damage(To::Objects(On::Each(W::You, mine))));
                loyalty(d, -3, Ability::new(vec![], vec![theirs, yours]));
            },
        ),
        "Nanoform Sentinel" => s(
            &["Whenever this creature becomes tapped, untap another target permanent. This ability triggers only once each turn."],
            |d, _| {
                let other = Filter { other: true, ..PERMANENT };
                on(d, when(OW::BecomesTappedOnceEachTurn), vec![other], vec![Effect::UntapTarget(0)]);
            },
        ),
        // ---- blocking and attacking ----
        "Challenger Troll" => s(
            &["Each creature you control with power 4 or greater can't be blocked by more than one creature."],
            |d, _| ext(d).yours_power_at_least_max_one_blocker = 4,
        ),
        "Duskwatch Hunter" => s(
            &[
                "This creature can't be blocked by tokens.",
                "When this creature enters, put a +1/+1 counter on target creature.",
            ],
            |d, _| {
                ext(d).unblockable_by_tokens = true;
                on(d, When::Enters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        // Flying from its oracle keywords.
        "Blazing Archon" => s(&["Creatures can't attack you."], |d, _| {
            ext(d).creatures_cant_attack_you = true;
        }),
        // Defender from its oracle keywords.
        "Starfleet Spanner Jockey" => s(
            &["As long as you've cast a noncreature spell this turn, this creature can attack as though it didn't have defender."],
            |d, _| ext(d).attacks_despite_defender_if_cast_noncreature = true,
        ),
        // ---- conditions ----
        "Wary Farmer" => s(
            &["At the beginning of your end step, if another creature entered the battlefield under your control this turn, surveil 1."],
            |d, _| {
                let c = cond(W5cOth1If::AnotherCreatureEnteredUnderYouThisTurn);
                conditional(d, When::EndStep { your_turn_only: true }, c, vec![], vec![Effect::Surveil { n: 1 }]);
            },
        ),
        "Enterprising Scallywag" => s(
            &["At the beginning of your end step, if you descended this turn, create a Treasure token."],
            |d, t| {
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                let c = cond(W5cOth1If::YouDescendedThisTurn);
                conditional(d, When::EndStep { your_turn_only: true }, c, vec![], vec![treasure]);
            },
        ),
        // Changeling as Firdoch Core's.
        "Fire-Belly Changeling" => s(
            &[
                "Changeling",
                "{R}: This creature gets +1/+0 until end of turn. Activate no more than twice each turn.",
            ],
            |d, _| {
                d.changeling = true;
                let n = activated(d, "{R}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
                d.activated[n].lpa_only_if = Some(cond(W5cOth1If::SourceActivatedFewerThan(2)));
            },
        ),
        // The sacrifice as Mind Stone's; "Activate only if" as Rivendell's.
        "Blitzball" => s(
            &[
                "{T}: Add one mana of any color.",
                "GOOOOAAAALLL! \u{2014} {T}, Sacrifice this artifact: Draw two cards. Activate only if an opponent was dealt combat damage by a legendary creature this turn.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                let n = activated(d, "", true, vec![], vec![draw(2)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].lpa_only_if = Some(cond(W5cOth1If::OpponentDealtCombatDamageByLegendaryThisTurn));
            },
        ),
        // ---- effects ----
        "Living Library" => s(
            &["{6}, Sacrifice this creature: Choose target creature or planeswalker an opponent controls. Its owner shuffles it into their library."],
            |d, _| {
                let f = CREATURE_OR_PLANESWALKER.controlled_by(Controller::Opponent);
                let shuffle = lane(W5cOth1Effect::OwnerShufflesSlotIntoLibrary(0));
                let n = activated(d, "{6}", false, vec![f], vec![shuffle]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // The discount as Grand Arbiter Augustin IV's (`color_discounts`).
        "The Water Crystal" => s(
            &[
                "Blue spells you cast cost {1} less to cast.",
                "If an opponent would mill one or more cards, they mill that many cards plus four instead.",
                "{4}{U}{U}, {T}: Each opponent mills cards equal to the number of cards in your hand.",
            ],
            |d, _| {
                d.gr_pd.color_discounts = [0, 1, 0, 0, 0];
                ext(d).opponents_mill_plus = 4;
                let mill = run(N::Hand(W::You), Do::Mill(W::Opponents));
                activated(d, "{4}{U}{U}", true, vec![], vec![mill]);
            },
        ),
        // The draw as All-Fates Scroll's.
        "Deep Space Scan" => s(
            &["Strange new worlds \u{2014} Draw X cards, where X is the number of differently named lands you control. You have no maximum hand size until your next turn."],
            |d, _| {
                let draws = run(N::DistinctNames(W::You, What::LAND), Do::Draw(W::You));
                spell(d, vec![], vec![draws, lane(W5cOth1Effect::NoMaxHandSizeUntilYourNextTurn)]);
            },
        ),
        _ => None,
    }
}

pub const W5_OTH1_SCRIPTED: &[&str] = &[
    "Locthwain Lancer",
    "Thopter Shop",
    "Great Fierce Bee",
    "Knights of the Black Rose",
    "Azure Fleet Admiral",
    "Serra Redeemer",
    "HYDRA Assault Robot",
    "Glimmer Lens",
    "J. Jonah Jameson",
    "District Mascot",
    "Merfolk Cave-Diver",
    "Mold Adder",
    "Tuvasa the Sunlit",
    "Niv-Mizzet, Dracogenius",
    "Master of Barbs",
    "Blood Tyrant",
    "Ajani Unrelenting",
    "Nanoform Sentinel",
    "Challenger Troll",
    "Duskwatch Hunter",
    "Blazing Archon",
    "Starfleet Spanner Jockey",
    "Wary Farmer",
    "Enterprising Scallywag",
    "Fire-Belly Changeling",
    "Blitzball",
    "Living Library",
    "The Water Crystal",
    "Deep Space Scan",
];
