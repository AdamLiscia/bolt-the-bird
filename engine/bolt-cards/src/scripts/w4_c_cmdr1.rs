//! Push 4 core, lane cmdr1: precon commanders that no other lane had (engine: bolt-core/src/game/w4c_cmdr1.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_cmdr1.rs. "[This] can be your commander" is a
//! deckbuilding permission: the engine takes any commander.

use super::*;
use bolt_core::effect::{W3cObjs, W3cRider, W3cTokens};
use bolt_core::game::w3c_a::{W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn, W3cATo, W3cAWhat, W3cAWho};
use bolt_core::game::w3c_c::w3c_also;
use bolt_core::W4cFacedownWhen;
use bolt_core::{W3cDAmount, W3cDSpellCost, W3cDSpells, W3cECards, W3cEFrom, W3cEOnce, W3cEWay};
use bolt_core::{W3cHEffect, W3cHFrom, W3cHKinds, W4CMDR1_INFECTION};
use bolt_core::{W4cCmdr1Cards, W4cCmdr1Effect as E, W4cCmdr1From, W4cCmdr1When as W};
use bolt_core::{W4cP1Event, W4cP1Was, W4cP1When, W4cP1Who, W4cP1Whose};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

fn e(effect: E) -> Effect {
    Effect::LaneW4cCmdr1(effect)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Yennett, Cryptic Sovereign" => s(
            &["Whenever Yennett attacks, reveal the top card of your library. You may cast it without paying its mana cost if its mana value is odd. If you don't cast it, draw a card."],
            |d, _| on(d, When::Attacks, vec![], vec![e(E::RevealTopCastFreeIfOddElseDraw)]),
        ),
        "Teferi, Temporal Archmage" => s(
            &[
                "+1: Look at the top two cards of your library. Put one of them into your hand and the other on the bottom of your library.",
                "−1: Untap up to four target permanents.",
                "−10: You get an emblem with \"You may activate loyalty abilities of planeswalkers you control on any player's turn any time you could cast an instant.\"",
                "Teferi, Temporal Archmage can be your commander.",
            ],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 2,
                    pick: Pick::Any,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomAnyOrderTakeOne,
                };
                loyalty(d, 1, Ability::new(vec![], vec![look]));
                let untap = (0..4).map(Effect::UntapTarget).collect();
                loyalty(d, -1, up_to(vec![PERMANENT; 4], untap));
                let emblem = Effect::Emblem(EmblemKind::W4cCmdr1LoyaltyAnyTime);
                loyalty(d, -10, Ability::new(vec![], vec![emblem]));
            },
        ),
        "Commodore Guff" => s(
            &[
                "At the beginning of your end step, put a loyalty counter on another target planeswalker you control.",
                "+1: Create a 1/1 red Wizard creature token with \"{T}: Add {R}. Spend this mana only to cast a planeswalker spell.\"",
                "−3: You draw X cards and Commodore Guff deals X damage to each opponent, where X is the number of planeswalkers you control.",
                "Commodore Guff can be your commander.",
            ],
            |d, t| {
                let walker = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: true,
                    other: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                on(d, When::EndStep { your_turn_only: true }, vec![walker], vec![e(E::LoyaltyCounter(0))]);
                let wizard = t.grown("wizard_1_1_red_planeswalker_mana");
                loyalty(d, 1, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: wizard, n: 1 }]));
                // One X, counted before the draw.
                let x = W3cAEffect::Keep(N::Permanents(W3cAWho::You, W3cAWhat::PLANESWALKER)).effect();
                let cards = W3cAEffect::Run(N::Kept, Do::Draw(W3cAWho::You)).effect();
                let burn = W3cAEffect::Run(N::Kept, Do::Damage(W3cATo::Players(W3cAWho::Opponents))).effect();
                loyalty(d, -3, Ability::new(vec![], vec![x, cards, burn]));
            },
        ),
        "Gimbal, Gremlin Prodigy" => s(
            &[
                "Artifact creatures you control have trample.",
                "At the beginning of your end step, create a 0/0 red Gremlin artifact creature token. Put X +1/+1 counters on it, where X is the number of differently named artifact tokens you control.",
            ],
            |d, t| {
                static_on(d, Scope::YourArtifactCreatures, false, Keywords::TRAMPLE);
                let def = t.grown("gremlin_0_0_red_artifact");
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![e(E::TokenCountersPerArtifactTokenName { def })]);
            },
        ),
        "Arahbo, Roar of the World" => s(
            &[
                "Eminence — At the beginning of combat on your turn, if Arahbo is in the command zone or on the battlefield, another target Cat you control gets +3/+3 until end of turn.",
                "Whenever another Cat you control attacks, you may pay {1}{G}{W}. If you do, it gains trample and gets +X/+X until end of turn, where X is its power.",
            ],
            |d, _| {
                let cat = Filter { other: true, subtype: Some("Cat"), ..YOUR_CREATURE };
                on(d, When::W4cCmdr1(W::EminenceBeginCombat), vec![cat], vec![e(E::EminencePump { slot: 0, n: 3 })]);
                let it = Filter { triggering: true, ..CREATURE };
                let pay = Effect::MayPay(ManaCost::parse("{1}{G}{W}").expect("cost"));
                let attacks = When::W4cCmdr1(W::AnotherSubtypeYouControlAttacks("Cat"));
                on(d, attacks, vec![it], vec![pay, e(E::TrampleAndPumpByItsPower(0))]);
            },
        ),
        "Disa the Restless" => s(
            &[
                "Whenever a Lhurgoyf permanent card is put into your graveyard from anywhere other than the battlefield, put it onto the battlefield.",
                "Whenever one or more creatures you control deal combat damage to a player, create a Tarmogoyf token.",
            ],
            |d, t| {
                let milled = When::W4cCmdr1(W::SubtypeCardToYourGraveyard("Lhurgoyf"));
                on(d, milled, vec![], vec![e(E::TriggeringCardOntoBattlefield)]);
                let goyf = Effect::CreateToken { who: Who::You, def: t.grown("tarmogoyf"), n: 1 };
                on(d, When::YourCreaturesDealCombatDamageToPlayer, vec![], vec![goyf]);
            },
        ),
        "The Fourth Doctor" => s(
            &[
                "You may look at the top card of your library any time.",
                "Would You Like A...? — Once each turn, you may play a historic land or cast a historic spell from the top of your library. When you do, create a Food token.",
            ],
            |d, t| {
                // Looking at the top card is information only.
                d.zones.w3c_e.ways = vec![W3cEWay {
                    from: W3cEFrom::W4cCmdr1(W4cCmdr1From::LibraryTop),
                    cards: W3cECards::W4cCmdr1(W4cCmdr1Cards::Historic),
                    lands: true,
                    once: W3cEOnce::EachTurn,
                    ..W3cEWay::NONE
                }];
                let food = Effect::CreateToken { who: Who::You, def: t.food, n: 1 };
                on(d, When::W4cCmdr1(W::UsedItsWay), vec![], vec![food]);
            },
        ),
        "Galea, Kindler of Hope" => s(
            &[
                "You may look at the top card of your library any time.",
                "You may cast Aura and Equipment spells from the top of your library. When you cast an Equipment spell this way, it gains \"When this Equipment enters, attach it to target creature you control.\"",
            ],
            |d, _| {
                // Looking at the top card is information only.
                d.zones.w3c_e.ways = vec![W3cEWay {
                    from: W3cEFrom::W4cCmdr1(W4cCmdr1From::LibraryTop),
                    cards: W3cECards::W4cCmdr1(W4cCmdr1Cards::AuraOrEquipment),
                    ..W3cEWay::NONE
                }];
            },
        ),
        "Kadena, Slinking Sorcerer" => s(
            &[
                "The first face-down creature spell you cast each turn costs {3} less to cast.",
                "Whenever a face-down creature you control enters, draw a card.",
            ],
            |d, _| {
                d.mana_ext.w3c_d.spell_costs.push(W3cDSpellCost {
                    first_each_turn: true,
                    ..W3cDSpellCost::less(W3cDSpells::FaceDownCreature, W3cDAmount::Flat(3))
                });
                let enters = When::W4cFacedown(W4cFacedownWhen::FaceDownCreatureEnters);
                on(d, enters, vec![], vec![draw(1)]);
            },
        ),
        "Firkraag, Cunning Instigator" => s(
            &[
                "Whenever one or more Dragons you control attack an opponent, goad target creature that player controls.",
                "Whenever a creature deals combat damage to one of your opponents, if that creature had to attack this combat, you put a +1/+1 counter on Firkraag and you draw a card.",
            ],
            |d, _| {
                let theirs = Filter { lppa_about_controls: true, ..OPP_CREATURE };
                let attack = When::W4cCmdr1(W::SubtypeYouControlAttackOpponent("Dragon"));
                on(d, attack, vec![theirs], vec![Effect::Goad(0)]);
                let hits = When::W4cCmdr1(W::ForcedAttackerHitsOpponent);
                on(d, hits, vec![], vec![Effect::CountersSelf { n: 1 }, draw(1)]);
            },
        ),
        "Henzie \"Toolbox\" Torre" => s(
            &[
                "Each creature spell you cast with mana value 4 or greater has blitz. The blitz cost is equal to its mana cost.",
                "Blitz costs you pay cost {1} less for each time you've cast your commander from the command zone this game.",
            ],
            |d, _| {
                d.zones.w3c_e.ways = vec![W3cEWay {
                    from: W3cEFrom::W4cCmdr1(W4cCmdr1From::Blitz),
                    cards: W3cECards::W4cCmdr1(W4cCmdr1Cards::BigCreature),
                    alternative: true,
                    ..W3cEWay::NONE
                }];
                // Blitz's "When this creature dies, draw a card", for the creatures; the second line goes
                // by this trigger too.
                on(d, When::W4cCmdr1(W::BlitzDies), vec![], vec![draw(1)]);
            },
        ),
        "Archangel Avacyn" => s(
            &[
                "When Archangel Avacyn enters, creatures you control gain indestructible until end of turn.",
                "When a non-Angel creature you control dies, transform Archangel Avacyn at the beginning of the next upkeep.",
                "Back: When this creature transforms into Avacyn, the Purifier, it deals 3 damage to each other creature and each opponent.",
            ],
            |d, _| {
                let safe = Effect::GrantAll { who: Who::You, keywords: Keywords::INDESTRUCTIBLE };
                on(d, When::Enters, vec![], vec![safe]);
                const NOT_ANGEL: &[W4cP1Was] = &[W4cP1Was::Creature, W4cP1Was::NotSubtype("Angel")];
                let dies = W4cP1When::new(W4cP1Event::Dies, W4cP1Who::Any, W4cP1Whose::You, NOT_ANGEL);
                on(d, When::LaneW4cP1(dies), vec![], vec![e(E::TransformAtNextUpkeep)]);
                let others = W3cAWhat { other: true, ..W3cAWhat::CREATURE };
                let hit = |to| W3cAEffect::Run(N::Fixed(3), Do::Damage(to)).effect();
                let creatures = hit(W3cATo::Objects(W3cAOn::Each(W3cAWho::Everyone, others)));
                let players = hit(W3cATo::Players(W3cAWho::Opponents));
                let b = d.back.as_mut().expect("Avacyn, the Purifier");
                on(b, When::TransformsIntoThisFace, vec![], vec![creatures, players]);
            },
        ),
        "Genestealer Patriarch" => s(
            &[
                "Genestealer's Kiss — Whenever this creature attacks, put an infection counter on target creature defending player controls.",
                "Children of the Cult — Whenever a creature with an infection counter on it dies, you create a token that's a copy of that creature, except it's a Tyranid in addition to its other types.",
            ],
            |d, _| {
                const INFECTION: W3cHKinds = W3cHKinds::One(W4CMDR1_INFECTION);
                let kiss = Effect::LaneW3cH(W3cHEffect::Put { on: W3cHFrom::Slot(0), kind: INFECTION, n: 1 });
                let theirs = Filter { mp_that_player: true, ..OPP_CREATURE };
                on(d, When::Attacks, vec![theirs], vec![kiss]);
                const INFECTED: &[W4cP1Was] = &[W4cP1Was::Creature, W4cP1Was::HadCounters(INFECTION)];
                let dies = W4cP1When::new(W4cP1Event::Dies, W4cP1Who::Any, W4cP1Whose::Anyone, INFECTED);
                let child = W3cTokens {
                    rider: Some(W3cRider(|c| w3c_also(c, &["Tyranid"]))),
                    ..W3cTokens::of(W3cObjs::Extra)
                };
                on(d, When::LaneW4cP1(dies), vec![], vec![child.effect()]);
            },
        ),
        "Skeleton Crew" => s(
            &[
                "Each other creature you control that's a Skeleton or Pirate gets +1/+1.",
                "Whenever one or more creature cards leave your graveyard, create a 2/2 black Skeleton Pirate creature token.",
                "{5}{B}: Return this card from your graveyard to the battlefield tapped.",
            ],
            |d, t| {
                let crew = Scope::W4cCmdr1OtherYourAnySubtype(&["Skeleton", "Pirate"]);
                static_on(d, crew, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness) = (1, 1);
                let token = Effect::CreateToken { who: Who::You, def: t.grown("skeleton_pirate_2_2_black"), n: 1 };
                on(d, When::W4cCmdr1(W::CreatureCardsLeaveYourGraveyard), vec![], vec![token]);
                let n = activated(d, "{5}{B}", false, vec![], vec![Effect::ReturnSelfTapped]);
                d.activated[n].from_graveyard = true;
            },
        ),
        _ => None,
    }
}

pub const W4_C_CMDR1_SCRIPTED: &[&str] = &[
    "Yennett, Cryptic Sovereign",
    "Teferi, Temporal Archmage",
    "Commodore Guff",
    "Gimbal, Gremlin Prodigy",
    "Arahbo, Roar of the World",
    "Disa the Restless",
    "The Fourth Doctor",
    "Galea, Kindler of Hope",
    "Kadena, Slinking Sorcerer",
    "Firkraag, Cunning Instigator",
    "Henzie \"Toolbox\" Torre",
    "Archangel Avacyn",
    "Genestealer Patriarch",
    "Skeleton Crew",
];
