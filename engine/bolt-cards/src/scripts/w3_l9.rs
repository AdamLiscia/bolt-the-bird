//! Cards push 3, lane L9: NL league-deck and precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_l9.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::GrowPcEffect;

const RW: [bool; 5] = [true, false, false, true, false];

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Solphim's discard-two cost.
        "Zombie Infestation" => s(&["Discard two cards: Create a 2/2 black Zombie creature token."], |d, t| {
            let zombie = Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 };
            let n = activated(d, "", false, vec![], vec![zombie]);
            d.activated[n].discard_cards = 2;
        }),
        // As Carrion Feeder's second ability.
        "Scarland Thrinax" => s(&["Sacrifice a creature: Put a +1/+1 counter on this creature."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
            d.activated[n].sacrifice_creature = true;
        }),
        // As Needle Spires, plus an attack trigger (it can attack only while animated).
        "Restless Bivouac" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {R} or {W}.",
                "{1}{R}{W}: This land becomes a 2/2 red and white Ox creature until end of turn. It's still a land.",
                "Whenever this land attacks, put a +1/+1 counter on target creature you control.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Red, Color::White]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 2,
                    toughness: 2,
                    subtypes: &["Ox"],
                    keywords: Keywords::NONE,
                    colors: Some(RW),
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{1}{R}{W}", false, vec![], vec![animate]);
                on(d, When::Attacks, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        // As Night Market, without the cycling.
        "Mirage Mesa" => s(
            &["This land enters tapped. As it enters, choose a color.", "{T}: Add one mana of the chosen color."],
            |d, _| {
                d.enters_tapped = true;
                d.choose_color = true;
                d.lp_pd.as_enters_any_way = true; // CR 614.12: however it enters
                d.mana_of_chosen_color = true;
            },
        ),
        // The player slot first, so "up to one" creature is the slot that may stay empty.
        "Necron Deathmark" => s(
            &["Synaptic Disintegrator — When this creature enters, destroy up to one target creature and target player mills three cards."],
            |d, _| {
                let mut a = Ability::new(
                    vec![Filter::PLAYER, CREATURE],
                    vec![Effect::Destroy(1), Effect::Mill { who: Who::TargetPlayer(0), n: 3 }],
                );
                a.min_targets = Some(1);
                d.triggers.push(Trigger { when: When::Enters, ability: a });
            },
        ),
        // As Moseo's infusion, with one required target and no life-gained condition.
        "Celestine, the Living Saint" => s(
            &["Healing Tears — At the beginning of your end step, return target creature card with mana value X or less from your graveyard to the battlefield, where X is the amount of life you gained this turn."],
            |d, _| {
                d.gr_pc.target_mv_at_most_life_gained = true;
                let a = Ability::new(
                    vec![graveyard_cards(true, Controller::You)],
                    vec![Effect::GrowPc(GrowPcEffect::ReanimateMvAtMostLifeGained(0))],
                );
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: true }, ability: a });
            },
        ),
        // Quarrel's bite and Silverback Elder's destroy, each with Ephemerate's rebound.
        "It's Clobberin' Time!" => s(
            &[
                "Choose one —",
                "• Target creature you control deals damage equal to its power to target creature an opponent controls.",
                "• Destroy target artifact or enchantment.",
                "Rebound",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::Bite { from: 0, to: 1 }, Effect::Rebound]),
                        Ability::new(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0), Effect::Rebound]),
                    ],
                );
            },
        ),
        // Topiary Stomper's fetch; Felothar's "When you do". Without a land there's nothing to
        // return, so the attack trigger asks only while you control one.
        "Sutina, Speaker of the Tajuru" => s(
            &[
                "When Sutina enters, search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
                "Whenever Sutina attacks, you may return a land you control to its owner's hand. When you do, put a +1/+1 counter on target creature.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]);
                let mut a = Ability::new(vec![], vec![Effect::ReturnLandYouControl, Effect::Reflexive(2)]).optional();
                a.condition = Some(Condition::ControlLandsAtLeast(1));
                d.triggers.push(Trigger { when: When::Attacks, ability: a });
                on(d, When::Never, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        // Offspring as Agate Instigator. "Your choice" as the trigger's two modes (Silverback
        // Elder's on_modal), chosen as it goes on the stack.
        "Manifold Mouse" => s(
            &[
                "Offspring {2}",
                "At the beginning of combat on your turn, target Mouse you control gains your choice of double strike or trample until end of turn.",
            ],
            |d, _| {
                d.offspring = ManaCost::parse("{2}");
                let mouse = Filter { subtype: Some("Mouse"), ..YOUR_CREATURE };
                on_modal(
                    d,
                    When::BeginCombatYourTurn,
                    None,
                    vec![
                        Ability::new(vec![mouse], vec![Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE }]),
                        Ability::new(vec![mouse], vec![Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }]),
                    ],
                );
            },
        ),
        // Energy as Nissa; energy costs as Demon of Dark Schemes; crew as Skysovereign.
        "Bespoke Battlewagon" => s(
            &[
                "{T}: You get {E}{E} .",
                "{T}, Pay {E}{E}: Tap target creature.",
                "{T}, Pay {E}{E}{E}: Draw a card.",
                "Pay {E}{E}{E}{E}: This Vehicle becomes an artifact creature until end of turn.",
                "Crew 4",
            ],
            |d, _| {
                activated(d, "", true, vec![], vec![Effect::Energy(2)]);
                let n = activated(d, "", true, vec![CREATURE], vec![Effect::Tap(0)]);
                d.activated[n].lppa_energy = 2;
                let n = activated(d, "", true, vec![], vec![draw(1)]);
                d.activated[n].lppa_energy = 3;
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].lppa_energy = 4;
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 4;
            },
        ),
        // Gandalf the Grey's spell filter, any controller's copy (See Double) twice; Orthion's
        // hasty copies.
        "Venser, Fervent Forger" => s(
            &[
                "When Venser enters, choose one —",
                "• Copy target instant or sorcery spell an opponent controls twice. You may choose new targets for the copies.",
                "• Create two tokens that are copies of target permanent an opponent controls. They gain haste. At the beginning of the next end step, sacrifice them.",
            ],
            |d, _| {
                let theirs = Filter { controller: Controller::Opponent, spell_instant_or_sorcery: true, ..SPELL };
                let permanent =
                    Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, controller: Controller::Opponent, ..Filter::ANY };
                on_modal(
                    d,
                    When::Enters,
                    None,
                    vec![
                        Ability::new(vec![theirs], vec![Effect::CopyTargetSpell(0), Effect::CopyTargetSpell(0)]),
                        Ability::new(vec![permanent], vec![Effect::CopiesHasteSacrifice { slot: 0, n: 2 }]),
                    ],
                );
            },
        ),
        _ => None,
    }
}

pub const W3_L9_SCRIPTED: &[&str] = &[
    "Zombie Infestation",
    "Scarland Thrinax",
    "Restless Bivouac",
    "Mirage Mesa",
    "Necron Deathmark",
    "Celestine, the Living Saint",
    "It's Clobberin' Time!",
    "Sutina, Speaker of the Tajuru",
    "Manifold Mouse",
    "Bespoke Battlewagon",
    "Venser, Fervent Forger",
];
