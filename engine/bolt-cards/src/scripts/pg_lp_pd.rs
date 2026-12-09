//! Playgroup deck, Mac lane PD: the missing cards of DonSpider's The Goat (NL 55), a deck that
//! gives its permanents away. Conventions: docs/lane-brief.md. Card text: assets/CMD_oracle.json.
//! Tests: tests/pg_lp_pd.rs. Engine pieces: bolt-core/src/game/lp_pd.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPdEffect, SubsystemEffect};

fn lane(e: LpPdEffect) -> Effect {
    Effect::LaneLpPd(e)
}

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

/// "target permanent you control"
const YOUR_PERMANENT: Filter = Filter {
    players: false,
    any_permanent: true,
    controller: Controller::You,
    ..Filter::ANY
};

/// "target permanent"
const PERMANENT: Filter = Filter {
    players: false,
    any_permanent: true,
    ..Filter::ANY
};

const LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    ..Filter::ANY
};

const ARTIFACT_ONLY: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    artifacts: true,
    ..Filter::ANY
};

const ENCHANTMENT_ONLY: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

fn give(player: u8, perm: u8) -> Effect {
    lane(LpPdEffect::GiveControl { player, perm })
}

fn exchange(a: u8, b: u8) -> Effect {
    lane(LpPdEffect::Exchange { a, b })
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- giving permanents away ----
        "Donate" => s(&[
                "Target player gains control of target permanent you control.",
            ], |d, _| {
            d.spell = Some(Ability::new(vec![Filter::PLAYER, YOUR_PERMANENT], vec![give(0, 1)]));
        }),
        "Harmless Offering" => s(&[
                "Target opponent gains control of target permanent you control.",
            ], |d, _| {
            d.spell = Some(Ability::new(vec![OPPONENT, YOUR_PERMANENT], vec![give(0, 1)]));
        }),
        "Wrong Turn" => s(&[
                "Target opponent gains control of target creature.",
            ], |d, _| {
            d.spell = Some(Ability::new(vec![OPPONENT, CREATURE], vec![give(0, 1)]));
        }),
        "Bazaar Trader" => s(&[
                "{T}: Target player gains control of target artifact, creature, or land you control.",
            ], |d, _| {
            let yours = Filter {
                players: false,
                planeswalkers: false,
                artifacts: true,
                lands: true,
                controller: Controller::You,
                ..Filter::ANY
            };
            activated(d, "", true, vec![Filter::PLAYER, yours], vec![give(0, 1)]);
        }),
        "Zedruu the Greathearted" => s(&[
                "At the beginning of your upkeep, you gain X life and draw X cards, where X is the number of permanents you own that your opponents control.",
                "{U}{R}{W}: Target opponent gains control of target permanent you control.",
            ], |d, _| {
            let upkeep = When::Upkeep { your_turn_only: true };
            on(d, upkeep, vec![], vec![lane(LpPdEffect::GainAndDrawPerOwnedOpponentsControl)]);
            activated(d, "{U}{R}{W}", false, vec![OPPONENT, YOUR_PERMANENT], vec![give(0, 1)]);
        }),
        "Stiltzkin, Moogle Merchant" => s(&[
                "{2}, {T}: Target opponent gains control of another target permanent you control. If they do, you draw a card.",
            ], |d, _| {
            let another = Filter { other: true, ..YOUR_PERMANENT };
            let e = lane(LpPdEffect::GiveControlThenDraw { player: 0, perm: 1, n: 1 });
            activated(d, "{2}", true, vec![OPPONENT, another], vec![e]);
        }),
        "Yes Man, Personal Securitron" => s(&[
                "{T}: Target opponent gains control of Yes Man. When they do, you draw two cards and put a quest counter on Yes Man. Activate only during your turn.",
                "Wild Card — When Yes Man leaves the battlefield, its owner creates a tapped 1/1 white Soldier creature token for each quest counter on it.",
            ], |d, t| {
            let n = activated(d, "", true, vec![OPPONENT], vec![lane(LpPdEffect::GiveSourceDrawTwoQuest(0))]);
            d.activated[n].your_turn_only = true;
            let tokens = lane(LpPdEffect::OwnerTappedTokensPerQuest { def: t.soldier });
            on(d, When::LeavesBattlefield, vec![], vec![tokens]);
        }),
        "Pumpkin Bombs" => s(&[
                "{T}, Discard two cards: Draw three cards, then put a fuse counter on this artifact. It deals damage equal to the number of fuse counters on it to target opponent. They gain control of this artifact.",
            ], |d, _| {
            let e = lane(LpPdEffect::FuseCounterDamageThenGive(0));
            let n = activated(d, "", true, vec![OPPONENT], vec![draw(3), e]);
            d.activated[n].discard_cards = 2;
        }),
        "Jinxed Choker" => s(&[
                "At the beginning of your end step, target opponent gains control of this artifact and puts a charge counter on it.",
                "At the beginning of your upkeep, this artifact deals damage to you equal to the number of charge counters on it.",
                "{3}: Put a charge counter on this artifact or remove one from it.",
            ], |d, _| {
            let end = When::EndStep { your_turn_only: true };
            on(d, end, vec![OPPONENT], vec![lane(LpPdEffect::SourceToTargetWithCounter(0))]);
            let upkeep = When::Upkeep { your_turn_only: true };
            on(d, upkeep, vec![], vec![lane(LpPdEffect::DamageYouPerCounter)]);
            // "Put a charge counter on this artifact or remove one from it": one ability per choice.
            activated(d, "{3}", false, vec![], vec![Effect::KindCounterSelf(1)]);
            activated(d, "{3}", false, vec![], vec![lane(LpPdEffect::RemoveCounter)]);
        }),
        "Bucknard's Everfull Purse" => s(&[
                "{1}, {T}: Roll a d4 and create a number of Treasure tokens equal to the result. The player to your right gains control of this artifact.",
            ], |d, t| {
            let roll = Effect::Subsystem(SubsystemEffect::RollDieCreateTokens { sides: 4, def: t.treasure });
            activated(d, "{1}", true, vec![], vec![roll, lane(LpPdEffect::SourceToPlayerOnRight)]);
        }),
        "Hithlain Rope" => s(&[
                "This artifact can't be sacrificed.",
                "{1}, {T}: Search your library for a basic land card, put it onto the battlefield tapped, then shuffle. The player to your right gains control of this artifact.",
                "{2}, {T}: Draw a card. The player to your right gains control of this artifact.",
            ], |d, _| {
            d.lp_pd.cant_be_sacrificed = true;
            let right = lane(LpPdEffect::SourceToPlayerOnRight);
            let land = search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true });
            activated(d, "{1}", true, vec![], vec![land, right]);
            activated(d, "{2}", true, vec![], vec![draw(1), right]);
        }),
        "Pendant of Prosperity" => s(&[
                "This artifact enters under the control of an opponent of your choice.",
                "{2}, {T}: Draw a card, then you may put a land card from your hand onto the battlefield. This artifact's owner draws a card, then that player may put a land card from their hand onto the battlefield.",
            ], |d, _| {
            d.lp_pd.enters_under_chosen_opponent = true;
            let owner = lane(LpPdEffect::OwnerDrawsMayPutLand);
            activated(d, "{2}", true, vec![], vec![draw(1), Effect::MayPutLandFromHand, owner]);
        }),
        "Contested War Zone" => s(&[
                "Whenever a creature deals combat damage to you, that creature's controller gains control of this land.",
                "{T}: Add {C}.",
                "{1}, {T}: Attacking creatures get +1/+0 until end of turn.",
            ], |d, _| {
            d.mana = Some(ManaSource {
                colorless: true,
                ..ManaSource::default()
            });
            let that = Filter { triggering: true, ..CREATURE };
            let to = lane(LpPdEffect::SourceToControllerOf(0));
            on(d, When::CreatureDealsCombatDamageToYou, vec![that], vec![to]);
            activated(d, "{1}", true, vec![], vec![lane(LpPdEffect::PumpAllAttackers(1))]);
        }),
        // ---- exchanges ----
        "Vedalken Plotter" => s(&[
                "When this creature enters, exchange control of target land you control and target land an opponent controls.",
            ], |d, _| {
            let mine = LAND.controlled_by(Controller::You);
            let theirs = LAND.controlled_by(Controller::Opponent);
            on(d, When::Enters, vec![mine, theirs], vec![exchange(0, 1)]);
        }),
        "Role Reversal" => s(&[
                "Exchange control of two target permanents that share a permanent type.",
            ], |d, _| {
            let first = Filter { lp_pd_pair: 0x11, ..PERMANENT };
            let second = Filter { lp_pd_pair: 0x01, ..PERMANENT };
            d.spell = Some(Ability::new(vec![first, second], vec![exchange(0, 1)]));
        }),
        "Legerdemain" => s(&[
                "Exchange control of target artifact or creature and another target permanent that shares one of those types with it.",
            ], |d, _| {
            let first = Filter {
                players: false,
                planeswalkers: false,
                artifacts: true,
                lp_pd_pair: 0x12,
                ..Filter::ANY
            };
            let second = Filter { lp_pd_pair: 0x02, ..PERMANENT };
            d.spell = Some(Ability::new(vec![first, second], vec![exchange(0, 1)]));
        }),
        "Modify Memory" => s(&[
                "Exchange control of two target creatures controlled by different players. If you control neither creature, draw three cards.",
            ], |d, _| {
            let first = Filter { lp_pd_pair: 0x13, ..CREATURE };
            let second = Filter { lp_pd_pair: 0x03, ..CREATURE };
            let e = lane(LpPdEffect::ExchangeDrawIfNeither { a: 0, b: 1, n: 3 });
            d.spell = Some(Ability::new(vec![first, second], vec![e]));
        }),
        "Shifting Grift" => s(&[
                "Spree",
                "+ {2} — Exchange control of two target creatures.",
                "+ {1} — Exchange control of two target artifacts.",
                "+ {1} — Exchange control of two target enchantments.",
            ], |d, _| {
            // Spree: one mode for each combination of the + modes, each with their total cost.
            let (c, a, e) = (CREATURE, ARTIFACT_ONLY, ENCHANTMENT_ONLY);
            let cost = |c: &str| ManaCost::parse(c).expect("cost");
            d.modes = vec![
                Ability::new(vec![c, c], vec![exchange(0, 1)]),
                Ability::new(vec![a, a], vec![exchange(0, 1)]),
                Ability::new(vec![e, e], vec![exchange(0, 1)]),
                Ability::new(vec![c, c, a, a], vec![exchange(0, 1), exchange(2, 3)]),
                Ability::new(vec![c, c, e, e], vec![exchange(0, 1), exchange(2, 3)]),
                Ability::new(vec![a, a, e, e], vec![exchange(0, 1), exchange(2, 3)]),
                Ability::new(vec![c, c, a, a, e, e], vec![exchange(0, 1), exchange(2, 3), exchange(4, 5)]),
            ];
            d.mode_costs = ["{2}{U}{U}", "{1}{U}{U}", "{1}{U}{U}", "{3}{U}{U}", "{3}{U}{U}", "{2}{U}{U}", "{4}{U}{U}"]
                .map(cost)
                .to_vec();
        }),
        "Reins of Power" => s(&[
                "Untap all creatures you control and all creatures target opponent controls. You and that opponent each gain control of all creatures the other controls until end of turn. Those creatures gain haste until end of turn.",
            ], |d, _| {
            d.spell = Some(Ability::new(vec![OPPONENT], vec![lane(LpPdEffect::SwapCreaturesUntilEot(0))]));
        }),
        // ---- the rest of the deck ----
        "Aggressive Mining" => s(&[
                "You can't play lands.",
                "Sacrifice a land: Draw two cards. Activate only once each turn.",
            ], |d, _| {
            d.lp_pd.cant_play_lands = true;
            let n = activated(d, "", false, vec![], vec![draw(2)]);
            d.activated[n].sacrifice_land = true;
            d.activated[n].once_each_turn = true;
        }),
        "Nine Lives" => s(&[
                "If a source would deal damage to you, prevent that damage and put an incarnation counter on this enchantment.",
                "When there are nine or more incarnation counters on this enchantment, exile it.",
                "When this enchantment leaves the battlefield, you lose the game.",
            ], |d, _| {
            d.lp_pd.prevents_damage_to_you_counting = true;
            on(d, When::LeavesBattlefield, vec![], vec![lane(LpPdEffect::YouLoseTheGame)]);
        }),
        "Grid Monitor" => s(&[
                "You can't cast creature spells.",
            ], |d, _| d.lp_pd.cant_cast_creature_spells = true),
        "Godhead of Awe" => s(&[
                "Other creatures have base power and toughness 1/1.",
            ], |d, _| d.lp_pd.other_creatures_base_one_one = true),
        "Illusions of Grandeur" => s(&[
                "Cumulative upkeep {2}",
                "When this enchantment enters, you gain 20 life.",
                "When this enchantment leaves the battlefield, you lose 20 life.",
            ], |d, _| {
            on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::CumulativeUpkeep(2)]);
            on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 20 }]);
            on(d, When::LeavesBattlefield, vec![], vec![Effect::LoseLife { who: Who::You, n: 20 }]);
        }),
        "Rust Elemental" => s(&[
                "At the beginning of your upkeep, sacrifice another artifact. If you can't, tap this creature and you lose 4 life.",
            ], |d, _| {
            d.lp_pd.sacrifice_another_is_artifact = true;
            let e = lane(LpPdEffect::SacrificeAnotherArtifactElseTapLose(4));
            on(d, When::Upkeep { your_turn_only: true }, vec![], vec![e]);
        }),
        "Tataru Taru" => s(&[
                "When Tataru Taru enters, you draw a card and target opponent may draw a card.",
                "Scions' Secretary — Whenever an opponent draws a card, if it isn't that player's turn, create a tapped Treasure token. This ability triggers only once each turn.",
            ], |d, t| {
            let theirs = Effect::Draw { who: Who::TargetPlayer(0), n: 1 };
            on(d, When::Enters, vec![OPPONENT], vec![draw(1), lane(LpPdEffect::TargetMay(0)), theirs]);
            d.lp_pd.opponent_draws_off_turn_once = true;
            on(d, When::OpponentDraws, vec![], vec![lane(LpPdEffect::CreateTapped { def: t.treasure })]);
        }),
        "Taunt from the Rampart" => s(&[
                "Goad all creatures your opponents control. Until your next turn, those creatures can't block.",
            ], |d, _| {
            d.spell = Some(Ability::new(vec![], vec![lane(LpPdEffect::GoadOpponentsCreaturesCantBlock)]));
        }),
        "Valley Floodcaller" => s(&[
                "You may cast noncreature spells as though they had flash.",
                "Whenever you cast a noncreature spell, Birds, Frogs, Otters, and Rats you control get +1/+1 until end of turn. Untap them.",
            ], |d, _| {
            d.lp_pd.noncreature_flash = true;
            let pump = lane(LpPdEffect::PumpUntapYourSubtypes(&["Bird", "Frog", "Otter", "Rat"]));
            on(d, When::YouCastNoncreature, vec![], vec![pump]);
        }),
        "Soulless Jailer" => s(&[
                "Permanent cards in graveyards can't enter the battlefield.",
                "Players can't cast noncreature spells from graveyards or exile.",
            ], |d, _| d.lp_pd.jailer = true),
        "Pramikon, Sky Rampart" => s(&[
                "As Pramikon enters, choose left or right.",
                "Each player may attack only the nearest opponent in the chosen direction and planeswalkers controlled by that opponent.",
            ], |d, _| {
            // Mode 0 left (the next player in turn order), 1 right.
            d.enter_modes = true;
            d.lp_pd.as_enters_any_way = true; // CR 614.12: however it enters
            d.lp_pd.attack_nearest_only = true;
        }),
        "The Second Doctor" => s(&[
                "Players have no maximum hand size.",
                "How Civil of You \u{2014} At the beginning of your end step, each player may draw a card. Each opponent who does can't attack you or permanents you control during their next turn.",
            ], |d, _| {
            d.lp_pd.players_no_max_hand_size = true;
            let ask = (0..=bolt_core::game::MAX_SEATS as u8).map(|k| lane(LpPdEffect::DoctorMayDraw(k))).collect();
            on(d, When::EndStep { your_turn_only: true }, vec![], ask);
        }),
        "Sokrates, Athenian Teacher" => s(&[
                "Sokrates has hexproof as long as it's untapped.",
                "Sokratic Dialogue \u{2014} {T}: Until end of turn, target creature gains \"If this creature would deal combat damage to a player, prevent that damage. This creature's controller and that player each draw half that many cards, rounded down.\"",
            ], |d, _| {
            d.lp_pd.hexproof_while_untapped = true;
            activated(d, "", true, vec![CREATURE], vec![lane(LpPdEffect::SokraticDialogue(0))]);
        }),
        "Khârn the Betrayer" => s(&[
                "Berzerker \u{2014} Khârn the Betrayer attacks or blocks each combat if able.",
                "Sigil of Corruption \u{2014} When you lose control of Khârn the Betrayer, draw two cards.",
                "The Betrayer \u{2014} If damage would be dealt to Khârn the Betrayer, prevent that damage and an opponent of your choice gains control of it.",
            ], |d, _| {
            d.must_attack = true;
            d.lp_pd.betrayer = true;
            // "When you lose control of [this]": put on the stack by `Game::lppd_betrayer_watch`.
            on(d, When::Never, vec![], vec![draw(2)]);
        }),
        "Cultural Exchange" => s(&[
                "Choose any number of creatures target player controls. Choose the same number of creatures another target player controls. Those players exchange control of those creatures.",
            ], |d, _| {
            // Two different target players (lane PD's per-player slots), then the choices.
            let player = Filter { lp_pd_slot: bolt_core::LpPdSlot::Each, ..Filter::PLAYER };
            d.spell = Some(Ability::new(vec![player, player], vec![lane(LpPdEffect::CulturalExchange)]));
        }),
        "Confusion in the Ranks" => s(&[
                "Whenever an artifact, creature, or enchantment enters, its controller chooses target permanent another player controls that shares a card type with it. Exchange control of those permanents.",
            ], |d, _| {
            // Put on the stack by the engine for every such permanent entering (lp_pd.rs), with the
            // entering permanent in slot 0; its controller chooses slot 1.
            d.lp_pd.confusion_in_the_ranks = true;
            let it = Filter { triggering: true, ..PERMANENT };
            let theirs = Filter { lp_pd_pair: 0x05, ..PERMANENT };
            on(d, When::Never, vec![it, theirs], vec![exchange(0, 1)]);
        }),
        "Conjured Currency" => s(&[
                "At the beginning of your upkeep, you may exchange control of this enchantment and target permanent you neither own nor control.",
            ], |d, _| {
            let not_mine = Filter { lp_pd_check: bolt_core::LpPdCheck::NeitherOwnNorControl, ..PERMANENT };
            on(d, When::Upkeep { your_turn_only: true }, vec![not_mine], vec![lane(LpPdEffect::ExchangeSourceWith(0))]);
            d.triggers.last_mut().expect("just added").ability.optional = true;
        }),
        "Puca's Mischief" => s(&[
                "At the beginning of your upkeep, you may exchange control of target nonland permanent you control and target nonland permanent an opponent controls with equal or lesser mana value.",
            ], |d, _| {
            let nonland = Filter { players: false, creatures: false, planeswalkers: false, nonland_permanents: true, ..Filter::ANY };
            let mine = Filter { controller: Controller::You, lp_pd_pair: 0x14, ..nonland };
            let theirs = Filter { controller: Controller::Opponent, lp_pd_pair: 0x04, ..nonland };
            on(d, When::Upkeep { your_turn_only: true }, vec![mine, theirs], vec![exchange(0, 1)]);
            d.triggers.last_mut().expect("just added").ability.optional = true;
        }),
        "Path of the Animist" => s(&[
                "Search your library for up to two basic land cards, put them onto the battlefield tapped, then shuffle.",
                "Will of the Planeswalkers — Starting with you, each player votes for planeswalk or chaos. If planeswalk gets more votes, planeswalk. If chaos gets more votes or the vote is tied, chaos ensues.",
            ], |d, _| {
            // Outside a Planechase game (CR 901) there is no planar deck to planeswalk with and no
            // plane for chaos to affect: the vote changes nothing, so it is not asked.
            let two = Effect::Search { what: SearchFor::BasicLand, to: SearchTo::Battlefield { tapped: true }, n: 2, kicked_n: None };
            spell(d, vec![], vec![two]);
        }),
        _ => None,
    }
}

