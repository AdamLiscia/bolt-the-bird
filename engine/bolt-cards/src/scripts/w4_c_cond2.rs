//! Cards push 4, engine lane cond2: more cards with a condition ("if", "as long as", "only if",
//! "unless"). The tests are bolt-core's game/w4c_cond.rs and game/w4c_cond2.rs.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_cond2.rs.

use super::*;
use bolt_core::effect::W3cKEffect;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as Obj, W3cATo as To, W3cAWho as W,
};
use bolt_core::{W3cBAct, W3cBCond, W3cBEffect, W3cBWho};
use bolt_core::{W3cECards, W3cEEffect, W3cEGrant, W3cEMana, W3cEPlay, W3cEUntil, W3cEWay};
use bolt_core::{
    W4cCond as If, W4cCond2 as Is, W4cCond2Count as Count, W4cCond2Effect as Op, W4cCondCount, W4cCondEffect,
    W4cCondWho,
};

const MY_UPKEEP: When = When::Upkeep { your_turn_only: true };
const TWO_AURAS: If = If::Cond2(Is::SourceEnchantedBy { min: 2, max: 2 });
const THREE_AURAS: If = If::Cond2(Is::SourceEnchantedBy {
    min: 3,
    max: usize::MAX,
});

/// Turns the lane's hooks on for this card.
fn hooks(d: &mut CardDef) -> &mut bolt_core::W4cCond2Ext {
    let e = &mut d.mana_ext.w4c_cond;
    e.card = true;
    &mut e.cond2
}

fn at_least(count: Count, n: i32) -> If {
    If::AtLeast(W4cCondWho::You, W4cCondCount::Cond2(count), n)
}

/// "if", as a trigger's intervening "if" or a limit on activating.
fn when(c: If) -> Option<Condition> {
    Some(Condition::W4cCond(Box::leak(Box::new(c))))
}

/// "[When], if [condition], [effects]."
fn on_when(d: &mut CardDef, w: When, c: If, targets: Vec<Filter>, effects: Vec<Effect>) {
    on(d, w, targets, effects);
    d.triggers.last_mut().expect("just added").ability.condition = when(c);
}

/// "If [condition], [then]", as it resolves.
fn only_if(c: If, then: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(W3cBCond::W4cCond(Box::leak(Box::new(c))))),
        then: then.leak(),
        otherwise: &[],
    })
}

/// "You may [then]": the choice itself.
fn you_may(then: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::May {
        who: W3cBWho::You,
        act: W3cBAct::Choose,
        then: then.leak(),
        otherwise: &[],
    })
}

