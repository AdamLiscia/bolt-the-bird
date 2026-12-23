//! Cards push 4 core, lane P3: choices by each player or an opponent while a spell or ability
//! resolves (bolt-core game/w4c_p3.rs). Card text: assets/CMD_oracle*.json. Tests: tests/w4_c_p3.rs.

use super::*;
use bolt_core::effect::LpPaEffect;
use bolt_core::{W4cP3Effect, W4cP3From, W4cP3Keep, W4cP3Pick, W4cP3Then, W4cP3What, W4cP3Who};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

/// Each player keeps one creature and sacrifices the rest: the base of every "keep" here.
const KEEP: W4cP3Keep = W4cP3Keep {
    who: W4cP3Who::Each,
    by_you: false,
    among: W4cP3What::Creature,
    keep: &[(W4cP3What::Creature, 1)],
    up_to: false,
    max_power: None,
    destroy: false,
};

const fn p3(e: W4cP3Effect) -> Effect {
    Effect::LaneW4cP3(e)
}

const fn pick(who: W4cP3Who, from: W4cP3From, then: W4cP3Then) -> W4cP3Pick {
    W4cP3Pick {
        who,
        by_you: false,
        from,
        may: false,
        distinct: false,
        then,
    }
}

/// "[Who] sacrifices a [what] of their choice."
const fn sacrifice(who: W4cP3Who, what: W4cP3What) -> Effect {
    p3(W4cP3Effect::Pick(pick(
        who,
        W4cP3From::Controls(what),
        W4cP3Then::Sacrifice,
    )))
}

