//! Playgroup decks, Mac lane O: RuricMo's goad deck (NL 1602, Nelly Borca, Impulsive Accuser).
//! Conventions: docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests: tests/pg_lp_o.rs.
//! Engine pieces: bolt-core/src/game/lp_o.rs. A two-player engine: "goaded" means it attacks each
//! combat if able (its only legal defender is the goading player's side, CR 701.38).
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpJEffect, LpOEffect, LpOExt, MpPbEffect};

fn lane(e: LpOEffect) -> Effect {
    Effect::LaneLpO(e)
}

/// Red and white (Needle Spires).
const RW: [bool; 5] = [true, false, false, true, false];

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Access Tunnel" => s(
            &["{T}: Add {C}.", "{3}, {T}: Target creature with power 3 or less can't be blocked this turn."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let small = Filter { creature_max_power: Some(3), ..CREATURE };
                activated(d, "{3}", true, vec![small], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
            },
        ),
        "Agitator Ant" => s(
            &["At the beginning of your end step, each player may put two +1/+1 counters on a creature they control. Goad each creature that had counters put on it this way."],
            |d, _| {
                let each = lane(LpOEffect::EachPlayerMayPutTwoCounters { goad: true });
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![each]);
            },
        ),
        "Ancient Stone Idol" => s(
            &[
                "This spell costs {1} less to cast for each attacking creature.",
                "When this creature dies, create a 6/12 colorless Construct artifact creature token with trample.",
            ],
            |d, t| {
                d.reduction = Some(Reduction::PerAnyAttackingCreature);
                on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.construct_6_12, n: 1 }]);
            },
        ),
        "Anya, Merciless Angel" => s(
            &[
                "Anya gets +3/+3 for each opponent whose life total is less than half their starting life total.",
                "As long as an opponent's life total is less than half their starting life total, Anya has indestructible.",
            ],
            |d, _| {
                // +3/+3 for each such opponent (two players: one, under the same condition as the
                // indestructible).
                static_on(d, Scope::This, false, Keywords::INDESTRUCTIBLE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 3;
                st.toughness = 3;
                st.condition = Some(StaticCondition::LpOOpponentBelowHalfStartingLife);
                st.scale = Some(Scale::MpPbOpponentsBelowHalfStartingLife);
            },
        ),
        "Bloodthirsty Blade" => s(
            &[
                "Equipped creature gets +2/+0 and is goaded.",
                "{1}: Attach this Equipment to target creature an opponent controls. Activate only as a sorcery.",
            ],
            |d, _| {
                attached(d, false, 2, 0, Keywords::NONE);
                d.goads_enchanted = true; // read for any attached permanent (`Game::is_goaded`)
                let n = activated(d, "{1}", false, vec![OPP_CREATURE], vec![Effect::Attach { slot: 0 }]);
                d.activated[n].sorcery = true;
            },
        ),
        "Boros Reckoner" => s(
            &[
                "Whenever this creature is dealt damage, it deals that much damage to any target.",
                "{R/W}: This creature gains first strike until end of turn.",
            ],
            |d, _| {
                on(d, When::DealtDamage, vec![Filter::ANY], vec![Effect::DamageAmountToAny(0)]);
                activated(d, "{R/W}", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::FIRST_STRIKE }]);
            },
        ),
        "Brash Taunter" => s(
            &[
                "Whenever this creature is dealt damage, it deals that much damage to target opponent.",
                "{2}{R}, {T}: This creature fights another target creature.",
            ],
            |d, _| {
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                on(d, When::DealtDamage, vec![opp], vec![Effect::DamageAmountToAny(0)]);
                let other = Filter { other: true, ..CREATURE };
                activated(d, "{2}{R}", true, vec![other], vec![Effect::Fight(0)]);
            },
        ),
        "Comeuppance" => s(
            &["Prevent all damage that would be dealt to you and planeswalkers you control this turn by sources you don't control. If damage from a creature source is prevented this way, Comeuppance deals that much damage to that creature. If damage from a noncreature source is prevented this way, Comeuppance deals that much damage to the source's controller."],
            |d, _| spell(d, vec![], vec![lane(LpOEffect::Comeuppance)]),
        ),
        "Curse of Opulence" => s(
            &[
                "Enchant player",
                "Whenever enchanted player is attacked, create a Gold token. Each opponent attacking that player does the same.",
            ],
            |d, t| {
                d.aura = true;
                spell(d, vec![Filter::PLAYER], vec![]);
                let gold = lane(LpOEffect::GoldForYouAndAttackingOpponent { def: t.gold });
                on(d, When::LpOEnchantedPlayerAttacked, vec![], vec![gold]);
            },
        ),
        "Darien, King of Kjeldor" => s(&["Whenever you're dealt damage, you may create that many 1/1 white Soldier creature tokens."], |d, t| {
            may(d, When::LpOYoureDealtDamage, vec![], vec![Effect::CreateTokensAmount { def: t.soldier }]);
        }),
        "Duelist's Heritage" => s(
            &["Whenever one or more creatures attack, you may have target attacking creature gain double strike until end of turn."],
            |d, _| {
                let attacker = Filter { attacking: true, ..CREATURE };
                let grant = Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE };
                d.triggers.push(Trigger { when: When::PlayerAttacks, ability: up_to(vec![attacker], vec![grant]) });
            },
        ),
        "Fiendish Duo" => s(
            &["If a source would deal damage to an opponent, it deals double that damage to that player instead."],
            |d, _| d.lp_o.doubles_any_damage_to_opponents = true,
        ),
        "Frontier Warmonger" => s(
            &["Whenever one or more creatures attack one of your opponents or a planeswalker they control, those creatures gain menace until end of turn."],
            |d, _| {
                // Two players: only your creatures can attack your opponent and theirs.
                on(d, When::YouAttack, vec![], vec![lane(LpOEffect::GrantYourAttackersEot(Keywords::MENACE))]);
                // More than two players: another player's creatures attacking your opponents.
                let theirs = Effect::MpPb(MpPbEffect::MenaceAttackersAtYourOpponents);
                on(d, When::MpPbOtherPlayerAttacksYourOpponent, vec![], vec![theirs]);
            },
        ),
        "Gideon's Sacrifice" => s(
            &["Choose a creature or planeswalker you control. All damage that would be dealt this turn to you and permanents you control is dealt to the chosen permanent instead ."],
            |d, _| spell(d, vec![], vec![lane(LpOEffect::RedirectToChosenThisTurn)]),
        ),
        "Havoc Eater" => s(
            &["When this creature enters, for each opponent, goad up to one target creature that opponent controls. Put X +1/+1 counters on this creature, where X is the total power of creatures goaded this way."],
            |d, _| {
                // Per opponent, up to one target (lane PD's per-player slots; one in a 1v1 game).
                let eat = per_slot(OPP_CREATURE, |k| lane(LpOEffect::GoadSlotCountersEqualPower(k)));
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(per_player(OPP_CREATURE, bolt_core::LpPdSlot::EachUpTo), eat) });
            },
        ),
        "Hot Pursuit" => s(
            &[
                "When this enchantment enters, suspect target creature an opponent controls. As long as this enchantment remains on the battlefield, that creature is also goaded.",
                "At the beginning of combat on your turn, if two or more players have lost the game, gain control of all goaded and/or suspected creatures until end of turn. Untap them. They gain haste until end of turn.",
            ],
            |d, _| {
                on(d, When::Enters, vec![OPP_CREATURE], vec![lane(LpOEffect::SuspectAndGoadWhileSource(0))]);
                // Two players: once two players have lost, the game is over, so the second ability
                // exists only with more than two players (game/mp_pb.rs).
                on(d, When::MpPbBeginCombatYourTurn, vec![], vec![Effect::MpPb(MpPbEffect::HotPursuitSteal)]);
            },
        ),
        "Immortal Obligation" => s(
            &["Return target creature card from an opponent's graveyard to the battlefield under their control with a duty counter on it. For as long as that creature has a duty counter on it, it is goaded, can't attack you or a permanent you control, and can't block creatures you control."],
            |d, _| {
                spell(d, vec![graveyard_cards(true, Controller::Opponent)], vec![lane(LpOEffect::ReturnWithDutyCounter(0))]);
            },
        ),
        "Kazuul, Tyrant of the Cliffs" => s(
            &["Whenever a creature an opponent controls attacks, if you're the defending player, create a 3/3 red Ogre creature token unless that creature's controller pays {3}."],
            |d, t| {
                // Two players: every attack by the opponent is at you or yours.
                let ogre = Effect::CreateToken { who: Who::You, def: t.ogre_3, n: 1 };
                on(d, When::LpNCreatureAttacksYou, vec![], vec![Effect::UnlessOpponentPays(3), ogre]);
            },
        ),
        "Labyrinth of Skophos" => s(&["{T}: Add {C}.", "{4}, {T}: Remove target attacking or blocking creature from combat."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            let fighting = Filter { lpo_attacking_or_blocking: true, ..CREATURE };
            activated(d, "{4}", true, vec![fighting], vec![lane(LpOEffect::RemoveFromCombat(0))]);
        }),
        "Nelly Borca, Impulsive Accuser" => s(
            &[
                "Whenever Nelly Borca attacks, suspect target creature. Then goad all suspected creatures.",
                "Whenever one or more creatures an opponent controls deal combat damage to one or more of your opponents, you and the controller of those creatures each draw a card.",
            ],
            |d, _| {
                on(d, When::Attacks, vec![CREATURE], vec![lane(LpOEffect::Suspect(0)), lane(LpOEffect::GoadAllSuspected)]);
                // Two players: your only opponent controls those creatures, and a creature can't
                // attack its own controller, so the second ability triggers only with more than two
                // players (game/mp_pb.rs).
                let both = Effect::MpPb(MpPbEffect::YouAndThatPlayerDraw);
                on(d, When::MpPbOtherPlayerHitsYourOpponent, vec![], vec![both]);
            },
        ),
        "Orzhov Advokist" => s(
            &["At the beginning of your upkeep, each player may put two +1/+1 counters on a creature they control. If a player does, creatures that player controls can't attack you or planeswalkers you control until your next turn."],
            |d, _| {
                let each = lane(LpOEffect::EachPlayerMayPutTwoCounters { goad: false });
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![each]);
            },
        ),
        "Otherworldly Escort" => s(
            &[
                "When this creature dies, if it's not a Spirit, return it to the battlefield under its owner's control with four charge counters on it. It's a Spirit Detective.",
                "{1}{W}, {T}, Remove a charge counter from this creature: Destroy target creature that dealt damage to you this turn.",
            ],
            |d, _| {
                on(d, When::Dies, vec![], vec![lane(LpOEffect::ReturnAsSpiritDetective)]);
                let hit_you = Filter { lpo_dealt_damage_to_you_this_turn: true, ..CREATURE };
                let n = activated(d, "{1}{W}", true, vec![hit_you], vec![Effect::Destroy(0)]);
                d.activated[n].remove_kind_counters = 1;
            },
        ),
        "Prisoner's Dilemma" => s(
            &[
                "Each opponent secretly chooses silence or snitch, then the choices are revealed. If each opponent chose silence, Prisoner's Dilemma deals 4 damage to each of them. If each opponent chose snitch, Prisoner's Dilemma deals 8 damage to each of them. Otherwise, Prisoner's Dilemma deals 12 damage to each opponent who chose silence.",
                "Flashback {5}{R}{R}",
            ],
            |d, _| {
                // Two players: one opponent, so "otherwise" never happens.
                spell(d, vec![], vec![lane(LpOEffect::PrisonersDilemma)]);
                d.flashback = ManaCost::parse("{5}{R}{R}");
            },
        ),
        "Ransom Note" => s(
            &[
                "When this artifact enters, surveil 1.",
                "{2}, Sacrifice this artifact: Choose one \u{2014}",
                "\u{2022} Cloak the top card of your library.",
                "\u{2022} Goad target creature.",
                "\u{2022} Draw a card.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 1 }]);
                // The mode is chosen as it's activated (CR 700.2): one ability per mode (Koma's).
                for (targets, effect) in [
                    (vec![], lane(LpOEffect::CloakTop)),
                    (vec![CREATURE], Effect::Goad(0)),
                    (vec![], draw(1)),
                ] {
                    let n = activated(d, "{2}", false, targets, vec![effect]);
                    d.activated[n].sacrifice_self = true;
                }
            },
        ),
        "Redemption Arc" => s(
            &[
                "Enchant creature",
                "Enchanted creature has indestructible and is goaded.",
                "{1}{W}: Exile enchanted creature.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 0, 0, Keywords::INDESTRUCTIBLE);
                d.goads_enchanted = true;
                activated(d, "{1}{W}", false, vec![], vec![lane(LpOEffect::ExileEnchanted)]);
            },
        ),
        "Rite of the Raging Storm" => s(
            &[
                "Creatures named Lightning Rager can't attack you or planeswalkers you control.",
                "At the beginning of each player's upkeep, that player creates a 5/1 red Elemental creature token named Lightning Rager. It has trample, haste, and \"At the beginning of the end step, sacrifice this token.\"",
            ],
            |d, t| {
                d.lp_o.named_cant_attack_you = Some("Lightning Rager");
                let rager = Effect::CreateToken { who: Who::ActivePlayer, def: t.lightning_rager, n: 1 };
                on(d, When::Upkeep { your_turn_only: false }, vec![], vec![rager]);
            },
        ),
        "Smuggler's Share" => s(
            &["At the beginning of each end step, draw a card for each opponent who drew two or more cards this turn, then create a Treasure token for each opponent who had two or more lands enter the battlefield under their control this turn."],
            |d, t| {
                let share = lane(LpOEffect::SmugglersShare { def: t.treasure });
                on(d, When::EndStep { your_turn_only: false }, vec![], vec![share]);
            },
        ),
        "Spectacular Showdown" => s(
            &[
                "Put a double strike counter on target creature, then goad each creature that had a double strike counter put on it this way.",
                "Overload {4}{R}{R}{R}",
            ],
            |d, _| {
                spell(d, vec![CREATURE], vec![lane(LpOEffect::DoubleStrikeCounterAndGoad(0))]);
                // Overload as a kicker of the difference (Cyclonic Rift's way).
                d.kicker = ManaCost::parse("{3}{R}{R}");
                d.kicked_spell = Some(Ability::new(vec![], vec![lane(LpOEffect::DoubleStrikeCounterAndGoadEach)]));
            },
        ),
        "Stalking Leonin" => s(
            &[
                "When this creature enters, secretly choose an opponent.",
                "Reveal the player you chose: Exile target creature that's attacking you if it's controlled by the chosen player. Activate only once.",
            ],
            |d, _| {
                // Two players: the chosen opponent is the only one, and every creature attacking
                // you is theirs. "Attacking you": not your planeswalkers (CR 506.2), at every table size.
                // More than two players: the opponent is chosen as it enters, and the target must
                // be attacking you (game/mp_pb.rs).
                on(d, When::MpPbEnters, vec![], vec![Effect::MpPb(MpPbEffect::ChooseOpponentForSource)]);
                let attacker = Filter { attacking: true, lpo_attacking_you: true, mppb_attacking_you: true, ..OPP_CREATURE };
                let exile = Effect::MpPb(MpPbEffect::ExileSlotIfChosenPlayers(0));
                let n = activated(d, "", false, vec![attacker], vec![exile]);
                d.activated[n].once = true;
            },
        ),
        "Take the Bait" => s(
            &[
                "Cast this spell only during combat on an opponent's turn.",
                "Prevent all combat damage that would be dealt to you and planeswalkers you control this turn. Untap all attacking creatures and goad them. After this phase, there is an additional combat phase.",
            ],
            |d, _| {
                d.lp_o.cast_only_during_opponents_combat = true;
                let bait = lane(LpOEffect::PreventCombatDamageUntapGoadAttackers);
                spell(d, vec![], vec![bait, Effect::AdditionalCombatAfterThisPhase]);
            },
        ),
        "Trouble in Pairs" => s(
            &[
                "If an opponent would begin an extra turn, that player skips that turn instead.",
                "Whenever an opponent attacks you with two or more creatures, draws their second card each turn, or casts their second spell each turn, you draw a card.",
            ],
            |d, _| {
                d.lp_o.opponents_skip_extra_turns = true;
                on(d, When::OpponentAttacksWithAtLeastTwo, vec![], vec![draw(1)]);
                on(d, When::OpponentDrawsSecond, vec![], vec![draw(1)]);
                on(d, When::OpponentCastsSecondSpell, vec![], vec![draw(1)]);
            },
        ),
        "Vengeful Ancestor" => s(
            &[
                "Whenever this creature enters or attacks, goad target creature.",
                "Whenever a goaded creature attacks, it deals 1 damage to its controller.",
            ],
            |d, _| {
                on(d, When::Enters, vec![CREATURE], vec![Effect::Goad(0)]);
                on(d, When::Attacks, vec![CREATURE], vec![Effect::Goad(0)]);
                on(d, When::LpOGoadedCreatureAttacks, vec![], vec![lane(LpOEffect::ExtraDealsOneToItsController)]);
            },
        ),
        "Vow of Duty" => s(
            &["Enchant creature", "Enchanted creature gets +2/+2, has vigilance, and can't attack you or planeswalkers you control."],
            |d, _| vow(d, Keywords::VIGILANCE),
        ),
        "Vow of Lightning" => s(
            &["Enchant creature", "Enchanted creature gets +2/+2, has first strike, and can't attack you or planeswalkers you control."],
            |d, _| vow(d, Keywords::FIRST_STRIKE),
        ),
        "Winds of Rath" => s(&["Destroy all creatures that aren't enchanted. They can't be regenerated."], |d, _| {
            spell(d, vec![], vec![lane(LpOEffect::DestroyAllUnenchantedNoRegen)]);
        }),
        "Disrupt Decorum" => s(&["Goad all creatures you don't control."], |d, _| {
            // Every opponent's creatures (Marisi's effect now goads only the damaged player's).
            spell(d, vec![], vec![Effect::LaneLpJ(LpJEffect::GoadEachCreatureOpponentsControl)]);
        }),
        "Furycalm Snarl" => s(
            &[
                "As this land enters, you may reveal a Mountain or Plains card from your hand. If you don't, this land enters tapped.",
                "{T}: Add {R} or {W}.",
            ],
            |d, _| {
                d.enters_tapped_unless_reveal = Some(["Mountain", "Plains"]);
                d.mana = Some(ManaSource::of(&[Color::Red, Color::White]));
            },
        ),
        "Mob Verdict" => s(
            &["Secret council \u{2014} Each player secretly votes for another player, then those votes are revealed. For each vote an opponent received, Mob Verdict deals 2 damage to that player and each creature that player controls. For each vote you received, draw a card."],
            |d, _| {
                // Two players: each must vote for the other, so the opponent gets one vote and you
                // get one.
                // More than two players: the votes (game/mp_pb.rs), which replace the rest.
                let verdict = Effect::DamageEachOpponentAndTheirs { amount: 2, player: true, planeswalkers: false };
                spell(d, vec![], vec![Effect::MpPb(MpPbEffect::MobVerdict), verdict, draw(1)]);
            },
        ),
        "Needle Spires" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {R} or {W}.",
                "{2}{R}{W}: Until end of turn, this land becomes a 2/1 red and white Elemental creature with double strike. It's still a land.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Red, Color::White]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 2,
                    toughness: 1,
                    subtypes: &["Elemental"],
                    keywords: Keywords::DOUBLE_STRIKE,
                    colors: Some(RW),
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{2}{R}{W}", false, vec![], vec![animate]);
            },
        ),
        "Scavenger Grounds" => s(&["{T}: Add {C}.", "{2}, {T}, Sacrifice a Desert: Exile all graveyards."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            let exile = vec![Effect::ExileGraveyard { who: Who::You }, Effect::ExileGraveyard { who: Who::EachOpponent }];
            let n = activated(d, "{2}", true, vec![], exile);
            d.activated[n].sacrifice_subtype = Some("Desert");
        }),
        "Shiny Impetus" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +2/+2 and is goaded.",
                "Whenever enchanted creature attacks, you create a Treasure token.",
            ],
            |d, t| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 2, 2, Keywords::NONE);
                d.goads_enchanted = true;
                on(d, When::EnchantedAttacks, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
            },
        ),
        "Slayers' Stronghold" => s(
            &["{T}: Add {C}.", "{R}{W}, {T}: Target creature gets +2/+0 and gains vigilance and haste until end of turn."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let pump = Effect::Pump { slot: 0, power: 2, toughness: 0 };
                let grant = Effect::Grant { slot: 0, keywords: Keywords::VIGILANCE.with(Keywords::HASTE) };
                activated(d, "{R}{W}", true, vec![CREATURE], vec![pump, grant]);
            },
        ),
        "Soul Snare" => s(
            &["{W}, Sacrifice this enchantment: Exile target creature that's attacking you or a planeswalker you control."],
            |d, _| {
                // Two players: an attacking creature you don't control attacks you or yours. More:
                // game/w4c_bugs11.rs.
                d.mp_pc.role = bolt_core::MpPcRole::W4cBugs11AttackingYouOrYours;
                let attacker = Filter { attacking: true, ..OPP_CREATURE };
                let n = activated(d, "{W}", false, vec![attacker], vec![Effect::Exile(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Throne of the High City" => s(&["{T}: Add {C}.", "{4}, {T}, Sacrifice this land: You become the monarch."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            let n = activated(d, "{4}", true, vec![], vec![Effect::BecomeMonarch]);
            d.activated[n].sacrifice_self = true;
        }),
        "Wall of Omens" => s(&["When this creature enters, draw a card."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1)]);
        }),
        "Windborn Muse" => s(
            &["Creatures can't attack you unless their controller pays {2} for each creature they control that's attacking you."],
            |d, _| {
                // Ghostly Prison's tax (the merger's hook), the player only.
                d.attack_tax = 2;
                d.attack_tax_player_only = true;
            },
        ),
        _ => None,
    }
}

