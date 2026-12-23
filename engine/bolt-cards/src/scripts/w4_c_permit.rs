//! Push 4 core, lane permit: permissions to cast and play cards, on bolt-core game/w4c_permit.rs, lane
//! E's game/w3c_e.rs and lane zonecast2's game/w4c_zonecast2.rs.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_permit.rs.

use super::*;
use bolt_core::{
    W3cDAmount, W3cDSpellCost, W3cDSpells, W3cEAfter, W3cECards, W3cEEffect, W3cEFrom, W3cEMv, W3cEN,
    W3cEPool, W3cEThen, W3cEWay, W3cEWhile, W3cEWho, W4cActcostEffect, W4cP910When, W4cPermitEffect as Op,
    W4cPermitWhile,
};

const fn op(e: Op) -> Effect {
    Effect::LaneW4cPermit(e)
}

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

/// "You may cast target [card in slot 0]"; `free`: "without paying its mana cost". "If that spell would
/// be put into a graveyard, exile it instead."
fn cast_slot(free: bool, then: W3cEThen) -> Effect {
    Effect::LaneW3cE(W3cEEffect::CastNow {
        pool: W3cEPool::Slot(0),
        cards: W3cECards::InstantOrSorcery,
        mv: W3cEMv::Any,
        one: true,
        free,
        any_type: false,
        after: W3cEAfter::Exile,
        rest_to_bottom: false,
        then,
    })
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ----- As long as ..., you may play or cast cards from there -----
        "Evendo Brushrazer" => s(
            &[
                "Whenever you sacrifice a nontoken permanent, exile the top card of your library.",
                "During your turn, as long as you've sacrificed a nontoken permanent this turn, you may play cards exiled with this creature.",
                "{T}, Sacrifice a land: Add {R}{R}.",
            ],
            |d, _| {
                d.mana_ext.w4c_permit.on = true;
                let exile = Effect::LaneW3cE(W3cEEffect::ExileTop {
                    who: W3cEWho::Who(Who::You),
                    n: W3cEN::Fixed(1),
                    play: None,
                    link: true,
                    face_down: false,
                });
                on(d, When::YouSacrificeNontoken, vec![], vec![exile]);
                d.zones.w3c_e.ways = vec![W3cEWay {
                    from: W3cEFrom::ExiledWith,
                    lands: true,
                    while_: W3cEWhile::W4cPermit(W4cPermitWhile::YourTurnSacrificedNontoken),
                    ..W3cEWay::NONE
                }];
                // A mana ability activated at priority, as Phyrexian Tower's.
                let n = activated(d, "", true, vec![], vec![Effect::AddMana { color: Color::Red, n: 2 }]);
                d.activated[n].sacrifice_land = true;
            },
        ),
        "Emet-Selch of the Third Seat" => s(
            &[
                "Spells you cast from your graveyard cost {2} less to cast.",
                "Whenever one or more opponents lose life, you may cast target instant or sorcery card from your graveyard. If that spell would be put into your graveyard, exile it instead. Do this only once each turn.",
            ],
            |d, _| {
                d.mana_ext.w4c_permit.on = true;
                let less = W3cDSpellCost::less(W3cDSpells::FromYourGraveyard, W3cDAmount::Flat(2));
                d.mana_ext.w3c_d.spell_costs.push(less);
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                let when = When::W4cP910(W4cP910When::OpponentsLoseLife);
                on(d, when, vec![card], vec![cast_slot(false, W3cEThen::OnceEachTurn)]);
            },
        ),
        "Deeproot Historian" => s(
            &["Merfolk and Druid cards in your graveyard have retrace."],
            |d, _| {
                d.mana_ext.w4c_permit.on = true;
                d.zones.w3c_e.ways = vec![W3cEWay {
                    cards: W3cECards::SubtypesAny(&["Merfolk", "Druid"]),
                    discard: 1,
                    discard_land: true,
                    ..W3cEWay::NONE
                }];
            },
        ),
        "Elsha of the Infinite" => s(
            &[
                "Prowess",
                "You may look at the top card of your library any time.",
                "You may cast noncreature spells from the top of your library. If you cast a spell this way, you may cast it as though it had flash.",
            ],
            |d, _| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                // Looking at the top card any time is information only.
                d.mana_ext.w4c_permit.on = true;
                d.mana_ext.w4c_permit.top_noncreature_flash = true;
            },
        ),
        // ----- Until you exile another card with this -----
        "Superior Foes of Spider-Man" => s(
            &["Whenever you cast a spell with mana value 4 or greater, you may exile the top card of your library. If you do, you may play that card until you exile another card with this creature."],
            |d, _| may(d, When::LpPbYouCastMvAtLeast(4), vec![], vec![op(Op::ExileTopUntilAnother)]),
        ),
        "Furious Rise" => s(
            &["At the beginning of your end step, if you control a creature with power 4 or greater, exile the top card of your library. You may play that card until you exile another card with this enchantment."],
            |d, _| {
                let mut ability = Ability::new(vec![], vec![op(Op::ExileTopUntilAnother)]);
                ability.condition = Some(Condition::ControlPowerAtLeast(4));
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: true }, ability });
            },
        ),
        "Unstable Amulet" => s(
            &[
                "When this artifact enters, you get {E}{E} .",
                "Whenever you cast a spell from anywhere other than your hand, this artifact deals 1 damage to each opponent.",
                "{T}, Pay {E}{E}: Exile the top card of your library. You may play it until you exile another card with this artifact.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Energy(2)]);
                on(d, When::LpPbYouCastNotFromHand, vec![], vec![damage(1, Recipient::EachOpponent)]);
                let n = activated(d, "", true, vec![], vec![op(Op::ExileTopUntilAnother)]);
                d.activated[n].lppa_energy = 2;
            },
        ),
        // ----- Free spells -----
        "Reinterpret" => s(
            &["Counter target spell. You may cast a spell with equal or lesser mana value from your hand without paying its mana cost."],
            |d, _| spell(d, vec![SPELL], vec![op(Op::CounterThenCastUpToIt { slot: 0 })]),
        ),
        "Extract Brain" => s(
            &["Target opponent chooses X cards from their hand. Look at those cards. You may cast a spell from among them without paying its mana cost."],
            |d, _| spell(d, vec![OPPONENT], vec![op(Op::CastOneOfXChosenFromHand { slot: 0 })]),
        ),
        "Geode Golem" => s(
            &["Whenever this creature deals combat damage to a player, you may cast your commander from the command zone without paying its mana cost."],
            |d, _| on(d, When::DealsCombatDamageToPlayer, vec![], vec![op(Op::CastCommanderFree)]),
        ),
        "Halo Forager" => s(
            &["When this creature enters, you may pay {X}. When you do, you may cast target instant or sorcery card with mana value X from a graveyard without paying its mana cost. If that spell would be put into a graveyard, exile it instead."],
            |d, _| {
                let pay = Effect::LaneW4cActcost(W4cActcostEffect::MayPayX(cost("")));
                on(d, When::Enters, vec![], vec![pay, op(Op::ReflexiveWithX(1))]);
                // Trigger 1: "when you do", with that X.
                let card = Filter {
                    instant_or_sorcery: true,
                    mana_value_is_x: true,
                    ..graveyard_cards(false, Controller::Any)
                };
                on(d, When::Never, vec![card], vec![cast_slot(true, W3cEThen::Nothing)]);
            },
        ),
        "Hildibrand Manderville // Gentleman's Rise" => s(
            &[
                "Creature tokens you control get +1/+1.",
                "When Hildibrand Manderville dies, you may cast it from your graveyard as an Adventure until the end of your next turn.",
                // (textcheck doesn't know an "Omen:" line for an Adventure half; the text is exact.)
                "Omen: Create a 2/2 black Zombie creature token.",
            ],
            |d, t| {
                d.mana_ext.w4c_permit.on = true;
                static_on(d, Scope::YourCreatureTokens, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("the static");
                (st.power, st.toughness) = (1, 1);
                on(d, When::Dies, vec![], vec![op(Op::CastSourceAsAdventure)]);
                let zombie = Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 };
                omen(d, Ability::new(vec![], vec![zombie]));
                d.adventure = true;
            },
        ),
        "Boltbender" => s(
            &[
                "Disguise {1}{R}",
                "When this creature is turned face up, you may choose new targets for any number of other spells and/or abilities.",
            ],
            |d, _| {
                d.mana_ext.w4c_permit.on = true;
                d.morph = ManaCost::parse("{1}{R}"); // disguise, as lane PC's
                d.lp_pc.disguise = true;
                on(d, When::TurnedFaceUp, vec![], vec![op(Op::NewTargetsForOthers { below: u16::MAX })]);
            },
        ),
        "Baral and Kari Zev" => s(
            &[
                "Whenever you cast your first instant or sorcery spell each turn, you may cast a spell with lesser mana value that shares a card type with it from your hand without paying its mana cost. If you don't, create First Mate Ragavan, a legendary 2/1 red Monkey Pirate creature token. It gains haste until end of turn.",
            ],
            |d, t| {
                d.mana_ext.w4c_permit.on = true;
                let def = t.grown("first_mate_ragavan");
                let cast = op(Op::CastSharingTypeOrToken { def });
                on(d, When::W4cPermitFirstInstantOrSorcery, vec![], vec![cast]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_PERMIT_SCRIPTED: &[&str] = &[
    "Baral and Kari Zev",
    "Boltbender",
    "Deeproot Historian",
    "Elsha of the Infinite",
    "Emet-Selch of the Third Seat",
    "Evendo Brushrazer",
    "Extract Brain",
    "Furious Rise",
    "Geode Golem",
    "Halo Forager",
    "Hildibrand Manderville // Gentleman's Rise",
    "Reinterpret",
    "Superior Foes of Spider-Man",
    "Unstable Amulet",
];
