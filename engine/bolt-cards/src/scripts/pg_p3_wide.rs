//! Lane PB: the wide sweep (f3, 2026-12-08): in-pool cards missing from the most NL decks. Engine
//! pieces in game/lp_pb.rs; tests in tests/pg_p3_wide.rs (2 and 4 seats).
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPbEffect;

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

fn lane(e: LpPbEffect) -> Effect {
    Effect::LaneLpPb(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Aminatou, the Fateshifter" => s(
            &[
                "+1: Draw a card, then put a card from your hand on top of your library.",
                "−1: Exile another target permanent you own, then return it to the battlefield under your control.",
                "−6: Choose left or right. Each player gains control of all nonland permanents other than Aminatou controlled by the next player in the chosen direction.",
                "Aminatou, the Fateshifter can be your commander.",
            ],
            |d, _| {
                // "can be your commander": a deckbuilding permission; the engine takes any commander.
                let draw_back = Effect::DrawThenPutBack { draw: 1, back: 1 };
                loyalty(d, 1, Ability::new(vec![], vec![draw_back]));
                let yours = Filter {
                    owned_by_you: true,
                    other: true,
                    ..PERMANENT
                };
                loyalty(d, -1, Ability::new(vec![yours], vec![Effect::BlinkSlot(0)]));
                // CR 613.1b: control changes; game/lp_pb.rs `lppb_rotate`.
                loyalty(d, -6, Ability::new(vec![], vec![lane(LpPbEffect::AminatouRotate)]));
            },
        ),
        "Rest in Peace" => s(
            &[
                "When this enchantment enters, exile all graveyards.",
                "If a card or token would be put into a graveyard from anywhere, exile it instead.",
            ],
            |d, _| {
                let all = vec![
                    Effect::ExileGraveyard { who: Who::You },
                    Effect::ExileGraveyard {
                        who: Who::EachOpponent,
                    },
                ];
                on(d, When::Enters, vec![], all);
                d.lp_pb.all_graveyard_exiled = true;
            },
        ),
        "Leyline of the Void" => s(
            &[
                "If this card is in your opening hand, you may begin the game with it on the battlefield.",
                "If a card would be put into an opponent's graveyard from anywhere, exile it instead.",
            ],
            |d, _| {
                d.leyline = true;
                d.lp_pb.opponents_cards_exiled = true;
            },
        ),
        "Rule of Law" => s(
            &["Each player can't cast more than one spell each turn."],
            |d, _| {
                d.lp_pb.one_spell_each_turn = true;
            },
        ),
        "Archon of Emeria" => s(
            &[
                "Each player can't cast more than one spell each turn.",
                "Nonbasic lands your opponents control enter tapped.",
            ],
            |d, _| {
                d.lp_pb.one_spell_each_turn = true;
                d.lp_pb.opponents_nonbasics_enter_tapped = true;
            },
        ),
        "Deafening Silence" => s(
            &["Each player can't cast more than one noncreature spell each turn."],
            |d, _| {
                d.lp_pb.one_noncreature_spell_each_turn = true;
            },
        ),
        "Monumental Henge" => s(
            &[
                "This land enters tapped unless you control a Plains.",
                "{T}: Add {W}.",
                "{2}{W}{W}, {T}: Look at the top five cards of your library. You may reveal a historic card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                d.enters_tapped_unless = Some(["Plains", "Plains"]);
                d.mana = Some(ManaSource::of(&[Color::White]));
                let look = Effect::LookAtTop { n: 5, pick: Pick::LpPbHistoric, chosen_to: LookTo::Hand, rest_to: LookRest::BottomRandom };
                activated(d, "{2}{W}{W}", true, vec![], vec![look]);
            },
        ),
        "Fire Nation Palace" => s(
            &[
                "This land enters tapped unless you control a basic land.",
                "{T}: Add {R}.",
                "{1}{R}, {T}: Target creature you control gains firebending 4 until end of turn.",
            ],
            |d, _| {
                d.enters_tapped_unless_basics = 1;
                d.mana = Some(ManaSource::of(&[Color::Red]));
                // Trigger 0: firebending 4, "Whenever it attacks, add {R}{R}{R}{R}" (the mana empties
                // with the pool, as Ozai's firebending does).
                on(d, When::LpPbGrantedOnly, vec![], vec![Effect::AddMana { color: Color::Red, n: 4 }]);
                activated(d, "{1}{R}", true, vec![YOUR_CREATURE], vec![Effect::GrantAttackTrigger { slot: 0, trigger: 0 }]);
            },
        ),
        "Grafdigger's Cage" => s(
            &[
                "Creature cards in graveyards and libraries can't enter the battlefield.",
                "Players can't cast spells from graveyards or libraries.",
            ],
            |d, _| d.lp_pb.graveyard_library_cage = true,
        ),
        "Rundvelt Hordemaster" => s(
            &[
                "Other Goblins you control get +1/+1.",
                "Whenever this creature or another Goblin you control dies, exile the top card of your library. If it's a Goblin creature card, you may cast that card until the end of your next turn.",
            ],
            |d, _| {
                lord(d, "Goblin");
                let exile = lane(LpPbEffect::ExileTopPlayableUntilYourNextTurn { creature_subtype: Some("Goblin") });
                on(d, When::ThisOrAnotherYouControlDiesWithSubtype("Goblin"), vec![], vec![exile]);
            },
        ),
        "Scouring Swarm" => s(
            &[
                "Whenever you sacrifice a land, create a tapped token that's a copy of this creature if seven or more land cards are in your graveyard. Otherwise, create a tapped 1/1 black Insect creature token with flying.",
            ],
            |d, t| {
                on(d, When::YouSacrificeLand, vec![], vec![lane(LpPbEffect::SwarmToken { insect: t.grown_or("insect_1_1_black_flying", t.insect) })]);
            },
        ),
        "Elrond, Moon-Reader" => s(
            &[
                "Whenever you activate an ability of a creature, draw a card. This ability triggers only once each turn.",
                "{5}{U}{U}: Exile up to two other target nonland permanents you control. Return those cards to the battlefield under their owner's control at the beginning of the next end step.",
            ],
            |d, _| {
                d.lp_pb.on_creature_ability = true;
                on(d, When::LpPbCreatureAbilityActivated, vec![], vec![draw(1)]);
                let other = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    nonland_permanents: true,
                    other: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                let n = activated(d, "{5}{U}{U}", false, vec![other, other], vec![Effect::Flicker(0), Effect::Flicker(1)]);
                d.activated[n].ability.min_targets = Some(0);
            },
        ),
        "The Soul Stone" => s(
            &[
                "{T}: Add {B}.",
                "{6}{B}, {T}, Exile a creature you control: Harness The Soul Stone.",
                "∞ — At the beginning of your upkeep, return target creature card from your graveyard to the battlefield.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Black]));
                let n = activated(d, "{6}{B}", true, vec![], vec![lane(LpPbEffect::Harness)]);
                d.activated[n].exile_creature_you_control = true;
                let mut ability = Ability::new(vec![graveyard_cards(true, Controller::You)], vec![Effect::Reanimate(0)]);
                ability.condition = Some(Condition::LpPbHarnessed);
                d.triggers.push(Trigger { when: When::Upkeep { your_turn_only: true }, ability });
            },
        ),
        "The Great Goblin" => s(
            &[
                "Whenever you put one or more counters on a Goblin, Orc, or Army you control, The Great Goblin deals 2 damage to target opponent.",
                "Whenever another Goblin, Orc, or Army you control dies, exile the top card of your library. You may play it until the end of your next turn.",
            ],
            |d, _| {
                const KINDS: &[&str] = &["Goblin", "Orc", "Army"];
                d.lp_pb.counters_on_subtypes = Some(KINDS);
                d.lp_pb.another_dies_subtypes = Some(KINDS);
                on(d, When::LpPbCountersOnSubtype, vec![Filter::PLAYER.controlled_by(Controller::Opponent)], vec![damage(2, Recipient::Target(0))]);
                let exile = lane(LpPbEffect::ExileTopPlayableUntilYourNextTurn { creature_subtype: None });
                on(d, When::LpPbAnotherSubtypeDies, vec![], vec![exile]);
            },
        ),
        "Ultron, Artificial Malevolence" => s(
            &["Whenever another nontoken artifact you control enters, you may pay {2}. If you do, create a token that's a copy of it. If the token isn't a creature, it becomes a 2/2 Robot Villain creature in addition to its other types."],
            |d, _| {
                d.lp_pb.on_nontoken_artifact = true;
                let pay = Effect::MayPay(ManaCost::parse("{2}").expect("cost"));
                on(d, When::LpPbAnotherNontokenArtifactEnters, vec![], vec![pay, lane(LpPbEffect::TokenCopyOfExtraRobot)]);
            },
        ),
        "Saheeli, Sublime Artificer" => s(
            &[
                "Whenever you cast a noncreature spell, create a 1/1 colorless Servo artifact creature token.",
                "−2: Target artifact you control becomes a copy of another target artifact or creature you control until end of turn, except it's an artifact in addition to its other types.",
            ],
            |d, t| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::CreateToken { who: Who::You, def: t.servo, n: 1 }]);
                let art = Filter { players: false, creatures: false, planeswalkers: false, artifacts: true, controller: Controller::You, ..Filter::ANY };
                let art_or_creature = Filter { players: false, planeswalkers: false, artifacts: true, controller: Controller::You, ..Filter::ANY };
                let copy = lane(LpPbEffect::SlotBecomesCopyEot { to: 0, of: 1, artifact: true, nonlegendary: false });
                loyalty(d, -2, Ability::new(vec![art, art_or_creature], vec![copy]));
            },
        ),
        "Shuri, Wakandan Inventor" => s(
            &[
                "Artifact spells you cast cost {1} less to cast.",
                "{1}, {T}: Target artifact you control becomes a copy of a second target artifact you control until end of turn, except it isn't legendary. Activate only as a sorcery.",
            ],
            |d, _| {
                d.lp_gu.artifact_spell_discount = 1;
                let art = Filter { players: false, creatures: false, planeswalkers: false, artifacts: true, controller: Controller::You, ..Filter::ANY };
                let copy = lane(LpPbEffect::SlotBecomesCopyEot { to: 0, of: 1, artifact: false, nonlegendary: true });
                let n = activated(d, "{1}", true, vec![art, art], vec![copy]);
                d.activated[n].sorcery = true;
            },
        ),
        "Aven Mindcensor" => s(
            &["If an opponent would search a library, that player searches the top four cards of that library instead."],
            |d, _| d.lp_pb.opponents_search_top_four = true,
        ),
        "Chameleon, Master of Disguise" => s(
            &[
                "You may have Chameleon enter as a copy of a creature you control, except his name is Chameleon, Master of Disguise.",
                "Mayhem {2}{U}",
            ],
            |d, _| {
                d.enter_as_copy = true;
                d.copy_only_yours = true;
                d.lp_pb.copy_keeps_name_only = true;
                d.lp_pb.mayhem = ManaCost::parse("{2}{U}");
            },
        ),
        "Grenzo, Havoc Raiser" => s(
            &[
                "Whenever a creature you control deals combat damage to a player, choose one —",
                "• Goad target creature that player controls.",
                "• Exile the top card of that player's library. Until end of turn, you may cast that card and you may spend mana as though it were mana of any color to cast that spell.",
            ],
            |d, _| {
                d.lp_pb.on_creature_hits_player = true;
                let theirs = Filter { mppb_about_player: true, ..Filter::CREATURE.controlled_by(Controller::Opponent) };
                let goad = Ability::new(vec![theirs], vec![Effect::Goad(0)]);
                let exile = Ability::new(vec![], vec![lane(LpPbEffect::ExileThatPlayersTopCastThisTurnAnyColor)]);
                let mut ability = Ability::new(vec![], vec![]);
                ability.modes = vec![goad, exile];
                d.triggers.push(Trigger { when: When::LpPbYourCreatureHitsPlayer, ability });
            },
        ),
        _ => None,
    }
}

pub const PG_P3_WIDE_SCRIPTED: &[&str] = &[
    "Rest in Peace",
    "Leyline of the Void",
    "Rule of Law",
    "Archon of Emeria",
    "Deafening Silence",
    "Aminatou, the Fateshifter",
];
