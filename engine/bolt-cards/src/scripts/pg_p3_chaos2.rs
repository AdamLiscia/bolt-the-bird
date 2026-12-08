//! Lane PC: Adam's Chaos deck (NL 44, Yidris), the cards lane PB parked (59c62387). Conventions:
//! docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests: tests/pg_p3_chaos2.rs. Engine
//! pieces: bolt-core/src/game/lp_pc.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{ChaosHook, LpPcEffect};

fn lane(e: LpPcEffect) -> Effect {
    Effect::LaneLpPc(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- random (CR 705, 706; the game's seeded RNG) ----
        "Grip of Chaos" => s(
            &["Whenever a spell or ability is put onto the stack, if it has a single target, reselect its target at random."],
            |d, _| {
                // Triggered from `Game::push_item` (game/lp_pc.rs); trigger 0.
                d.lp_pc.chaos = ChaosHook::GripOfChaos;
                on(d, When::Never, vec![], vec![lane(LpPcEffect::GripReselect)]);
            },
        ),
        "Risky Move" => s(
            &[
                "At the beginning of each player's upkeep, that player gains control of this enchantment.",
                "When you gain control of this enchantment from another player, choose a creature you control and an opponent. Flip a coin. If you lose the flip, that opponent gains control of that creature.",
            ],
            |d, _| {
                let upkeep = When::Upkeep { your_turn_only: false };
                on(d, upkeep, vec![], vec![lane(LpPcEffect::RiskyMoveUpkeep)]);
                // Trigger 1, on any control change from another player (game/lp_pc.rs).
                d.lp_pc.chaos = ChaosHook::GainControl;
                on(d, When::Never, vec![], vec![lane(LpPcEffect::RiskyMoveFlip)]);
            },
        ),
        "Wild Evocation" => s(
            &["At the beginning of each player's upkeep, that player reveals a card at random from their hand. If it's a land card, the player puts it onto the battlefield. Otherwise, the player casts it without paying its mana cost if able."],
            |d, _| {
                let upkeep = When::Upkeep { your_turn_only: false };
                on(d, upkeep, vec![], vec![lane(LpPcEffect::WildEvocationReveal)]);
            },
        ),
        // ---- a choice for a player who isn't the controller; join forces ----
        "Collective Voyage" => s(
            &["Join forces — Starting with you, each player may pay any amount of mana. Each player searches their library for up to X basic land cards, where X is the total amount of mana paid this way, puts them onto the battlefield tapped, then shuffles."],
            |d, _| spell(d, vec![], vec![lane(LpPcEffect::JoinForcesBasics)]),
        ),
        "Ludevic, Necro-Alchemist" => s(
            &[
                "At the beginning of each player's end step, that player may draw a card if a player other than you lost life this turn.",
                "Partner",
            ],
            |d, _| {
                // An intervening "if" (CR 603.4): checked as it triggers and as it resolves.
                let mut a = Ability::new(vec![], vec![lane(LpPcEffect::ActivePlayerMayDraw)]);
                a.condition = Some(Condition::OpponentLostLifeThisTurn);
                d.triggers.push(Trigger {
                    when: When::EndStep { your_turn_only: false },
                    ability: a,
                });
            },
        ),
        "Hive Mind" => s(
            &["Whenever a player casts an instant or sorcery spell, each other player copies that spell. Each of those players may choose new targets for their copy."],
            |d, _| {
                // Triggered from the cast (game/lp_pc.rs), the spell in `extra`; trigger 0.
                d.lp_pc.chaos = ChaosHook::HiveMind;
                on(d, When::Never, vec![], vec![lane(LpPcEffect::EachOtherPlayerCopiesSpell)]);
            },
        ),
        "Curse of Verbosity" => s(
            &[
                "Enchant player",
                "Whenever enchanted player is attacked, you draw a card. Each opponent attacking that player does the same.",
            ],
            |d, _| {
                d.aura = true;
                spell(d, vec![Filter::PLAYER], vec![]);
                let draw = lane(LpPcEffect::YouAndAttackingOpponentDraw);
                on(d, When::LpOEnchantedPlayerAttacked, vec![], vec![draw]);
            },
        ),
        "Karazikar, the Eye Tyrant" => s(
            &[
                "Whenever you attack a player, tap target creature that player controls and goad it.",
                "Whenever an opponent attacks another one of your opponents, you and the attacking player each draw a card and lose 1 life.",
            ],
            |d, _| {
                // Above two players, once per player attacked, its target theirs (game/mp_pc.rs).
                d.mp_pc.role = bolt_core::MpPcRole::EachPlayerAttacked;
                on(d, When::YouAttack, vec![OPP_CREATURE], vec![Effect::Tap(0), Effect::Goad(0)]);
                // Trigger 1, pushed as attacks are declared above two players (game/lp_pc.rs).
                d.lp_pc.chaos = ChaosHook::OpponentAttacksAnother;
                on(d, When::Never, vec![], vec![lane(LpPcEffect::YouAndAttackerDrawLoseOne)]);
            },
        ),
        // ---- cast free / reveal until; play from exile; turn order ----
        "Possibility Storm" => s(
            &["Whenever a player casts a spell from their hand, that player exiles it, then exiles cards from the top of their library until they exile a card that shares a card type with it. That player may cast that card without paying its mana cost. Then they put all cards exiled with this enchantment on the bottom of their library in a random order."],
            |d, _| {
                // Triggered from the cast (game/lp_pc.rs): the spell in `extra`, its caster `about`.
                d.lp_pc.chaos = ChaosHook::PossibilityStorm;
                on(d, When::Never, vec![], vec![lane(LpPcEffect::PossibilityStormExile)]);
            },
        ),
        "Chaos Wand" => s(
            &["{4}, {T}: Target opponent exiles cards from the top of their library until they exile an instant or sorcery card. You may cast that card without paying its mana cost. Then put the exiled cards that weren't cast this way on the bottom of that library in a random order."],
            |d, _| {
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                activated(d, "{4}", true, vec![opp], vec![lane(LpPcEffect::ChaosWandExile)]);
            },
        ),
        "Rashmi, Eternities Crafter" => s(
            &["Whenever you cast your first spell each turn, reveal the top card of your library. You may cast it without paying its mana cost if it's a spell with lesser mana value. If you don't cast it, put it into your hand."],
            |d, _| {
                // Triggered from the cast (game/lp_pc.rs), the spell's mana value in `amount`.
                d.lp_pc.chaos = ChaosHook::FirstSpellEachTurn;
                on(d, When::Never, vec![], vec![lane(LpPcEffect::RashmiReveal)]);
            },
        ),
        "Ian Malcolm, Chaotician" => s(
            &[
                "Whenever a player draws their second card each turn, that player exiles the top card of their library.",
                "During each player's turn, that player may cast a spell from among the cards they don't own exiled with Ian Malcolm, and mana of any type can be spent to cast it.",
            ],
            |d, _| {
                // Trigger 0 from the draw (game/lp_pc.rs), the drawing player `about`; the cast
                // permission is `Game::lppc_exile_playable`.
                d.lp_pc.chaos = ChaosHook::IanMalcolm;
                on(d, When::Never, vec![], vec![lane(LpPcEffect::IanExileTop)]);
            },
        ),
        "Share the Spoils" => s(
            &[
                "When this enchantment enters and whenever an opponent loses the game, exile the top card of each player's library.",
                "During each player's turn, that player may play a land or cast a spell from among cards exiled with this enchantment, and they may spend mana as though it were mana of any color to cast that spell. When they do, exile the top card of their library.",
            ],
            |d, _| {
                // Trigger 0 enters, 1 an opponent loses the game, 2 "When they do" (about the
                // player); the play permission is `Game::lppc_exile_playable` (game/lp_pc.rs).
                d.lp_pc.chaos = ChaosHook::ShareTheSpoils;
                on(d, When::Enters, vec![], vec![lane(LpPcEffect::SpoilsExileEachTop)]);
                on(d, When::Never, vec![], vec![lane(LpPcEffect::SpoilsExileEachTop)]);
                on(d, When::Never, vec![], vec![lane(LpPcEffect::SpoilsExileTop)]);
            },
        ),
        "Averna, the Chaos Bloom" => s(
            &["As you cascade, you may put a land card from among the exiled cards onto the battlefield tapped."],
            |d, _| d.lp_pc.chaos = ChaosHook::Averna, // in cascade (game/lp_pc.rs)
        ),
        "Aeon Engine" => s(
            &["This artifact enters tapped.", "{T}, Exile this artifact: Reverse the game's turn order."],
            |d, _| {
                d.enters_tapped = true;
                let n = activated(d, "", true, vec![], vec![lane(LpPcEffect::ReverseTurnOrder)]);
                d.activated[n].exile_self = true;
            },
        ),
        "Struggle for Project Purity" => s(
            &[
                "As this enchantment enters, choose Brotherhood or Enclave.",
                "• Brotherhood — At the beginning of your upkeep, each opponent draws a card. You draw a card for each card drawn this way.",
                "• Enclave — Whenever a player attacks you with one or more creatures, that player gets twice that many rad counters.",
            ],
            |d, _| {
                d.enter_modes = true;
                let upkeep = When::Upkeep { your_turn_only: true };
                let draws = lane(LpPcEffect::OpponentsDrawYouDrawThatMany);
                conditional(d, upkeep, Condition::ChosenMode(0), vec![], vec![draws]);
                // Trigger 1 from the attack declaration (game/lp_pc.rs); trigger 2 the rad
                // trigger (as Nuclear Fallout's).
                d.lp_pc.chaos = ChaosHook::AttackedYou;
                let rad = lane(LpPcEffect::AttackerGetsTwiceRad { rad: 2 });
                conditional(d, When::Never, Condition::ChosenMode(1), vec![], vec![rad]);
                on(d, When::Never, vec![], vec![Effect::LaneT8(bolt_core::T8Effect::RadMill)]);
            },
        ),
        // ---- the larger ones (game/lp_pc_l.rs) ----
        "Warp World" => s(
            &["Each player shuffles all permanents they own into their library, then reveals that many cards from the top of their library. Each player puts all artifact, creature, and land cards revealed this way onto the battlefield, then does the same for enchantment cards, then puts all cards revealed this way that weren't put onto the battlefield on the bottom of their library."],
            |d, _| spell(d, vec![], vec![lane(LpPcEffect::WarpWorld)]),
        ),
        "Collision of Realms" => s(
            &["Each player shuffles all creatures they own into their library. Each player who shuffled a nontoken creature into their library this way reveals cards from the top of their library until they reveal a creature card, then puts that card onto the battlefield and the rest on the bottom of their library in a random order."],
            |d, _| spell(d, vec![], vec![lane(LpPcEffect::CollisionOfRealms)]),
        ),
        "Order of Succession" => s(
            &["Choose left or right. Starting with you and proceeding in the chosen direction, each player chooses a creature controlled by the next player in that direction. Each player gains control of the creature they chose."],
            |d, _| {
                // `May` Yes: left (the effect after it); No: right (`LpPcState::on_no`).
                let choose = lane(LpPcEffect::OrderOfSuccessionChoose);
                spell(d, vec![], vec![choose, lane(LpPcEffect::OrderOfSuccession { left: true })]);
            },
        ),
        "Thieves' Auction" => s(
            &["Exile all nontoken permanents. Starting with you, each player chooses one of the exiled cards and puts it onto the battlefield tapped under their control. Repeat this process until all cards exiled this way have been chosen."],
            |d, _| spell(d, vec![], vec![lane(LpPcEffect::ThievesAuction)]),
        ),
        "Eon Frolicker" => s(
            &["When this creature enters, if you cast it, target opponent takes an extra turn after this one. Until your next turn, you and planeswalkers you control gain protection from that player."],
            |d, _| {
                // Protection checks: game/lp_pc_l.rs, behind the per-game gate.
                d.lp_pc.chaos = ChaosHook::PlayerProtection;
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                let e = lane(LpPcEffect::ExtraTurnForOpponentProtectionFrom);
                conditional(d, When::Enters, Condition::CastIt, vec![opp], vec![e]);
            },
        ),
        "Cruel Entertainment" => s(
            &["Choose target player and another target player. The first player controls the second player during the second player's next turn, and the second player controls the first player during the first player's next turn."],
            |d, _| {
                // CR 722: who answers is `Game::chooser`; state in game/lp_pc_l.rs, behind the gate.
                // Known simplification: Bolt as controller plays the minimal line (baseline.rs);
                // revisit a learned adversarial policy if Bolt trains on Chaos.
                d.lp_pc.chaos = ChaosHook::TurnControl;
                let e = lane(LpPcEffect::ControlEachOthersNextTurn);
                spell(d, vec![Filter::PLAYER, Filter::PLAYER], vec![e]);
            },
        ),
        _ => None,
    }
}

pub const PG_P3_CHAOS2_SCRIPTED: &[&str] = &[
    "Grip of Chaos",
    "Risky Move",
    "Wild Evocation",
    "Collective Voyage",
    "Ludevic, Necro-Alchemist",
    "Hive Mind",
    "Curse of Verbosity",
    "Karazikar, the Eye Tyrant",
    "Possibility Storm",
    "Chaos Wand",
    "Rashmi, Eternities Crafter",
    "Ian Malcolm, Chaotician",
    "Share the Spoils",
    "Averna, the Chaos Bloom",
    "Aeon Engine",
    "Struggle for Project Purity",
    "Warp World",
    "Collision of Realms",
    "Order of Succession",
    "Thieves' Auction",
    "Eon Frolicker",
    "Cruel Entertainment",
];
