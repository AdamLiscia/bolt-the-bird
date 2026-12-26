//! Cards push 5, round 2, core lane choice: the parked cards whose player choice its pieces (bolt-core
//! game/w5c_choice.rs) or pieces already in the engine now ask: keyword choices on resolution,
//! "you may sacrifice another ...", "mill, then put a card from among them / your graveyard",
//! odd or even as it enters, "its owner / controller may", choices made by each player in turn.
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_choice.rs
//! (cards) and tests/w5_core_choice.rs (the pieces).
#![allow(unused_imports)]

use super::*;
use bolt_core::{
    W5cChoiceAct, W5cChoiceAnother, W5cChoiceCard, W5cChoiceEffect, W5cChoiceTake, W5cChoiceTo,
    W5cChoiceWhen, W5cChoiceWho,
};

fn lane(e: W5cChoiceEffect) -> Effect {
    Effect::LaneW5cChoice(e)
}

/// "[Who] gains your choice of `a`, `b`[, or `c`] until end of turn."
fn keyword_choice(who: W5cChoiceWho, a: Keywords, b: Keywords, c: Keywords) -> Effect {
    lane(W5cChoiceEffect::GainKeywordChoice {
        who,
        options: [a, b, c],
    })
}

fn treasure(t: &Tokens) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def: t.treasure,
        n: 1,
    }
}

const NONLAND_PERMANENT: Filter = Filter {
    controller: Controller::Any,
    ..OPP_NONLAND
};

fn take(card: W5cChoiceCard, from_milled: bool, to: W5cChoiceTo, up_to: u8, optional: bool) -> W5cChoiceTake {
    W5cChoiceTake {
        card,
        from_milled,
        to,
        up_to,
        optional,
    }
}