/// Every card this module scripts (one lane per card: `scripts::tests`).
pub const PG_LP_PD_SCRIPTED: &[&str] = &[
    "Donate",
    "Harmless Offering",
    "Wrong Turn",
    "Bazaar Trader",
    "Zedruu the Greathearted",
    "Stiltzkin, Moogle Merchant",
    "Yes Man, Personal Securitron",
    "Jinxed Choker",
    "Bucknard's Everfull Purse",
    "Hithlain Rope",
    "Pendant of Prosperity",
    "Contested War Zone",
    "Vedalken Plotter",
    "Role Reversal",
    "Legerdemain",
    "Modify Memory",
    "Shifting Grift",
    "Reins of Power",
    "Aggressive Mining",
    "Grid Monitor",
    "Godhead of Awe",
    "Illusions of Grandeur",
    "Rust Elemental",
    "Tataru Taru",
    "Taunt from the Rampart",
    "Valley Floodcaller",
    "Nine Lives",
    "Pumpkin Bombs",
    "Soulless Jailer",
    "Pramikon, Sky Rampart",
    "The Second Doctor",
    "Sokrates, Athenian Teacher",
    "Khârn the Betrayer",
    "Cultural Exchange",
    "Confusion in the Ranks",
    "Conjured Currency",
    "Puca's Mischief",
    "Path of the Animist",
];
