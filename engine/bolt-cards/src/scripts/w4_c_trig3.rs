//! Push 4 core piece trig3: triggers on damage to players, attacks and players losing
//! (bolt-core/src/game/w4c_trig3.rs). Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_trig3.rs.

use super::*;
use bolt_core::effect::{W3cBAct, W3cBEffect, W3cBWho, W3cHCount, W3cHSet};
use bolt_core::game::w3c_a::{W3cACount as N, W3cADo as Do, W3cAEffect, W3cATo as To, W3cAWho as W};
use bolt_core::game::w4c_trig3::{W4cTrig3Effect as Trig3, W4cTrig3When as When3};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};
const YOUR_OTHER_CREATURE: Filter = Filter {
    other: true,
    ..YOUR_CREATURE
};
static YOUR_OTHERS: Filter = YOUR_OTHER_CREATURE;

const fn trig3(e: Trig3) -> Effect {
    Effect::LaneW4cTrig3(e)
}

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// The card pools are built once per process, so this leaks a few small lists, once.
fn fx(v: Vec<Effect>) -> &'static [Effect] {
    v.leak()
}

/// Extort (CR 702.101), as lane v's.
fn extort(d: &mut CardDef) {
    let pay = Effect::MayPay(ManaCost::parse("{W/B}").expect("cost"));
    let drain = vec![
        pay,
        // More than two players: each opponent loses 1 and you gain the total (replaces the next
        // two effects, the two-player drain; game/mp_pb.rs).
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
        "Awaken the Sky Tyrant" => s(
            &["When a source an opponent controls deals damage to you, sacrifice this enchantment. If you do, create a 5/5 red Dragon creature token with flying."],
            |d, t| {
                let dragon = Effect::CreateToken { who: Who::You, def: t.red_dragon_5, n: 1 };
                let sacrifice = Effect::LaneW3cB(W3cBEffect::Must {
                    who: W3cBWho::You,
                    act: W3cBAct::SacrificeSource,
                    then: fx(vec![dragon]),
                    otherwise: &[],
                });
                on(d, When::LaneW4cTrig3(When3::OpponentsSourceDealsToYou), vec![], vec![sacrifice]);
            },
        ),
        "Niv-Mizzet, Dracogenius" => s(
            &[
                "Whenever Niv-Mizzet deals damage to a player, you may draw a card.",
                "{U}{R}: Niv-Mizzet deals 1 damage to any target.",
            ],
            |d, _| {
                may(d, When::LaneW4cTrig3(When3::ThisDealsToPlayer), vec![], vec![draw(1)]);
                activated(d, "{U}{R}", false, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
            },
        ),
        "Ohran Viper" => s(
            &[
                "Whenever this creature deals combat damage to a creature, destroy that creature at end of combat.",
                "Whenever this creature deals combat damage to a player, you may draw a card.",
            ],
            |d, _| {
                on(d, When::LaneW4cTrig3(When3::ThisHitsCreature), vec![], vec![trig3(Trig3::DestroyThatAtEndOfCombat)]);
                may(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
            },
        ),
        "Szadek, Lord of Secrets" => s(
            &["If Szadek would deal combat damage to a player, instead put that many +1/+1 counters on Szadek and that player mills that many cards."],
            |d, _| d.zones.w4c_trig3.combat_damage_mills = true,
        ),
        "Mathas, Fiend Seeker" => s(
            &["At the beginning of your end step, put a bounty counter on target creature an opponent controls. For as long as that creature has a bounty counter on it, it has \"When this creature dies, each opponent draws a card and gains 2 life.\""],
            |d, _| on(d, When::EndStep { your_turn_only: true }, vec![OPP_CREATURE], vec![trig3(Trig3::BountyCounter(0))]),
        ),
        "Blood Tyrant" => s(
            &[
                "At the beginning of your upkeep, each player loses 1 life. Put a +1/+1 counter on this creature for each 1 life lost this way.",
                "Whenever a player loses the game, put five +1/+1 counters on this creature.",
            ],
            |d, _| {
                let upkeep = When::Upkeep { your_turn_only: true };
                on(d, upkeep, vec![], vec![trig3(Trig3::EachPlayerLosesToGrow(1))]);
                on(d, When::LaneW4cTrig3(When3::PlayerLoses), vec![], vec![Effect::CountersSelf { n: 5 }]);
            },
        ),
        "Treasury Thrull" => s(
            &["Extort", "Whenever this creature attacks, you may return target artifact, creature, or enchantment card from your graveyard to your hand."],
            |d, _| {
                extort(d);
                let card = graveyard_cards(false, Controller::You);
                may(d, When::Attacks, vec![card], vec![trig3(Trig3::ReturnArtifactCreatureEnchantment(0))]);
            },
        ),
        "Varina, Lich Queen" => s(
            &[
                "Whenever you attack with one or more Zombies, draw that many cards, then discard that many cards. You gain that much life.",
                "{2}, Exile two cards from your graveyard: Create a tapped 2/2 black Zombie creature token.",
            ],
            |d, t| {
                let loot = vec![
                    run(N::Amount, Do::Draw(W::You)),
                    run(N::Amount, Do::Discard(W::You)),
                    run(N::Amount, Do::GainLife(W::You)),
                ];
                on(d, When::LaneW4cTrig3(When3::YouAttackWith("Zombie")), vec![], loot);
                let zombie = run(N::Fixed(1), Do::TokensTapped { def: t.zombie });
                let n = activated(d, "{2}", false, vec![], vec![zombie]);
                // The player names both cards: forage's machinery without the Food, for two cards.
                d.activated[n].forage = true;
                d.lp_hz.forage_named = true;
                d.lp_pd.forage_cards_only = true;
                d.zones.w4c_trig3.exile_two_cards = true;
            },
        ),
        "Price of Knowledge" => s(
            &[
                "Players have no maximum hand size.",
                "At the beginning of each opponent's upkeep, this enchantment deals damage to that player equal to the number of cards in that player's hand.",
            ],
            |d, _| {
                d.lp_pb.players_no_max_hand_size = true;
                // An opponent's upkeep is one that isn't yours; "that player" is the active player.
                let hurt = run(N::Hand(W::Active), Do::Damage(To::Players(W::Active)));
                conditional(d, When::Upkeep { your_turn_only: false }, Condition::NotYourTurn, vec![], vec![hurt]);
            },
        ),
        "Lone Revenant" => s(
            &["Whenever this creature deals combat damage to a player, if you control no other creatures, look at the top four cards of your library. Put one of them into your hand and the rest on the bottom of your library in any order."],
            |d, _| {
                let alone = Condition::W3cHLessThan(W3cHCount::Size(W3cHSet::Filter(&YOUR_OTHERS)), 1);
                let look = Effect::LookAtTop {
                    n: 4,
                    pick: Pick::Any,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomAnyOrderTakeOne,
                };
                conditional(d, When::DealsCombatDamageToPlayer, alone, vec![], vec![look]);
            },
        ),
        "Curse of Inertia" => s(
            &[
                "Enchant player",
                "Whenever a player attacks enchanted player with one or more creatures, that attacking player may tap or untap target permanent of their choice.",
            ],
            |d, _| {
                d.aura = true;
                spell(d, vec![Filter::PLAYER], vec![]);
                let theirs = trig3(Trig3::AttackerMayTapOrUntap(0));
                on(d, When::LaneW4cTrig3(When3::EnchantedPlayerAttacked), vec![PERMANENT], vec![theirs]);
            },
        ),
        "Varchild, Betrayer of Kjeldor" => s(
            &[
                "Whenever Varchild deals combat damage to a player, that player creates that many 1/1 red Survivor creature tokens.",
                "Survivors your opponents control can't block, and they can't attack you or planeswalkers you control.",
                "When Varchild leaves the battlefield, gain control of all Survivors.",
            ],
            |d, t| {
                let survivors = Do::Tokens { who: W::About, def: t.grown("survivor_1_1_red") };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![run(N::Amount, survivors)]);
                d.zones.w4c_trig3.opponents_cant_fight_with = Some("Survivor");
                on(d, When::LeavesBattlefield, vec![], vec![trig3(Trig3::GainControlOfAll("Survivor"))]);
            },
        ),
        "We Ride at Dawn" => s(
            &[
                "Legendary creature spells you cast have convoke.",
                "Whenever your commander attacks, create a 1/1 red Mercenary creature token with \"{T}: Target creature you control gets +1/+0 until end of turn. Activate only as a sorcery.\"",
            ],
            |d, t| {
                d.zones.w4c_trig3.legendary_creatures_convoke = true;
                let mercenary = Effect::CreateToken { who: Who::You, def: t.grown("mercenary_1_1_red_pump"), n: 1 };
                on(d, When::LaneW4cTrig3(When3::YourCommanderAttacks), vec![], vec![mercenary]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_TRIG3_SCRIPTED: &[&str] = &[
    "Awaken the Sky Tyrant",
    "Niv-Mizzet, Dracogenius",
    "Ohran Viper",
    "Szadek, Lord of Secrets",
    "Mathas, Fiend Seeker",
    "Blood Tyrant",
    "Treasury Thrull",
    "Varina, Lich Queen",
    "Price of Knowledge",
    "Lone Revenant",
    "Curse of Inertia",
    "Varchild, Betrayer of Kjeldor",
    "We Ride at Dawn",
];