/// "Choose two" of `n` modes (as w5_sd's): every pair, in order, targets numbered across both.
fn choose_two(n: usize, part: impl Fn(usize, u8) -> (Vec<Filter>, Vec<Effect>)) -> Vec<Ability> {
    let mut pairs = Vec::new();
    for a in 0..n {
        for b in a + 1..n {
            let (mut targets, mut effects) = part(a, 0);
            let (t2, e2) = part(b, targets.len() as u8);
            targets.extend(t2);
            effects.extend(e2);
            pairs.push(Ability::new(targets, effects));
        }
    }
    pairs
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // "When you do": trigger 1 (`When::Never`) goes on the stack once something is sacrificed.
        "Dahar Master" => s(
            &["When this creature enters, you may sacrifice another nonland permanent. When you do, this creature deals 2 damage to any target."],
            |d, _| {
                let sac = lane(W5cChoiceEffect::MayAnother {
                    what: W5cChoiceAnother::NonlandPermanent,
                    act: W5cChoiceAct::Sacrifice,
                });
                on(d, When::Enters, vec![], vec![sac, Effect::Reflexive(1)]);
                on(d, When::Never, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
            },
        ),
        "Tomb Fortress" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {B}.",
                "{2}{B}{B}{B}, {T}, Exile this land: Mill four cards, then return a creature card from your graveyard to the battlefield. Activate only as a sorcery.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Black]));
                let back = take(W5cChoiceCard::Creature, false, W5cChoiceTo::Battlefield, 1, false);
                let e = lane(W5cChoiceEffect::MillThenTake { n: 4, take: back });
                let n = activated(d, "{2}{B}{B}{B}", true, vec![], vec![e]);
                d.activated[n].exile_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Hungering Puppetbeast" => s(
            &[
                "When this creature enters, create a Heartwood token.",
                "{1}, Sacrifice another artifact: Put a +1/+1 counter on this creature. It gains your choice of trample, hexproof, or haste until end of turn.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("heartwood"), n: 1 }]);
                let choice = keyword_choice(W5cChoiceWho::Source, Keywords::TRAMPLE, Keywords::HEXPROOF, Keywords::HASTE);
                let n = activated(d, "{1}", false, vec![], vec![Effect::CountersSelf { n: 1 }, choice]);
                d.activated[n].sacrifice_artifact = true;
                d.activated[n].sacrifice_another = true;
            },
        ),
        "Clash of Elements" => s(
            &["Choose target nonland permanent. Its owner may put it on top of their library. If they do, Clash of Elements deals 2 damage to them. If they didn't put the card on top of their library, they put it on the bottom."],
            |d, _| {
                let e = lane(W5cChoiceEffect::OwnerMayTopElseBottom { slot: 0, damage: 2 });
                spell(d, vec![NONLAND_PERMANENT], vec![e]);
            },
        ),
        "Wreck and Rebuild" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Destroy target artifact or enchantment.",
                "\u{2022} Mill five cards, then you may put a land card from your graveyard onto the battlefield tapped.",
                "Flashback {3}{R}{G}",
            ],
            |d, _| {
                let land = take(W5cChoiceCard::Land, false, W5cChoiceTo::BattlefieldTapped, 1, true);
                modes(
                    d,
                    vec![
                        Ability::new(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![], vec![lane(W5cChoiceEffect::MillThenTake { n: 5, take: land })]),
                    ],
                );
                d.flashback = ManaCost::parse("{3}{R}{G}");
            },
        ),
        // The granted attack trigger as an Equipment's `EquippedAttacks` (Diamond Pick-Axe); the
        // attacker rides in the trigger's `extra`, so it's that creature if the Axe moves.
        "Hunter's Axe" => s(
            &[
                "Equipped creature gets +2/+0 and has \"Whenever this creature attacks, it gains your choice of trample or deathtouch until end of turn.\"",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 2, 0, Keywords::NONE);
                let choice = keyword_choice(W5cChoiceWho::Extra, Keywords::TRAMPLE, Keywords::DEATHTOUCH, Keywords::NONE);
                on(d, When::EquippedAttacks, vec![], vec![choice]);
                d.lp_pb.w5c_choice.equipped_attacker = true;
                equip(d, "{2}");
            },
        ),
        // "One that hasn't been chosen this turn" as Galadriel's alliance (pg_s15).
        "Teval's Judgment" => s(
            &[
                "Whenever one or more cards leave your graveyard, choose one that hasn't been chosen this turn \u{2014}",
                "\u{2022} Draw a card.",
                "\u{2022} Create a Treasure token.",
                "\u{2022} Create a 2/2 black Zombie Druid creature token.",
            ],
            |d, t| {
                let zombie = Effect::CreateToken { who: Who::You, def: t.zombie_druid, n: 1 };
                let modes = vec![
                    Ability::new(vec![], vec![draw(1)]),
                    Ability::new(vec![], vec![treasure(t)]),
                    Ability::new(vec![], vec![zombie]),
                ];
                on_modal(d, When::CardsLeaveYourGraveyard, None, modes);
                d.modes_once_each_turn = true;
            },
        ),
        // Blitz as Night Clubber's (w5_aa): the granted "when this dies, draw a card" is trigger 1.
        "Star Athlete" => s(
            &[
                "Whenever this creature attacks, choose up to one target nonland permanent. Its controller may sacrifice it. If they don't, this creature deals 5 damage to that player.",
                "Blitz {3}{R}",
            ],
            |d, _| {
                let e = lane(W5cChoiceEffect::ControllerMaySacrificeElseDamage { slot: 0, damage: 5 });
                d.triggers.push(Trigger { when: When::Attacks, ability: up_to(vec![NONLAND_PERMANENT], vec![e]) });
                on(d, When::Never, vec![], vec![draw(1)]);
                d.alt_cost = Some((ManaCost::parse("{3}{R}").expect("cost"), 0));
                d.blitz = Some(1);
            },
        ),
        // Odd or even as the Sieges' "as this enters, choose" however it enters (`Mode(0)` odd,
        // `Mode(1)` even); the modes as other "hasn't been chosen" cards' (`modes_once_ever`, per object).
        "Gollum, Riddle Master" => s(
            &[
                "As Gollum enters, choose odd or even.",
                "Whenever an opponent casts a spell with mana value of the chosen quality, choose one that hasn't been chosen \u{2014}",
                "\u{2022} Put a +1/+1 counter on Gollum.",
                "\u{2022} Each opponent loses 2 life and you gain 2 life.",
                "\u{2022} Draw a card.",
            ],
            |d, _| {
                d.enter_modes = true;
                d.lp_pd.as_enters_any_way = true; // CR 614.12: however it enters
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 2 }, Effect::GainLife { who: Who::You, n: 2 }];
                let modes = vec![
                    Ability::new(vec![], vec![Effect::CountersSelf { n: 1 }]),
                    Ability::new(vec![], drain),
                    Ability::new(vec![], vec![draw(1)]),
                ];
                on_modal(d, When::LaneW5cChoice(W5cChoiceWhen::OpponentCastsChosenParity), None, modes);
                d.modes_once_ever = true;
            },
        ),
        "Through the Forest Gate" => s(
            &["Look at the top twenty cards of your library, put any number of land cards from among them onto the battlefield tapped, then shuffle. You gain 8 life."],
            |d, _| {
                let look = lane(W5cChoiceEffect::LookTopLandsTapped(20));
                spell(d, vec![], vec![look, Effect::GainLife { who: Who::You, n: 8 }]);
            },
        ),

        // Lands, then cards in hand, then creatures, each player in turn order keeping as many as
        // the player with the fewest has (`Pick` one at a time); the rest go together.
        "Magus of the Balance" => s(
            &["{4}{W}, {T}, Sacrifice this creature: Each player chooses a number of lands they control equal to the number of lands controlled by the player who controls the fewest, then sacrifices the rest. Players discard cards and sacrifice creatures the same way."],
            |d, _| {
                let n = activated(d, "{4}{W}", true, vec![], vec![lane(W5cChoiceEffect::Balance)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Infernal Offering" => s(
            &[
                "Choose an opponent. You and that player each sacrifice a creature. Each player who sacrificed a creature this way draws two cards.",
                "Choose an opponent. Return a creature card from your graveyard to the battlefield, then that player returns a creature card from their graveyard to the battlefield.",
            ],
            |d, _| {
                let fx = vec![
                    lane(W5cChoiceEffect::ChooseOpponentEachSacrificesCreatureDraws),
                    lane(W5cChoiceEffect::ChooseOpponentEachReturns),
                ];
                spell(d, vec![], fx);
            },
        ),
        "Necrotic Hex" => s(
            &["Each player sacrifices six creatures of their choice. You create six tapped 2/2 black Zombie creature tokens."],
            |d, t| {
                let fx = vec![
                    lane(W5cChoiceEffect::EachSacrificesCreatures(6)),
                    Effect::CreateTokensTapped { def: t.zombie, n: 6 },
                ];
                spell(d, vec![], fx);
            },
        ),
        "Selective Obliteration" => s(
            &["Each player chooses a color. Then exile each permanent unless it's colorless or it's only the color its controller chose."],
            |d, _| spell(d, vec![], vec![lane(W5cChoiceEffect::EachChoosesColorExile)]),
        ),
        // You answer `Amount(0..=4)`; the opponent `Yes` (repeat) or `No`.
        "Trade Secrets" => s(
            &["Target opponent draws two cards, then you draw up to four cards. That opponent may repeat this process as many times as they choose."],
            |d, _| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                spell(d, vec![opponent], vec![lane(W5cChoiceEffect::OpponentDrawsTwoYouDrawUpToFour(0))]);
            },
        ),
        "Read the Runes" => s(
            &["Draw X cards. For each card drawn this way, discard a card unless you sacrifice a permanent."],
            |d, _| spell(d, vec![], vec![lane(W5cChoiceEffect::DrawXDiscardUnlessSacrifice)]),
        ),
        "Dream Cache" => s(
            &["Draw three cards, then put two cards from your hand both on top of your library or both on the bottom of your library."],
            |d, _| spell(d, vec![], vec![draw(3), lane(W5cChoiceEffect::TwoFromHandTopOrBottom)]),
        ),
        "Mind Roots" => s(
            &["Target player discards two cards. Put up to one land card discarded this way onto the battlefield tapped under your control."],
            |d, _| spell(d, vec![Filter::PLAYER], vec![lane(W5cChoiceEffect::DiscardTwoPutLand(0))]),
        ),
        "Turtles in Time" => s(
            &[
                "Return all creatures to their owners' hands. Each player may shuffle their hand and graveyard into their library, then each player who does draws seven cards.",
                "Exile Turtles in Time.",
            ],
            |d, _| {
                let fx = vec![
                    Effect::BounceAllCreatures { tokens: true },
                    Effect::BounceAllCreatures { tokens: false },
                    lane(W5cChoiceEffect::EachMayDrawSeven { shuffle_graveyard: true }),
                    Effect::ExileSourceSpell,
                ];
                spell(d, vec![], fx);
            },
        ),
        // Sneak as Donatello's Technique (w5_sd).
        "Raphael's Technique" => s(
            &["Sneak {2}{R}", "Each player may discard their hand and draw seven cards."],
            |d, _| {
                d.lp_pb.sneak = ManaCost::parse("{2}{R}");
                spell(d, vec![], vec![lane(W5cChoiceEffect::EachMayDrawSeven { shuffle_graveyard: false })]);
            },
        ),
        "Wingnut, Bat on the Belfry" => s(
            &[
                "Alliance \u{2014} Whenever another creature you control enters, Wingnut gains your choice of flying, menace, or haste until end of turn.",
                "Whenever Wingnut attacks, each other attacking creature gets +1/+0 until end of turn.",
            ],
            |d, _| {
                let choice = keyword_choice(W5cChoiceWho::Source, Keywords::FLYING, Keywords::MENACE, Keywords::HASTE);
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![choice]);
                on(d, When::Attacks, vec![], vec![Effect::PumpOtherAttackersIfYouAttack { power: 1, toughness: 0 }]);
            },
        ),
        // Each player in turn order picks a type (`Mode(i)`; the last option is a type no creature
        // has).
        "Harsh Mercy" => s(
            &["Each player chooses a creature type. Destroy all creatures that aren't of a type chosen this way. They can't be regenerated."],
            |d, _| spell(d, vec![], vec![lane(W5cChoiceEffect::EachChoosesTypeDestroyOtherCreatures)]),
        ),
        "Selfless Safewright" => s(
            &[
                "Convoke",
                "When this creature enters, choose a creature type. Other permanents you control of that type gain hexproof and indestructible until end of turn.",
            ],
            |d, _| {
                d.mana_ext.convoke = true;
                let k = Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE);
                on(d, When::Enters, vec![], vec![lane(W5cChoiceEffect::ChooseTypeOthersGain(k))]);
            },
        ),
        "Gravelgill Scoundrel" => s(
            &["Whenever this creature attacks, you may tap another untapped creature you control. If you do, this creature can't be blocked this turn."],
            |d, _| {
                let tap = lane(W5cChoiceEffect::MayAnother {
                    what: W5cChoiceAnother::UntappedCreature,
                    act: W5cChoiceAct::Tap,
                });
                on(d, When::Attacks, vec![], vec![tap, Effect::GrantSelf { keywords: Keywords::UNBLOCKABLE }]);
            },
        ),
        // Protection from blue as Goblin Piledriver's (w3_c_a).
        "Shifting Ceratops" => s(
            &[
                "This spell can't be countered.",
                "Protection from blue",
                "{G}: This creature gains your choice of reach, trample, or haste until end of turn.",
            ],
            |d, _| {
                d.uncounterable = true;
                static_on(d, Scope::This, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").protection = [false, true, false, false, false];
                let choice = keyword_choice(W5cChoiceWho::Source, Keywords::REACH, Keywords::TRAMPLE, Keywords::HASTE);
                activated(d, "{G}", false, vec![], vec![choice]);
            },
        ),
        // `Mode(0)` creature, `Mode(1)` land.
        "Winding Way" => s(
            &["Choose creature or land. Reveal the top four cards of your library. Put all cards of the chosen type revealed this way into your hand and the rest into your graveyard."],
            |d, _| spell(d, vec![], vec![lane(W5cChoiceEffect::ChooseCreatureOrLandRevealTop(4))]),
        ),
        "Vision of Love" => s(
            &["You may sacrifice an artifact or discard a card. If you do, draw two cards."],
            |d, _| spell(d, vec![], vec![lane(W5cChoiceEffect::MaySacrificeArtifactOrDiscard), draw(2)]),
        ),
        "Rent Is Due" => s(
            &["At the beginning of your end step, you may tap two untapped creatures and/or Treasures you control. If you do, draw a card. Otherwise, sacrifice this enchantment."],
            |d, _| {
                let fx = vec![lane(W5cChoiceEffect::TapTwoElseSacrificeSource), draw(1)];
                on(d, When::EndStep { your_turn_only: true }, vec![], fx);
            },
        ),
        "Borg Incursion" => s(
            &["Create two 1/1 colorless Borg artifact creature tokens, then artifact creatures you control gain protection from the color of your choice until end of turn."],
            |d, t| {
                let borg = Effect::CreateToken { who: Who::You, def: t.grown("borg_1_1_artifact"), n: 2 };
                spell(d, vec![], vec![borg, lane(W5cChoiceEffect::YourArtifactCreaturesProtectionFromChosenColor)]);
            },
        ),
        "Eerie Gravestone" => s(
            &[
                "When this artifact enters, draw a card.",
                "{1}{B}, Sacrifice this artifact: Mill four cards. You may put a creature card from among them into your hand.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                let back = take(W5cChoiceCard::Creature, true, W5cChoiceTo::Hand, 1, true);
                let n = activated(d, "{1}{B}", false, vec![], vec![lane(W5cChoiceEffect::MillThenTake { n: 4, take: back })]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Ambrosia Whiteheart" => s(
            &[
                "When Ambrosia Whiteheart enters, you may return another permanent you control to its owner's hand.",
                "Landfall \u{2014} Whenever a land you control enters, Ambrosia Whiteheart gets +1/+0 until end of turn.",
            ],
            |d, _| {
                let back = lane(W5cChoiceEffect::MayAnother {
                    what: W5cChoiceAnother::Permanent,
                    act: W5cChoiceAct::ReturnToHand,
                });
                on(d, When::Enters, vec![], vec![back]);
                on(d, When::LandYouControlEnters, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
            },
        ),
        // Station as The Eternity Elevator's (w3_l11): tap another creature for charge counters as
        // a sorcery; the 3+ ability "Activate only if" it has three.
        "Transwarp Hub" => s(
            &[
                "When this Spacecraft enters, mill five cards. You may put up to two artifact cards from among them into your hand.",
                "Station",
                "3+ | {T}: Target creature can't be blocked this turn.",
            ],
            |d, _| {
                let take2 = take(W5cChoiceCard::Artifact, true, W5cChoiceTo::Hand, 2, true);
                on(d, When::Enters, vec![], vec![lane(W5cChoiceEffect::MillThenTake { n: 5, take: take2 })]);
                let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
                d.activated[n].tap_named_permanent = Some(Filter::CREATURE.controlled_by(Controller::You));
                d.activated[n].sorcery = true;
                d.activated[n].amount_from_victim_power = true;
                let grant = Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE };
                let n = activated(d, "", true, vec![CREATURE], vec![grant]);
                d.activated[n].lpa_only_if = Some(Condition::SourceKindCountersAtLeast(3));
            },
        ),
        "Most Decrepit Old Bird // Speak Secrets" => s(
            &[
                "Threshold \u{2014} This creature gets +1/+1 as long as there are seven or more cards in your graveyard.",
                "Omen: Mill four cards, then put an instant or sorcery card from among them into your hand.",
            ],
            |d, _| {
                threshold(d, 1, 1, Keywords::NONE);
                let card = take(W5cChoiceCard::InstantOrSorcery, true, W5cChoiceTo::Hand, 1, false);
                omen(d, Ability::new(vec![], vec![lane(W5cChoiceEffect::MillThenTake { n: 4, take: card })]));
                d.adventure = true;
            },
        ),
        // Prepared as Studious First-Year (pg_grow_r6_pc).
        "Vastlands Scavenger // Bind to Life" => s(&["This creature enters prepared."], |d, _| {
            d.prepare.card = true;
            d.prepare.enters_prepared = true;
            let card = take(W5cChoiceCard::Creature, true, W5cChoiceTo::Battlefield, 1, false);
            d.omen = Some(bolt_core::Omen {
                name: "Bind to Life".into(),
                cost: ManaCost::parse("{4}{G}").expect("cost"),
                instant: true,
                spell: Ability::new(vec![], vec![lane(W5cChoiceEffect::MillThenTake { n: 7, take: card })]),
            });
        }),
        "Crosis, the Purger" => s(
            &["Whenever Crosis deals combat damage to a player, you may pay {2}{B}. If you do, choose a color, then that player reveals their hand and discards all cards of that color."],
            |d, _| {
                let fx = vec![
                    Effect::MayPay(ManaCost::parse("{2}{B}").expect("cost")),
                    lane(W5cChoiceEffect::DefendingPlayerDiscardsChosenColor),
                ];
                on(d, When::DealsCombatDamageToPlayer, vec![], fx);
            },
        ),
        // Each pair of modes is one mode (as Kolaghan's Command); the land comes back untargeted.
        "Witherbloom Command" => s(
            &[
                "Choose two \u{2014}",
                "\u{2022} Target player mills three cards, then you return a land card from your graveyard to your hand.",
                "\u{2022} Destroy target noncreature, nonland permanent with mana value 2 or less.",
                "\u{2022} Target creature gets -3/-1 until end of turn.",
                "\u{2022} Target opponent loses 2 life and you gain 2 life.",
            ],
            |d, _| {
                let part = |i: usize, slot: u8| -> (Vec<Filter>, Vec<Effect>) {
                    match i {
                        0 => {
                            let land = take(W5cChoiceCard::Land, false, W5cChoiceTo::Hand, 1, false);
                            let mill = Effect::Mill { who: Who::TargetPlayer(slot), n: 3 };
                            (vec![Filter::PLAYER], vec![mill, lane(W5cChoiceEffect::MillThenTake { n: 0, take: land })])
                        }
                        1 => {
                            let small = Filter { noncreature: true, max_mana_value: Some(2), ..NONLAND_PERMANENT };
                            (vec![small], vec![Effect::Destroy(slot)])
                        }
                        2 => (vec![CREATURE], vec![Effect::Pump { slot, power: -3, toughness: -1 }]),
                        _ => {
                            let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                            let drain = vec![Effect::LoseLife { who: Who::TargetPlayer(slot), n: 2 }, Effect::GainLife { who: Who::You, n: 2 }];
                            (vec![opponent], drain)
                        }
                    }
                };
                modes(d, choose_two(4, part));
            },
        ),
        _ => None,
    }
}

pub const W5_CHOICE_SCRIPTED: &[&str] = &[
    "Dahar Master",
    "Tomb Fortress",
    "Hungering Puppetbeast",
    "Clash of Elements",
    "Wreck and Rebuild",
    "Hunter's Axe",
    "Teval's Judgment",
    "Star Athlete",
    "Gollum, Riddle Master",
    "Through the Forest Gate",
    "Magus of the Balance",
    "Infernal Offering",
    "Necrotic Hex",
    "Selective Obliteration",
    "Trade Secrets",
    "Read the Runes",
    "Dream Cache",
    "Mind Roots",
    "Turtles in Time",
    "Raphael's Technique",
    "Wingnut, Bat on the Belfry",
    "Harsh Mercy",
    "Selfless Safewright",
    "Gravelgill Scoundrel",
    "Shifting Ceratops",
    "Winding Way",
    "Vision of Love",
    "Rent Is Due",
    "Borg Incursion",
    "Eerie Gravestone",
    "Ambrosia Whiteheart",
    "Transwarp Hub",
    "Most Decrepit Old Bird // Speak Secrets",
    "Vastlands Scavenger // Bind to Life",
    "Crosis, the Purger",
    "Witherbloom Command",
];