/// "Crew N"
fn crew(d: &mut CardDef, n: u8) {
    let k = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
    d.activated[k].crew = n;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Anowon, the Ruin Sage" => s(
            &[
                "At the beginning of your upkeep, each player sacrifices a non-Vampire creature of their choice.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![sacrifice(W4cP3Who::Each, W4cP3What::CreatureNot("Vampire"))]);
            },
        ),
        "Archfiend of Depravity" => s(
            &[
                "At the beginning of each opponent's end step, that player chooses up to two creatures they control, then sacrifices the rest.",
            ],
            |d, _| {
                let keep = p3(W4cP3Effect::Keep(W4cP3Keep {
                    who: W4cP3Who::Active,
                    keep: &[(W4cP3What::Creature, 2)],
                    up_to: true,
                    ..KEEP
                }));
                conditional(d, When::EndStep { your_turn_only: false }, Condition::NotYourTurn, vec![], vec![keep]);
            },
        ),
        "Bellowing Mauler" => s(
            &[
                "At the beginning of your end step, each player loses 4 life unless they sacrifice a nontoken creature of their choice.",
            ],
            |d, _| {
                let pay = W4cP3Pick {
                    may: true,
                    ..pick(W4cP3Who::Each, W4cP3From::Controls(W4cP3What::NontokenCreature), W4cP3Then::SacrificeOrLose(4))
                };
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![p3(W4cP3Effect::Pick(pay))]);
            },
        ),
        "Boneyard Parley" => s(
            &[
                "Exile up to five target creature cards from graveyards. An opponent separates those cards into two piles. Put all cards from the pile of your choice onto the battlefield under your control and the rest into their owners' graveyards.",
            ],
            |d, _| {
                d.spell = Some(up_to(vec![graveyard_cards(true, Controller::Any); 5], vec![p3(W4cP3Effect::PilesFromTargets)]));
            },
        ),
        "Combustible Gearhulk" => s(
            &[
                "When this creature enters, target opponent may have you draw three cards. If the player doesn't, you mill three cards, then this creature deals damage to that player equal to the total mana value of those cards.",
            ],
            |d, _| {
                const DRAW: &[Effect] = &[Effect::Draw { who: Who::You, n: 3 }];
                const MILL: &[Effect] = &[Effect::LaneW4cP3(W4cP3Effect::MillThenHit { n: Some(3), slot: 0, lose: false })];
                on(d, When::Enters, vec![OPPONENT], vec![p3(W4cP3Effect::Offer { slot: 0, yes: DRAW, no: MILL })]);
            },
        ),
        "Damocles Base, Sword of Kang" => s(
            &[
                "Whenever Damocles Base deals combat damage to a player, that player faces a villainous choice — They sacrifice a nontoken creature of their choice, or they lose 2 life and you draw two cards.",
                "Crew 3",
            ],
            |d, _| {
                const SACRIFICE: &[Effect] = &[sacrifice(W4cP3Who::ThatPlayer, W4cP3What::NontokenCreature)];
                const LOSE: &[Effect] = &[Effect::LoseLife { who: Who::DefendingPlayer, n: 2 }, Effect::Draw { who: Who::You, n: 2 }];
                let choice = p3(W4cP3Effect::Villainous { a: SACRIFICE, b: LOSE });
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![choice]);
                crew(d, 3);
            },
        ),
        "Demanding Dragon" => s(
            &[
                "When this creature enters, it deals 5 damage to target opponent unless that player sacrifices a creature of their choice.",
            ],
            |d, _| {
                let pay = W4cP3Pick {
                    may: true,
                    ..pick(W4cP3Who::Slot(0), W4cP3From::Controls(W4cP3What::Creature), W4cP3Then::SacrificeOrDamage(5))
                };
                on(d, When::Enters, vec![OPPONENT], vec![p3(W4cP3Effect::Pick(pay))]);
            },
        ),
        "Destined Confrontation" => s(
            &[
                "Each player chooses any number of creatures they control with total power 4 or less, then sacrifices all other creatures they control.",
            ],
            |d, _| {
                let keep = W4cP3Keep {
                    keep: &[(W4cP3What::Creature, u8::MAX)],
                    up_to: true,
                    max_power: Some(4),
                    ..KEEP
                };
                spell(d, vec![], vec![p3(W4cP3Effect::Keep(keep))]);
            },
        ),
        "Divine Reckoning" => s(
            &[
                "Each player chooses a creature they control. Destroy the rest.",
                "Flashback {5}{W}{W}",
            ],
            |d, _| {
                d.flashback = ManaCost::parse("{5}{W}{W}");
                spell(d, vec![], vec![p3(W4cP3Effect::Keep(W4cP3Keep { destroy: true, ..KEEP }))]);
            },
        ),
        "Drana, the Last Bloodchief" => s(
            &[
                "Whenever Drana attacks, defending player chooses a nonlegendary creature card in your graveyard. You return that card to the battlefield with an additional +1/+1 counter on it. The creature is a Vampire in addition to its other types.",
            ],
            |d, _| {
                let back = pick(
                    W4cP3Who::ThatPlayer,
                    W4cP3From::YourGraveyard(W4cP3What::NonlegendaryCreature),
                    W4cP3Then::ReturnToYouAsVampire,
                );
                on(d, When::Attacks, vec![], vec![p3(W4cP3Effect::Pick(back))]);
            },
        ),
        "Dredge the Mire" => s(
            &[
                "Each opponent chooses a creature card in their graveyard. Put those cards onto the battlefield under your control.",
            ],
            |d, _| {
                let take = pick(W4cP3Who::Opponents, W4cP3From::TheirGraveyard(W4cP3What::Creature), W4cP3Then::ReturnToYou);
                spell(d, vec![], vec![p3(W4cP3Effect::Pick(take))]);
            },
        ),
        "Druid of Purification" => s(
            &[
                "When this creature enters, starting with you, each player may choose an artifact or enchantment you don't control. Destroy each permanent chosen this way.",
            ],
            |d, _| {
                let choose = W4cP3Pick {
                    may: true,
                    ..pick(W4cP3Who::EachFromYou, W4cP3From::NotYours(W4cP3What::ArtifactOrEnchantment), W4cP3Then::Destroy)
                };
                on(d, When::Enters, vec![], vec![p3(W4cP3Effect::Pick(choose))]);
            },
        ),
        "Fact or Fiction" => s(
            &[
                "Reveal the top five cards of your library. An opponent separates those cards into two piles. Put one pile into your hand and the other into your graveyard.",
            ],
            |d, _| {
                spell(d, vec![], vec![p3(W4cP3Effect::PilesFromTop(5))]);
            },
        ),
        "Fortunate Few" => s(
            &[
                "Choose a nonland permanent you don't control, then each other player chooses a nonland permanent they don't control that hasn't been chosen this way. Destroy all other nonland permanents.",
            ],
            |d, _| {
                let spare = W4cP3Pick {
                    distinct: true,
                    ..pick(W4cP3Who::EachFromYou, W4cP3From::NotTheirs(W4cP3What::Nonland), W4cP3Then::DestroyOtherNonland)
                };
                spell(d, vec![], vec![p3(W4cP3Effect::Pick(spare))]);
            },
        ),
        "High Perfect Morcant" => s(
            &[
                "Whenever High Perfect Morcant or another Elf you control enters, each opponent blights 1.",
                "Tap three untapped Elves you control: Proliferate. Activate only as a sorcery.",
            ],
            |d, _| {
                let blight = p3(W4cP3Effect::Pick(pick(
                    W4cP3Who::Opponents,
                    W4cP3From::Controls(W4cP3What::Creature),
                    W4cP3Then::Blight(1),
                )));
                on(d, When::Enters, vec![], vec![blight]);
                on(d, When::AnotherYouControlEntersWithSubtype("Elf"), vec![], vec![blight]);
                let n = activated(d, "", false, vec![], vec![Effect::Proliferate]);
                d.activated[n].sorcery = true;
                d.activated[n].lpa_only_if = Some(Condition::W4cP3UntappedSubtypeAtLeast("Elf", 3));
                d.activated[n].w4c_p3_tap = Some(("Elf", 3));
            },
        ),
        "Highcliff Felidar" => s(
            &[
                "When this creature enters, for each opponent, choose a creature with the greatest power among creatures that player controls. Destroy those creatures.",
            ],
            |d, _| {
                let strongest = W4cP3Pick {
                    by_you: true,
                    ..pick(W4cP3Who::Opponents, W4cP3From::GreatestPower, W4cP3Then::Destroy)
                };
                on(d, When::Enters, vec![], vec![p3(W4cP3Effect::Pick(strongest))]);
            },
        ),
        "Manifold Insights" => s(
            &[
                "Reveal the top ten cards of your library. Starting with the next opponent in turn order, each opponent chooses a different nonland card from among them. Put the chosen cards into your hand and the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                let choose = W4cP3Pick {
                    distinct: true,
                    ..pick(W4cP3Who::OpponentsFromNext, W4cP3From::Cards(W4cP3What::Nonland), W4cP3Then::HandOthersBottom)
                };
                spell(d, vec![], vec![p3(W4cP3Effect::RevealThenPick(10, choose))]);
            },
        ),
        "Midnight Crusader Shuttle" => s(
            &[
                "Midnight Entity — Whenever this Vehicle attacks, defending player faces a villainous choice — That player sacrifices a creature of their choice, or you gain control of a creature of your choice that player controls until end of turn. If you gain control of a creature this way, tap it, and it's attacking that player.",
                "Crew 2",
            ],
            |d, _| {
                const SACRIFICE: &[Effect] = &[sacrifice(W4cP3Who::ThatPlayer, W4cP3What::Creature)];
                const TAKE: &[Effect] = &[Effect::LaneW4cP3(W4cP3Effect::Pick(W4cP3Pick {
                    by_you: true,
                    ..pick(W4cP3Who::ThatPlayer, W4cP3From::Controls(W4cP3What::Creature), W4cP3Then::TakeAttacking)
                }))];
                on(d, When::Attacks, vec![], vec![p3(W4cP3Effect::Villainous { a: SACRIFICE, b: TAKE })]);
                crew(d, 2);
            },
        ),
        "Mire in Misery" => s(
            &[
                "Each opponent sacrifices a creature or enchantment of their choice.",
            ],
            |d, _| {
                spell(d, vec![], vec![sacrifice(W4cP3Who::Opponents, W4cP3What::CreatureOrEnchantment)]);
            },
        ),
        "Murmurs from Beyond" => s(
            &[
                "Reveal the top three cards of your library. An opponent chooses one of them. Put that card into your graveyard and the rest into your hand.",
            ],
            |d, _| {
                let choose = pick(W4cP3Who::AnOpponent, W4cP3From::Cards(W4cP3What::Any), W4cP3Then::GraveyardOthersHand);
                spell(d, vec![], vec![p3(W4cP3Effect::RevealThenPick(3, choose))]);
            },
        ),
        "Palantír of Orthanc" => s(
            &[
                "At the beginning of your end step, put an influence counter on Palantír of Orthanc and scry 2. Then target opponent may have you draw a card. If that player doesn't, you mill X cards, where X is the number of influence counters on Palantír of Orthanc, and that player loses life equal to the total mana value of those cards.",
            ],
            |d, _| {
                const DRAW: &[Effect] = &[Effect::Draw { who: Who::You, n: 1 }];
                const MILL: &[Effect] = &[Effect::LaneW4cP3(W4cP3Effect::MillThenHit { n: None, slot: 0, lose: true })];
                let counter = p3(W4cP3Effect::InfluenceCounter);
                let offer = p3(W4cP3Effect::Offer { slot: 0, yes: DRAW, no: MILL });
                on(d, When::EndStep { your_turn_only: true }, vec![OPPONENT], vec![counter, Effect::Scry { n: 2 }, offer]);
            },
        ),
        "Planetary Annihilation" => s(
            &[
                "Each player chooses six lands they control, then sacrifices the rest. Planetary Annihilation deals 6 damage to each creature.",
            ],
            |d, _| {
                let keep = W4cP3Keep {
                    among: W4cP3What::Land,
                    keep: &[(W4cP3What::Land, 6)],
                    ..KEEP
                };
                let burn = damage(6, Recipient::EachCreature { without_flying: false });
                spell(d, vec![], vec![p3(W4cP3Effect::Keep(keep)), burn]);
            },
        ),
        "Plargg and Nassari" => s(
            &[
                "At the beginning of your upkeep, each player exiles cards from the top of their library until they exile a nonland card. An opponent chooses a nonland card exiled this way. You may cast up to two spells from among the other cards exiled this way without paying their mana costs.",
            ],
            |d, _| {
                let choose = pick(W4cP3Who::AnOpponent, W4cP3From::Cards(W4cP3What::Nonland), W4cP3Then::CastOthersFree(2));
                let e = p3(W4cP3Effect::ExileUntilNonlandThenPick(choose));
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![e]);
            },
        ),
        "Rejoin the Fight" => s(
            &[
                "Mill three cards. Then starting with the next opponent in turn order, each opponent chooses a creature card in your graveyard that hasn't been chosen. Return each card chosen this way to the battlefield under your control.",
            ],
            |d, _| {
                let choose = W4cP3Pick {
                    distinct: true,
                    ..pick(W4cP3Who::OpponentsFromNext, W4cP3From::YourGraveyard(W4cP3What::Creature), W4cP3Then::ReturnToYou)
                };
                spell(d, vec![], vec![Effect::Mill { who: Who::You, n: 3 }, p3(W4cP3Effect::Pick(choose))]);
            },
        ),
        "Relic of Progenitus" => s(
            &[
                "{T}: Target player exiles a card from their graveyard.",
                "{1}, Exile this artifact: Exile all graveyards. Draw a card.",
            ],
            |d, _| {
                let choose = pick(W4cP3Who::Slot(0), W4cP3From::TheirGraveyard(W4cP3What::Any), W4cP3Then::Exile);
                activated(d, "", true, vec![Filter::PLAYER], vec![p3(W4cP3Effect::Pick(choose))]);
                let all = [Who::You, Who::EachOpponent].map(|who| Effect::ExileGraveyard { who });
                let n = activated(d, "{1}", false, vec![], vec![all[0], all[1], draw(1)]);
                d.activated[n].exile_self = true;
            },
        ),
        "Ruin Grinder" => s(
            &[
                "When this creature dies, each player may discard their hand and draw seven cards.",
                "Mountaincycling {2}",
            ],
            |d, _| {
                on(d, When::Dies, vec![], vec![p3(W4cP3Effect::MayDiscardHandDraw { n: 7, damage: 0 })]);
                let mountain = SearchFor::LandTypes { types: land_types(&["Mountain"]), basic: false };
                let n = activated(d, "{2}", false, vec![], vec![search(mountain, SearchTo::Hand)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Ruthless Winnower" => s(
            &[
                "At the beginning of each player's upkeep, that player sacrifices a non-Elf creature of their choice.",
            ],
            |d, _| {
                let e = sacrifice(W4cP3Who::Active, W4cP3What::CreatureNot("Elf"));
                on(d, When::Upkeep { your_turn_only: false }, vec![], vec![e]);
            },
        ),
        "Sadistic Shell Game" => s(
            &[
                "Starting with the next opponent in turn order, each player chooses a creature you don't control. Destroy the chosen creatures.",
            ],
            |d, _| {
                let choose = pick(W4cP3Who::EachFromNextOpponent, W4cP3From::NotYours(W4cP3What::Creature), W4cP3Then::Destroy);
                spell(d, vec![], vec![p3(W4cP3Effect::Pick(choose))]);
            },
        ),
        "Seize the Spotlight" => s(
            &[
                "Each opponent chooses fame or fortune. For each player who chose fame, gain control of a creature that player controls until end of turn. Untap those creatures and they gain haste until end of turn. For each player who chose fortune, you draw a card and create a Treasure token.",
            ],
            |d, t| {
                spell(d, vec![], vec![p3(W4cP3Effect::FameOrFortune { treasure: t.treasure })]);
            },
        ),
        "Shadrix Silverquill" => s(
            &[
                "At the beginning of combat on your turn, you may choose two. Each mode must target a different player.",
                "• Target player creates a 2/1 white and black Inkling creature token with flying.",
                "• Target player draws a card and loses 1 life.",
                "• Target player puts a +1/+1 counter on each creature they control.",
            ],
            |d, t| {
                // Every pair of the three modes, as one mode each; the two player slots can't be the same player.
                let one = |m: usize, k: u8| match m {
                    0 => vec![Effect::CreateToken { who: Who::TargetPlayer(k), def: t.inkling, n: 1 }],
                    1 => vec![
                        Effect::Draw { who: Who::TargetPlayer(k), n: 1 },
                        Effect::LoseLife { who: Who::TargetPlayer(k), n: 1 },
                    ],
                    _ => vec![p3(W4cP3Effect::SlotPlayerCountersEach(k))],
                };
                let pairs = [(0, 1), (0, 2), (1, 2)];
                let both = pairs.map(|(a, b)| Ability::new(vec![Filter::PLAYER; 2], [one(a, 0), one(b, 1)].concat()));
                on_modal(d, When::BeginCombatYourTurn, None, both.to_vec());
                d.lp_pb.w4c_p3_may_decline = true;
            },
        ),
        "Skullwinder" => s(
            &[
                "When this creature enters, return target card from your graveyard to your hand, then choose an opponent. That player returns a card from their graveyard to their hand.",
            ],
            |d, _| {
                let theirs = pick(W4cP3Who::AnOpponent, W4cP3From::TheirGraveyard(W4cP3What::Any), W4cP3Then::ToHand);
                let yours = graveyard_cards(false, Controller::You);
                on(d, When::Enters, vec![yours], vec![Effect::Bounce(0), p3(W4cP3Effect::Pick(theirs))]);
            },
        ),
        "Slaughter the Strong" => s(
            &[
                "Each player chooses any number of creatures they control with total power 4 or less, then sacrifices all other creatures they control.",
            ],
            |d, _| {
                let keep = W4cP3Keep {
                    keep: &[(W4cP3What::Creature, u8::MAX)],
                    up_to: true,
                    max_power: Some(4),
                    ..KEEP
                };
                spell(d, vec![], vec![p3(W4cP3Effect::Keep(keep))]);
            },
        ),
        "Snort" => s(
            &[
                "Each player may discard their hand and draw five cards. Then Snort deals 5 damage to each opponent who discarded their hand this way.",
                "Flashback {5}{R}",
            ],
            |d, _| {
                d.flashback = ManaCost::parse("{5}{R}");
                spell(d, vec![], vec![p3(W4cP3Effect::MayDiscardHandDraw { n: 5, damage: 5 })]);
            },
        ),
        "Sphinx of Uthuun" => s(
            &[
                "When this creature enters, reveal the top five cards of your library. An opponent separates those cards into two piles. Put one pile into your hand and the other into your graveyard.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![p3(W4cP3Effect::PilesFromTop(5))]);
            },
        ),
        "Stick Together" => s(
            &[
                "Each player chooses a party from among creatures they control, then sacrifices the rest.",
            ],
            |d, _| {
                let party = W4cP3Keep {
                    keep: &[
                        (W4cP3What::CreatureOf("Cleric"), 1),
                        (W4cP3What::CreatureOf("Rogue"), 1),
                        (W4cP3What::CreatureOf("Warrior"), 1),
                        (W4cP3What::CreatureOf("Wizard"), 1),
                    ],
                    up_to: true,
                    ..KEEP
                };
                spell(d, vec![], vec![p3(W4cP3Effect::Keep(party))]);
            },
        ),
        "Syphon Flesh" => s(
            &[
                "Each other player sacrifices a creature of their choice. You create a 2/2 black Zombie creature token for each creature sacrificed this way.",
            ],
            |d, t| {
                let take = pick(
                    W4cP3Who::Opponents,
                    W4cP3From::Controls(W4cP3What::Creature),
                    W4cP3Then::SacrificeForTokens { def: t.zombie },
                );
                spell(d, vec![], vec![p3(W4cP3Effect::Pick(take))]);
            },
        ),
        "Tempt with Glory" => s(
            &[
                "Tempting offer — Put a +1/+1 counter on each creature you control. Each opponent may put a +1/+1 counter on each creature they control. For each opponent who does, put a +1/+1 counter on each creature you control.",
            ],
            |d, _| {
                spell(d, vec![], vec![p3(W4cP3Effect::TemptWithGlory)]);
            },
        ),
        "Tempt with Immortality" => s(
            &[
                "Tempting offer — Return a creature card from your graveyard to the battlefield. Each opponent may return a creature card from their graveyard to the battlefield. For each opponent who does, return a creature card from your graveyard to the battlefield.",
            ],
            |d, _| {
                let yours = pick(W4cP3Who::You, W4cP3From::YourGraveyard(W4cP3What::Creature), W4cP3Then::ReturnToYou);
                let theirs = W4cP3Pick {
                    may: true,
                    ..pick(W4cP3Who::Opponents, W4cP3From::TheirGraveyard(W4cP3What::Creature), W4cP3Then::ReturnOwnTempt)
                };
                spell(d, vec![], vec![p3(W4cP3Effect::Pick(yours)), p3(W4cP3Effect::Pick(theirs))]);
            },
        ),
        "Terrapact Intimidator" => s(
            &[
                "When this creature enters, target opponent may have you create two Lander tokens. If they don't, put two +1/+1 counters on this creature.",
            ],
            |d, t| {
                const COUNTERS: &[Effect] = &[Effect::CountersSelf { n: 2 }];
                // The token's card number is only known here, so the list is leaked (once per pool built).
                let landers: &'static [Effect] = Box::leak(Box::new([Effect::CreateToken { who: Who::You, def: t.lander, n: 2 }]));
                on(d, When::Enters, vec![OPPONENT], vec![p3(W4cP3Effect::Offer { slot: 0, yes: landers, no: COUNTERS })]);
            },
        ),
        "Tragic Arrogance" => s(
            &[
                "For each player, you choose from among the permanents that player controls an artifact, a creature, an enchantment, and a planeswalker. Then each player sacrifices all other nonland permanents they control.",
            ],
            |d, _| {
                let keep = W4cP3Keep {
                    by_you: true,
                    among: W4cP3What::Nonland,
                    keep: &[
                        (W4cP3What::Artifact, 1),
                        (W4cP3What::Creature, 1),
                        (W4cP3What::Enchantment, 1),
                        (W4cP3What::Planeswalker, 1),
                    ],
                    ..KEEP
                };
                spell(d, vec![], vec![p3(W4cP3Effect::Keep(keep))]);
            },
        ),
        "Tribute to Hunger" => s(
            &[
                "Target opponent sacrifices a creature of their choice. You gain life equal to that creature's toughness.",
            ],
            |d, _| {
                let take = pick(
                    W4cP3Who::Slot(0),
                    W4cP3From::Controls(W4cP3What::Creature),
                    W4cP3Then::SacrificeForToughness,
                );
                spell(d, vec![OPPONENT], vec![p3(W4cP3Effect::Pick(take))]);
            },
        ),
        "Tribute to the Wild" => s(
            &[
                "Each opponent sacrifices an artifact or enchantment of their choice.",
            ],
            |d, _| {
                spell(d, vec![], vec![sacrifice(W4cP3Who::Opponents, W4cP3What::ArtifactOrEnchantment)]);
            },
        ),
        "Voracious Fell Beast" => s(
            &[
                "When this creature enters, each opponent sacrifices a creature of their choice. Create a Food token for each creature sacrificed this way.",
            ],
            |d, t| {
                let take = pick(
                    W4cP3Who::Opponents,
                    W4cP3From::Controls(W4cP3What::Creature),
                    W4cP3Then::SacrificeForTokens { def: t.food },
                );
                on(d, When::Enters, vec![], vec![p3(W4cP3Effect::Pick(take))]);
            },
        ),
        "Will of the Jeskai" => s(
            &[
                "Choose one. If you control a commander as you cast this spell, you may choose both instead.",
                "• Each player may discard their hand and draw five cards.",
                "• Each instant and sorcery card in your graveyard gains flashback until end of turn. The flashback cost is equal to its mana cost.",
            ],
            |d, _| {
                let wheel = p3(W4cP3Effect::MayDiscardHandDraw { n: 5, damage: 0 });
                let flashback = Effect::LaneLpPa(LpPaEffect::InstantsSorceriesGainFlashback);
                d.modes = vec![
                    Ability::new(vec![], vec![wheel]),
                    Ability::new(vec![], vec![flashback]),
                    Ability::new(vec![], vec![wheel, flashback]),
                ];
                d.last_mode_needs_commander = true;
            },
        ),
        _ => None,
    }
}

pub const W4_C_P3_SCRIPTED: &[&str] = &[
    "Anowon, the Ruin Sage",
    "Archfiend of Depravity",
    "Bellowing Mauler",
    "Boneyard Parley",
    "Combustible Gearhulk",
    "Damocles Base, Sword of Kang",
    "Demanding Dragon",
    "Destined Confrontation",
    "Divine Reckoning",
    "Drana, the Last Bloodchief",
    "Dredge the Mire",
    "Druid of Purification",
    "Fact or Fiction",
    "Fortunate Few",
    "High Perfect Morcant",
    "Highcliff Felidar",
    "Manifold Insights",
    "Midnight Crusader Shuttle",
    "Mire in Misery",
    "Murmurs from Beyond",
    "Palantír of Orthanc",
    "Planetary Annihilation",
    "Plargg and Nassari",
    "Rejoin the Fight",
    "Relic of Progenitus",
    "Ruin Grinder",
    "Ruthless Winnower",
    "Sadistic Shell Game",
    "Seize the Spotlight",
    "Shadrix Silverquill",
    "Skullwinder",
    "Slaughter the Strong",
    "Snort",
    "Sphinx of Uthuun",
    "Stick Together",
    "Syphon Flesh",
    "Tempt with Glory",
    "Tempt with Immortality",
    "Terrapact Intimidator",
    "Tragic Arrogance",
    "Tribute to Hunger",
    "Tribute to the Wild",
    "Voracious Fell Beast",
    "Will of the Jeskai",
];