fn op(e: Op) -> Effect {
    Effect::LaneW4cCond(W4cCondEffect::Cond2(e))
}

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// Ring of Thune, Ring of Valkas: a keyword, a counter for a creature of the color, equip {1}.
fn ring(d: &mut CardDef, keywords: Keywords, color: u8) {
    hooks(d);
    attached(d, false, 0, 0, keywords);
    on(d, MY_UPKEEP, vec![], vec![op(Op::CounterOnHostIfColor(color))]);
    equip(d, "{1}");
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Lockjaw, Slobbering Teleporter" => s(
            &["At the beginning of combat on your turn, if you've cast a noncreature spell this turn, put a +1/+1 counter on Lockjaw. When you do, Lockjaw and up to one other target creature you control can't be blocked this turn."],
            |d, _| {
                let put = vec![op(Op::CounterThenReflexive { trigger: 1 })];
                on_when(d, When::BeginCombatYourTurn, If::Cond2(Is::YouCastANoncreatureSpell), vec![], put);
                let other = Filter { other: true, ..YOUR_CREATURE };
                let k = Keywords::UNBLOCKABLE;
                let effects = vec![
                    W3cAEffect::Grant(Obj::Source, k).effect(),
                    Effect::Grant { slot: 0, keywords: k },
                ];
                d.triggers.push(Trigger { when: When::Never, ability: up_to(vec![other], effects) });
            },
        ),
        "Brotherhood Outcast" => s(
            &[
                "When this creature enters, choose one —",
                "• Return target Aura or Equipment card with mana value 3 or less from your graveyard to the battlefield.",
                "• Put a shield counter on target creature.",
            ],
            |d, _| {
                let card = Filter {
                    subtypes_any: &["Aura", "Equipment"],
                    max_mana_value: Some(3),
                    ..graveyard_cards(false, Controller::You)
                };
                // An Aura's controller chooses what it enters attached to (CR 303.4f).
                let back = Effect::LaneW4cCond(W4cCondEffect::ReturnPermanentCard { slot: 0 });
                let shield = Effect::LaneW3cK(W3cKEffect::ShieldCounterOnSlot(0));
                let modes = vec![
                    Ability::new(vec![card], vec![back]),
                    Ability::new(vec![CREATURE], vec![shield]),
                ];
                on_modal(d, When::Enters, None, modes);
            },
        ),
        "Cartographer's Hawk" => s(
            &["When this creature deals combat damage to a player who controls more lands than you, return it to its owner's hand. If you do, you may search your library for a Plains card, put it onto the battlefield tapped, then shuffle."],
            |d, _| {
                hooks(d);
                let plains = SearchFor::LandTypes { types: land_types(&["Plains"]), basic: false };
                let find = you_may(vec![search(plains, SearchTo::Battlefield { tapped: true })]);
                let hit = When::W4cCond2HitsPlayerIf(&If::Cond2(Is::ThatPlayerControlsMoreLands));
                on(d, hit, vec![], vec![op(Op::ReturnSourceToHandIfYouDo), find]);
            },
        ),
        "Serra Avenger" => s(
            &["You can't cast Serra Avenger during your first, second, or third turns of the game."],
            |d, _| {
                hooks(d);
                d.mana_ext.w4c_cond.cast_only_if = Some(&If::Not(&If::Cond2(Is::InYourFirstTurns(3))));
            },
        ),
        "Ring of Thune" => s(
            &[
                "Equipped creature has vigilance.",
                "At the beginning of your upkeep, put a +1/+1 counter on equipped creature if it's white.",
                "Equip {1}",
            ],
            |d, _| ring(d, Keywords::VIGILANCE, 0),
        ),
        "Ring of Valkas" => s(
            &[
                "Equipped creature has haste.",
                "At the beginning of your upkeep, put a +1/+1 counter on equipped creature if it's red.",
                "Equip {1}",
            ],
            |d, _| ring(d, Keywords::HASTE, 3),
        ),
        "Lorehold Archivist" => s(
            &[
                "At the beginning of your upkeep, if there are three or more artifact and/or creature cards in your graveyard, this creature becomes prepared.",
            ],
            |d, _| {
                let prepared = Effect::LaneLpPa(bolt_core::effect::LpPaEffect::BecomePrepared);
                let prepared = only_if(If::SourceStillHere, vec![prepared]);
                on_when(d, MY_UPKEEP, at_least(Count::ArtifactOrCreatureCardsInGraveyard, 3), vec![], vec![prepared]);
                let card = Filter { artifact_or_creature_card: true, ..graveyard_cards(false, Controller::You) };
                let copy = Effect::CopyToken { slot: Some(0), haste_and_sacrifice: false, extra_subtype: None };
                d.prepare.card = true;
                d.omen = Some(bolt_core::Omen {
                    name: "Restore Relic".into(),
                    cost: ManaCost::parse("{2}{R}{W}").expect("cost"),
                    instant: false,
                    spell: Ability::new(vec![card], vec![Effect::Exile(0), copy]),
                });
            },
        ),
        "Kefnet the Mindful" => s(
            &[
                "Kefnet can't attack or block unless you have seven or more cards in hand.",
                "{3}{U}: Draw a card, then you may return a land you control to its owner's hand.",
            ],
            |d, _| {
                hooks(d).fights_only_if = Some(&If::AtLeast(W4cCondWho::You, W4cCondCount::HandCards, 7));
                let land = you_may(vec![Effect::ReturnLandYouControl]);
                let land = only_if(If::AtLeast(W4cCondWho::You, W4cCondCount::Lands, 1), vec![land]);
                activated(d, "{3}{U}", false, vec![], vec![draw(1), land]);
            },
        ),
        "Djinn of Infinite Deceits" => s(
            &["{T}: Exchange control of two target nonlegendary creatures. You can't activate this ability during combat."],
            |d, _| {
                let c = Filter { nonlegendary: true, ..CREATURE };
                let swap = Effect::LaneLpPd(bolt_core::LpPdEffect::Exchange { a: 0, b: 1 });
                let n = activated(d, "", true, vec![c, c], vec![swap]);
                d.activated[n].lpa_only_if = when(If::Not(&If::Cond2(Is::DuringCombat)));
            },
        ),
        "Timber Paladin" => s(
            &[
                "As long as this creature is enchanted by exactly one Aura, it has base power and toughness 3/3.",
                "As long as this creature is enchanted by exactly two Auras, it has base power and toughness 5/5 and vigilance.",
                "As long as this creature is enchanted by three or more Auras, it has base power and toughness 10/10, vigilance, and trample.",
            ],
            |d, _| {
                hooks(d).base_pt_while = &[
                    (If::Cond2(Is::SourceEnchantedBy { min: 1, max: 1 }), (3, 3)),
                    (TWO_AURAS, (5, 5)),
                    (THREE_AURAS, (10, 10)),
                ];
                let three = Keywords::VIGILANCE.with(Keywords::TRAMPLE);
                static_on(d, Scope::This, false, Keywords::VIGILANCE);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::W4cCond(&TWO_AURAS));
                static_on(d, Scope::This, false, three);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::W4cCond(&THREE_AURAS));
            },
        ),
        "Multiclass Baldric" => s(
            &[
                "Equipped creature has lifelink if you control a Cleric, deathtouch if you control a Rogue, haste if you control a Warrior, and flying if you control a Wizard.",
                "As long as you have a full party, prevent all damage that would be dealt to equipped creature.",
                "Equip {2}",
            ],
            |d, _| {
                for (class, keywords) in [
                    ("Cleric", Keywords::LIFELINK),
                    ("Rogue", Keywords::DEATHTOUCH),
                    ("Warrior", Keywords::HASTE),
                    ("Wizard", Keywords::FLYING),
                ] {
                    attached(d, false, 0, 0, keywords);
                    let has = StaticCondition::LpPbControlSubtype(class);
                    d.statics.last_mut().expect("just added").condition = Some(has);
                }
                hooks(d).no_damage_to_host_while = Some(&If::AtLeast(W4cCondWho::You, W4cCondCount::Party, 4));
                equip(d, "{2}");
            },
        ),
        "Kosei, Penitent Warlord" => s(
            &["As long as Kosei is enchanted, equipped, and has a counter on it, Kosei has \"Whenever Kosei deals combat damage to an opponent, you draw that many cards and Kosei deals that much damage to each other opponent.\""],
            |d, _| {
                hooks(d);
                const READY: If = If::All(&[
                    If::Cond2(Is::SourceEnchantedBy { min: 1, max: usize::MAX }),
                    If::Cond2(Is::SourceEquipped),
                    If::Cond2(Is::SourceHasACounter),
                ]);
                // He has the ability as the damage is dealt, or not; once it has triggered it resolves.
                let rest = Effect::LaneMpPd(bolt_core::MpPdEffect::ThatMuchToEachOtherOpponent);
                on(d, When::W4cCond2HitsPlayerIf(&READY), vec![], vec![run(N::Amount, Do::Draw(W::You)), rest]);
            },
        ),
        "Rose, Cutthroat Raider" => s(
            &[
                "Raid — At end of combat on your turn, if you attacked this turn, create a Junk token for each opponent you attacked.",
                "Whenever you sacrifice a Junk, add {R}.",
            ],
            |d, t| {
                hooks(d);
                let junk = run(N::OpponentsAttacked, Do::Tokens { who: W::You, def: t.grown("junk") });
                conditional(d, When::W4cCond2EndOfCombatYourTurn, Condition::Attacked, vec![], vec![junk]);
                let red = Effect::AddMana { color: Color::Red, n: 1 };
                on(d, When::YouSacrificeSubtype("Junk"), vec![], vec![red]);
            },
        ),
        "Happily Ever After" => s(
            &[
                "When this enchantment enters, each player gains 5 life and draws a card.",
                "At the beginning of your upkeep, if there are five colors among permanents you control, there are six or more card types among permanents you control and/or cards in your graveyard, and your life total is greater than or equal to your starting life total, you win the game.",
            ],
            |d, _| {
                let all = vec![run(N::Fixed(5), Do::GainLife(W::Everyone)), run(N::Fixed(1), Do::Draw(W::Everyone))];
                on(d, When::Enters, vec![], all);
                let ending = If::All(
                    vec![
                        at_least(Count::ColorsAmongPermanents, 5),
                        at_least(Count::CardTypesAmongPermanentsAndGraveyard, 6),
                        If::Cond2(Is::LifeAtLeastStarting),
                    ]
                    .leak(),
                );
                on_when(d, MY_UPKEEP, ending, vec![], vec![Effect::WinTheGame]);
            },
        ),
        "Twice Upon a Time // Unlikely Meeting" => s(
            &[
                "Cast this spell only if you control two or more Doctors.",
                "Take an extra turn after this one. Exile Twice Upon a Time.",
                "Omen: Search your library for a Doctor card, reveal it, put it into your hand, then shuffle.",
            ],
            |d, _| {
                hooks(d);
                const TWO_DOCTORS: If =
                    If::AtLeast(W4cCondWho::You, W4cCondCount::Cond2(Count::Subtype("Doctor")), 2);
                d.mana_ext.w4c_cond.cast_only_if = Some(&TWO_DOCTORS);
                spell(d, vec![], vec![Effect::ExtraTurn, Effect::ExileSourceSpell]);
                omen(d, Ability::new(vec![], vec![search(SearchFor::Subtype("Doctor"), SearchTo::Hand)]));
                d.adventure = true;
            },
        ),
        "Wonderscape Sage" => s(
            &["{T}, Return a land you control to its owner's hand: Draw a card. Then discard a card unless that land had a nonbasic land type."],
            |d, _| {
                hooks(d);
                let keep = If::Not(&If::Cond2(Is::ThatLandHadANonbasicType));
                let n = activated(d, "", true, vec![], vec![draw(1), only_if(keep, vec![discard(1)])]);
                d.activated[n].return_land = true;
                d.activated[n].victim_in_extra = true;
            },
        ),
        "Arvinox, the Mind Flail" => s(
            &[
                "Arvinox isn't a creature unless you control three or more permanents you don't own.",
                "At the beginning of your end step, exile the bottom card of each opponent's library face down. For as long as those cards remain exiled, you may look at them, you may cast permanent spells from among them, and you may spend mana as though it were mana of any color to cast those spells.",
            ],
            |d, _| {
                const THREE: If = If::AtLeast(W4cCondWho::You, W4cCondCount::Cond2(Count::PermanentsNotOwned), 3);
                hooks(d).creature_only_while = Some(&THREE);
                let play = W3cEPlay {
                    cards: W3cECards::Permanent,
                    ..W3cEPlay::cast(W3cEUntil::WhileExiled).mana(W3cEMana::AnyColor).face_down()
                };
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![op(Op::ExileBottomOfOpponents { play })]);
            },
        ),
        "Chandra, Fire of Kaladesh" => s(
            &[
                "Whenever you cast a red spell, untap Chandra.",
                "{T}: Chandra deals 1 damage to target player or planeswalker. If Chandra has dealt 3 or more damage this turn, exile her, then return her to the battlefield transformed under her owner's control.",
                "Back: +1: Chandra deals 2 damage to target player or planeswalker.",
                "Back: \u{2212}2: Chandra deals 2 damage to target creature.",
                "Back: \u{2212}7: Chandra deals 6 damage to each opponent. Each player dealt damage this way gets an emblem with \"At the beginning of your upkeep, this emblem deals 3 damage to you.\"",
            ],
            |d, _| {
                hooks(d);
                // Trigger 0 on both faces: the emblem's ability (it reads the card's current face).
                let burn = vec![run(N::Fixed(3), Do::Damage(To::Players(W::You)))];
                on(d, When::Never, vec![], burn.clone());
                let untap = only_if(If::SourceStillHere, vec![Effect::UntapSelf]);
                on(d, When::YouCastColor(Color::Red as usize), vec![], vec![untap]);
                let player_or_walker = Filter { creatures: false, ..Filter::ANY };
                let three = If::All(&[If::SourceStillHere, If::Cond2(Is::SourceDealtDamageAtLeast(3))]);
                let flip = only_if(three, vec![Effect::ExileSelfReturn { transformed: true }]);
                activated(d, "", true, vec![player_or_walker], vec![damage(1, Recipient::Target(0)), flip]);
                let b = d.back.as_mut().expect("Chandra, Roaring Flame");
                hooks(b);
                on(b, When::Never, vec![], burn);
                loyalty(b, 1, Ability::new(vec![player_or_walker], vec![damage(2, Recipient::Target(0))]));
                loyalty(b, -2, Ability::new(vec![CREATURE], vec![damage(2, Recipient::Target(0))]));
                let all = op(Op::DamageOpponentsUpkeepEmblem { n: 6, trigger: 0 });
                loyalty(b, -7, Ability::new(vec![], vec![all]));
            },
        ),
        "Jace, Vryn's Prodigy" => s(
            &[
                "{T}: Draw a card, then discard a card. If there are five or more cards in your graveyard, exile Jace, then return him to the battlefield transformed under his owner's control.",
                "Back: +1: Up to one target creature gets -2/-0 until your next turn.",
                "Back: \u{2212}3: You may cast target instant or sorcery card from your graveyard this turn. If that spell would be put into your graveyard, exile it instead.",
                "Back: \u{2212}9: You get an emblem with \"Whenever you cast a spell, target opponent mills five cards.\"",
            ],
            |d, _| {
                hooks(d);
                // Trigger 0 on both faces: the emblem's ability (it reads the card's current face).
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let mill = vec![Effect::Mill { who: Who::TargetPlayer(0), n: 5 }];
                on(d, When::Never, vec![opponent], mill.clone());
                const FIVE: If = If::AtLeast(W4cCondWho::You, W4cCondCount::GraveyardCards, 5);
                let flip = vec![Effect::ExileSelfReturn { transformed: true }];
                let flip = only_if(If::All(&[If::SourceStillHere, FIVE]), flip);
                activated(d, "", true, vec![], vec![draw(1), discard(1), flip]);
                let b = d.back.as_mut().expect("Jace, Telepath Unbound");
                hooks(b);
                on(b, When::Never, vec![opponent], mill);
                let weak = Effect::PumpUntilYourNextTurn { slot: 0, power: -2, toughness: 0 };
                loyalty(b, 1, up_to(vec![CREATURE], vec![weak]));
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                let grant = W3cEGrant::Way(W3cEWay { exile_after: true, ..W3cEWay::NONE });
                let cast = Effect::LaneW3cE(W3cEEffect::GrantSlot { slot: 0, grant });
                loyalty(b, -3, Ability::new(vec![card], vec![cast]));
                let emblem = EmblemKind::Triggered { when: When::YouCast, trigger: 0 };
                loyalty(b, -9, Ability::new(vec![], vec![Effect::Emblem(emblem)]));
            },
        ),
        _ => None,
    }
}

pub const W4_C_COND2_SCRIPTED: &[&str] = &[
    "Lockjaw, Slobbering Teleporter",
    "Brotherhood Outcast",
    "Cartographer's Hawk",
    "Serra Avenger",
    "Ring of Thune",
    "Ring of Valkas",
    "Lorehold Archivist",
    "Kefnet the Mindful",
    "Djinn of Infinite Deceits",
    "Timber Paladin",
    "Multiclass Baldric",
    "Kosei, Penitent Warlord",
    "Rose, Cutthroat Raider",
    "Happily Ever After",
    "Twice Upon a Time // Unlikely Meeting",
    "Wonderscape Sage",
    "Arvinox, the Mind Flail",
    "Chandra, Fire of Kaladesh",
    "Jace, Vryn's Prodigy",
];
