//! Playgroup decks, Mac lane R: K'rrik, Son of Yawgmoth (NL 99). Conventions: docs/lane-brief.md.
//! Card text: assets/CMD_oracle.json. Tests: tests/pg_lp_r.rs. Engine pieces:
//! bolt-core/src/game/lp_r.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpREffect;

fn lane(e: LpREffect) -> Effect {
    Effect::LaneLpR(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Dread" => s(
            &[
                "Whenever a creature deals damage to you, destroy it.",
                "When Dread is put into a graveyard from anywhere, shuffle it into its owner's library.",
            ],
            |d, _| {
                // As No Mercy and Vigor.
                let it = Filter { triggering: true, ..CREATURE };
                on(d, When::CreatureDealsDamageToYou, vec![it], vec![Effect::Destroy(0)]);
                on(d, When::PutIntoGraveyardFromAnywhere, vec![], vec![Effect::ShuffleSourceFromGraveyardIntoLibrary]);
            },
        ),
        "Geth, Lord of the Vault" => s(
            &["{X}{B}: Put target artifact or creature card with mana value X from an opponent's graveyard onto the battlefield tapped under your control. Then that player mills X cards."],
            |d, _| {
                let card = Filter {
                    artifact_or_creature_card: true,
                    mana_value_is_x: true,
                    ..graveyard_cards(false, Controller::Opponent)
                };
                activated(d, "{X}{B}", false, vec![card], vec![lane(LpREffect::ReanimateTappedThenOwnerMillsX(0))]);
            },
        ),
        "Gild" => s(
            &["Exile target creature. Create a Gold token."],
            |d, t| {
                let gold = Effect::CreateToken { who: Who::You, def: t.gold, n: 1 };
                spell(d, vec![CREATURE], vec![Effect::Exile(0), gold]);
            },
        ),
        "Gix's Command" => s(
            &[
                "Choose two \u{2014}",
                "\u{2022} Put two +1/+1 counters on up to one creature. It gains lifelink until end of turn.",
                "\u{2022} Destroy each creature with power 2 or less.",
                "\u{2022} Return up to two creature cards from your graveyard to your hand.",
                "\u{2022} Each opponent sacrifices a creature with the greatest power among creatures they control.",
            ],
            |d, _| {
                // The two modes chosen, as one mode for each pair (CR 700.2), in printed order. None
                // targets: the creature and the cards are chosen as the spell resolves.
                let part = |m: usize| match m {
                    0 => lane(LpREffect::TwoCountersLifelinkUpToOne),
                    1 => lane(LpREffect::DestroyAllCreaturesPowerAtMost(2)),
                    2 => lane(LpREffect::ReturnCreatureCardsUpTo(2)),
                    _ => Effect::SacrificeGreatestPower(Who::EachOpponent),
                };
                let mut pairs = Vec::new();
                for i in 0..4 {
                    for j in i + 1..4 {
                        pairs.push(Ability::new(vec![], vec![part(i), part(j)]));
                    }
                }
                modes(d, pairs);
            },
        ),
        "Grave Betrayal" => s(
            &["Whenever a creature you don't control dies, return it to the battlefield under your control with an additional +1/+1 counter on it at the beginning of the next end step. That creature is a black Zombie in addition to its other colors and types."],
            |d, _| {
                // Two players: a creature you don't control is an opponent's (as Liliana's emblem,
                // the creature card is the triggering slot).
                let it = Filter { triggering: true, ..graveyard_cards(true, Controller::Any) };
                let back = lane(LpREffect::ReturnAtNextEndStepAsBlackZombie(0));
                on(d, When::OpponentCreatureDies, vec![it], vec![back]);
            },
        ),
        "Harvester of Souls" => s(&["Whenever another nontoken creature dies, you may draw a card."], |d, _| {
            may(d, When::AnotherNontokenCreatureDies, vec![], vec![draw(1)]);
        }),
        "Lake of the Dead" => s(
            &[
                "If this land would enter, sacrifice a Swamp instead. If you do, put this land onto the battlefield. If you don't, put it into its owner's graveyard.",
                "{T}: Add {B}.",
                "{T}, Sacrifice a Swamp: Add {B}{B}{B}{B}.",
            ],
            |d, _| {
                // As it's played only, as Scorched Ruins (`Decision::LpRSacrificeSwamp`).
                d.lp_r.enters_sacrificing_a_swamp = true;
                d.mana = Some(ManaSource::of(&[Color::Black]));
                // A mana ability activated at priority, as Orcish Lumberjack's.
                let n = activated(d, "", true, vec![], vec![Effect::AddMana { color: Color::Black, n: 4 }]);
                d.activated[n].sacrifice_subtype = Some("Swamp");
            },
        ),
        "Lord of the Void" => s(
            &["Whenever this creature deals combat damage to a player, exile the top seven cards of that player's library, then put a creature card from among them onto the battlefield under your control."],
            |d, _| on(d, When::DealsCombatDamageToPlayer, vec![], vec![lane(LpREffect::ExileTopSevenPutCreature)]),
        ),
        "Malicious Affliction" => s(
            &[
                "Morbid \u{2014} When you cast this spell, if a creature died this turn, you may copy Malicious Affliction and may choose a new target for the copy.",
                "Destroy target nonblack creature.",
            ],
            |d, _| {
                spell(d, vec![Filter { not_color: Some(2), ..CREATURE }], vec![Effect::Destroy(0)]);
                // The copy's target is chosen anew (CR 707.10c), the same one allowed.
                let mut copy = Ability::new(vec![], vec![Effect::CopySourceSpell { storm: false }]).optional();
                copy.condition = Some(Condition::CreatureDiedThisTurn);
                d.triggers.push(Trigger { when: When::YouCastThis, ability: copy });
            },
        ),
        "Midnight Banshee" => s(
            &["Wither", "At the beginning of your upkeep, put a -1/-1 counter on each nonblack creature."],
            |d, _| {
                d.lp_r.wither = true;
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![lane(LpREffect::MinusCounterEachNonblack)]);
            },
        ),
        "Myojin of Night's Reach" => s(
            &[
                "Myojin of Night's Reach enters with a divinity counter on it if you cast it from your hand.",
                "Myojin of Night's Reach has indestructible as long as it has a divinity counter on it.",
                "Remove a divinity counter from Myojin of Night's Reach: Each opponent discards their hand.",
            ],
            |d, _| {
                // The divinity counter is its kind counter (`Object::kind_counters`).
                d.lp_r.enters_with_kind_counter_if_cast_from_hand = true;
                static_on(d, Scope::This, false, Keywords::INDESTRUCTIBLE);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::KindCountersAtLeast(1));
                let n = activated(d, "", false, vec![], vec![lane(LpREffect::EachOpponentDiscardsHand)]);
                d.activated[n].remove_kind_counters = 1;
            },
        ),
        "Reaper from the Abyss" => s(
            &["Morbid \u{2014} At the beginning of each end step, if a creature died this turn, destroy target non-Demon creature."],
            |d, _| {
                let non_demon = Filter { not_subtype: Some("Demon"), ..CREATURE };
                let mut ability = Ability::new(vec![non_demon], vec![Effect::Destroy(0)]);
                ability.condition = Some(Condition::CreatureDiedThisTurn);
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: false }, ability });
            },
        ),
        "The Haunt of Hightower" => s(
            &[
                "Whenever The Haunt of Hightower attacks, defending player discards a card.",
                "Whenever a card is put into an opponent's graveyard from anywhere, put a +1/+1 counter on The Haunt of Hightower.",
            ],
            |d, _| {
                d.mp_pc.role = bolt_core::MpPcRole::ThatPlayer; // multiplayer: game/mp_pc.rs
                // Two players: the defending player is the opponent.
                on(d, When::Attacks, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 1 }]);
                on(d, When::CardToOpponentsGraveyard, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Throne of Eldraine" => s(
            &[
                "As Throne of Eldraine enters, choose a color.",
                "{T}: Add four mana of the chosen color. Spend this mana only to cast monocolored spells of that color.",
                "{3}, {T}: Draw two cards. Spend only mana of the chosen color to activate this ability.",
            ],
            |d, _| {
                d.choose_color = true;
                d.mana_of_chosen_color = true;
                d.mana_amount = 4;
                d.lp_r.mana_only_monocolored_chosen_color = true;
                d.lp_r.abilities_chosen_color_mana_only = true;
                activated(d, "{3}", true, vec![], vec![draw(2)]);
            },
        ),
        "Visara the Dreadful" => s(&["{T}: Destroy target creature. It can't be regenerated."], |d, _| {
            activated(d, "", true, vec![CREATURE], vec![Effect::DestroyNoRegen(0)]);
        }),
        _ => None,
    }
}

pub const PG_LP_R_SCRIPTED: &[&str] = &[
    "Dread",
    "Geth, Lord of the Vault",
    "Gild",
    "Gix's Command",
    "Grave Betrayal",
    "Harvester of Souls",
    "Lake of the Dead",
    "Lord of the Void",
    "Malicious Affliction",
    "Midnight Banshee",
    "Myojin of Night's Reach",
    "Reaper from the Abyss",
    "The Haunt of Hightower",
    "Throne of Eldraine",
    "Visara the Dreadful",
];