/// Vow of Duty, Vow of Lightning: "Enchant creature", "Enchanted creature gets +2/+2, has
/// [keyword], and can't attack you or planeswalkers you control."
fn vow(d: &mut CardDef, keyword: Keywords) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
    attached(d, false, 2, 2, keyword);
    d.lp_o.enchanted_cant_attack_you = true;
}

pub const PG_LP_O_SCRIPTED: &[&str] = &[
    "Access Tunnel",
    "Agitator Ant",
    "Ancient Stone Idol",
    "Anya, Merciless Angel",
    "Bloodthirsty Blade",
    "Boros Reckoner",
    "Brash Taunter",
    "Comeuppance",
    "Curse of Opulence",
    "Darien, King of Kjeldor",
    "Disrupt Decorum",
    "Duelist's Heritage",
    "Fiendish Duo",
    "Frontier Warmonger",
    "Furycalm Snarl",
    "Gideon's Sacrifice",
    "Havoc Eater",
    "Hot Pursuit",
    "Immortal Obligation",
    "Kazuul, Tyrant of the Cliffs",
    "Labyrinth of Skophos",
    "Mob Verdict",
    "Needle Spires",
    "Nelly Borca, Impulsive Accuser",
    "Orzhov Advokist",
    "Otherworldly Escort",
    "Prisoner's Dilemma",
    "Ransom Note",
    "Redemption Arc",
    "Rite of the Raging Storm",
    "Scavenger Grounds",
    "Shiny Impetus",
    "Slayers' Stronghold",
    "Smuggler's Share",
    "Soul Snare",
    "Spectacular Showdown",
    "Stalking Leonin",
    "Take the Bait",
    "Throne of the High City",
    "Trouble in Pairs",
    "Vengeful Ancestor",
    "Vow of Duty",
    "Vow of Lightning",
    "Wall of Omens",
    "Windborn Muse",
    "Winds of Rath",
];
