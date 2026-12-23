//! Cards push 3, lane L15: NL league-deck and precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_l15.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPEffect, LpPaEffect, LpPbEffect};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Every multiset of three modes is one mode (10), as Mystic Confluence. Two "destroy target
        // artifact" modes may pick the same artifact, as the card allows.
        "Fiery Confluence" => s(
            &[
                "Choose three. You may choose the same mode more than once.",
                "• Fiery Confluence deals 1 damage to each creature.",
                "• Fiery Confluence deals 2 damage to each opponent.",
                "• Destroy target artifact.",
            ],
            |d, _| {
                let mut sets = Vec::new();
                for a in 0..3 {
                    for b in a..3 {
                        for c in b..3 {
                            let mut targets: Vec<Filter> = Vec::new();
                            let mut effects = Vec::new();
                            for i in [a, b, c] {
                                match i {
                                    0 => effects.push(damage(1, Recipient::EachCreature { without_flying: false })),
                                    1 => effects.push(damage(2, Recipient::EachOpponent)),
                                    _ => {
                                        let slot = targets.len() as u8;
                                        targets.push(ARTIFACT);
                                        effects.push(Effect::Destroy(slot));
                                    }
                                }
                            }
                            sets.push(Ability::new(targets, effects));
                        }
                    }
                }
                modes(d, sets);
            },
        ),
        // As Curator of Destinies' piles, four cards.
        "Riddles in the Dark" => s(
            &["Look at the top four cards of your library and separate them into a face-down pile and a face-up pile. An opponent chooses one of the piles. Put that pile into your hand and the other into your graveyard."],
            |d, _| spell(d, vec![], vec![Effect::Piles { n: 4, face_down: true }]),
        ),
        // The counter trigger as Predator Ooze's (lane Q's tracker counts every damage it deals).
        "Vampiric Dragon" => s(
            &[
                "Whenever a creature dealt damage by this creature this turn dies, put a +1/+1 counter on this creature.",
                "{1}{R}: This creature deals 1 damage to target creature.",
            ],
            |d, _| {
                d.lp_q.tracks_creatures_damaged = true;
                on(d, When::LpQCreatureDealtDamageByThisDies, vec![], vec![Effect::CountersSelf { n: 1 }]);
                activated(d, "{1}{R}", false, vec![CREATURE], vec![damage(1, Recipient::Target(0))]);
            },
        ),
        "Venomcrawler" => s(
            &["Devourer of Souls — Whenever another creature dies, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::AnotherCreatureDies, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Skittering Invasion" => s(
            &["Create five 0/1 colorless Eldrazi Spawn creature tokens. They have \"Sacrifice this token: Add {C}.\""],
            |d, t| spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.eldrazi_spawn, n: 5 }]),
        ),
        // The two targets can't overlap: a creature on the battlefield and a card in a graveyard.
        "Cruel Revival" => s(
            &["Destroy target non-Zombie creature. It can't be regenerated. Return up to one target Zombie card from your graveyard to your hand."],
            |d, _| {
                let victim = Filter { not_subtype: Some("Zombie"), ..CREATURE };
                let zombie = Filter { subtype: Some("Zombie"), ..graveyard_cards(false, Controller::You) };
                let mut a = Ability::new(vec![victim, zombie], vec![Effect::DestroyNoRegen(0), Effect::Bounce(1)]);
                a.min_targets = Some(1); // the Zombie card is "up to one"
                d.spell = Some(a);
            },
        ),
        // Diligent Excavator's historic trigger; "triggers only once each turn" as w2_l3's
        // Effect::OnlyOnceEachTurn. Doctor's companion is deck building only.
        "Sarah Jane Smith" => s(
            &["Whenever you cast a historic spell, investigate. This ability triggers only once each turn.", "Doctor's companion"],
            |d, t| {
                on(d, When::LpPcYouCastHistoric, vec![], vec![Effect::OnlyOnceEachTurn, Effect::Investigate { def: t.clue, n: 1 }]);
            },
        ),
        // X twice in the cost as Treasure Vault; the mana value X target as Geth's.
        "Deepfire Elemental" => s(&["{X}{X}{1}: Destroy target artifact or creature with mana value X."], |d, _| {
            let f = Filter { players: false, planeswalkers: false, artifacts: true, mana_value_is_x: true, ..Filter::ANY };
            activated(d, "{X}{X}{1}", false, vec![f], vec![Effect::Destroy(0)]);
        }),
        // Morph as Willbender; Monster Manual's put.
        "Root Elemental" => s(
            &["Morph {5}{G}{G}", "When this creature is turned face up, you may put a creature card from your hand onto the battlefield."],
            |d, _| {
                d.morph = ManaCost::parse("{5}{G}{G}");
                on(d, When::TurnedFaceUp, vec![], vec![Effect::MayPutCreatureFromHand]);
            },
        ),
        // Scion of Oona's other-permanents-with-a-subtype scope (the Admiral is no Vehicle).
        "Aeronaut Admiral" => s(&["Vehicles you control have flying."], |d, _| {
            static_on(d, Scope::OtherYourSubtypePermanents("Vehicle"), false, Keywords::FLYING);
        }),
        // Ravenous as Jacked Rabbit; the graveyard landfall as Bloodghast's, with Furious
        // Forebear's pay-then-return.
        "Hormagaunt Horde" => s(
            &[
                "Ravenous",
                "Endless Swarm — Whenever a land you control enters, you may pay {2}{G}. If you do, return this card from your graveyard to your hand.",
            ],
            |d, _| {
                d.enters_with_x_counters = true;
                conditional(d, When::Enters, Condition::XAtLeast(5), vec![], vec![draw(1)]);
                d.gr_pc.graveyard_triggers = true;
                let cost = ManaCost::parse("{2}{G}").expect("cost");
                on(d, When::GrPcGraveyardLandYouControlEnters, vec![], vec![Effect::MayPay(cost), Effect::ReturnSelfToHand]);
            },
        ),
        // Prepared as Leech Collector; Gleaming Splendor's opponent-second-draw trigger.
        "Defacing Duskmage" => s(
            &["Whenever an opponent draws their second card each turn, this creature becomes prepared."],
            |d, _| {
                d.prepare.card = true;
                let edit = vec![draw(2), Effect::LoseLife { who: Who::You, n: 2 }, Effect::LoseLife { who: Who::EachOpponent, n: 2 }];
                d.omen = Some(bolt_core::Omen {
                    name: "Vandal's Edit".into(),
                    cost: ManaCost::parse("{1}{W}{B}").expect("cost"),
                    instant: true,
                    spell: Ability::new(vec![], edit),
                });
                on(d, When::OpponentDrawsSecond, vec![], vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)]);
            },
        ),
        // Cascade as Bituminous Blast; rebound as Ephemerate.
        "Into the Time Vortex" => s(&["Cascade", "Rebound"], |d, _| {
            on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
            spell(d, vec![], vec![Effect::Rebound]);
        }),
        // "Your second main phase" as Scheming Silvertongue's; Ugin's put, up to one.
        "Kona, Rescue Beastie" => s(
            &["Survival — At the beginning of your second main phase, if Kona is tapped, you may put a permanent card from your hand onto the battlefield."],
            |d, _| {
                conditional(d, When::PostcombatMainYourTurn, Condition::SourceTapped, vec![], vec![Effect::PermanentsFromHandUpTo(1)]);
            },
        ),
        // Diluvian Primordial's free cast that exiles the spell after; the damaged player's
        // graveyard by `mp_that_player` (game/mp_pd.rs).
        "Wrexial, the Risen Deep" => s(
            &["Whenever Wrexial deals combat damage to a player, you may cast target instant or sorcery card from that player's graveyard without paying its mana cost. If that spell would be put into a graveyard, exile it instead."],
            |d, _| {
                let card = Filter { instant_or_sorcery: true, mp_that_player: true, ..graveyard_cards(false, Controller::Opponent) };
                on(d, When::DealsCombatDamageToPlayer, vec![card], vec![Effect::LaneLpP(LpPEffect::MayCastSlotFreeExiledAfter(0))]);
            },
        ),
        // As Wrexial's cast; cipher as Hidden Strings.
        "Arcane Heist" => s(
            &[
                "You may cast target instant or sorcery card from an opponent's graveyard without paying its mana cost. If that spell would be put into their graveyard, exile it instead.",
                "Cipher",
            ],
            |d, _| {
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::Opponent) };
                let effects = vec![Effect::LaneLpP(LpPEffect::MayCastSlotFreeExiledAfter(0)), Effect::LaneLpPb(LpPbEffect::Cipher)];
                spell(d, vec![card], effects);
                on(d, When::LpPbEncodedCreatureHit, vec![], vec![Effect::LaneLpPb(LpPbEffect::CastCipherCopy)]);
            },
        ),
        // Rhystic Study's "unless that player pays"; annihilator's sacrifice, by "that player".
        "Spelltithe Enforcer" => s(
            &["Whenever an opponent casts a spell, that player sacrifices a permanent of their choice unless they pay {1}."],
            |d, _| {
                let sacrifice = Effect::SacrificePermanents { who: Who::ThatPlayer, n: 1 };
                on(d, When::OpponentCasts, vec![], vec![Effect::UnlessOpponentPays(1), sacrifice]);
            },
        ),
        _ => None,
    }
}

pub const W3_L15_SCRIPTED: &[&str] = &[
    "Fiery Confluence",
    "Riddles in the Dark",
    "Vampiric Dragon",
    "Venomcrawler",
    "Skittering Invasion",
    "Cruel Revival",
    "Sarah Jane Smith",
    "Deepfire Elemental",
    "Root Elemental",
    "Aeronaut Admiral",
    "Hormagaunt Horde",
    "Defacing Duskmage",
    "Into the Time Vortex",
    "Kona, Rescue Beastie",
    "Wrexial, the Risen Deep",
    "Arcane Heist",
    "Spelltithe Enforcer",
];
