//! Push 4 core, lane rest3: some of the last cards the precon decks lacked, on pieces of other lanes
//! (named at each card) and a few small ones of its own (bolt-core game/w4c_rest3.rs).
//! Card text: assets/CMD_oracle.json, assets/CMD_oracle_ext.json. Tests: tests/w4_c_rest3.rs.

use std::sync::Arc;

use super::*;
use bolt_core::effect::{W3cCast, W3cKind, W3cWhen, W4cCopy2When, W4cManaCount, W4cManaEffect, W4cManaUse};
use bolt_core::game::w4c_dmgmod::W4cDmgmodEffect;
use bolt_core::game::w4c_gypick::{W4cGypickAbove, W4cGypickEffect};
use bolt_core::game::w4c_p11::W4cP11Check as C;
use bolt_core::game::w4c_p4::{
    W4cP4Count, W4cP4Effect, W4cP4From, W4cP4How, W4cP4HowMany, W4cP4Look, W4cP4Match, W4cP4Rest, W4cP4Take,
    W4cP4To, W4cP4Who,
};
use bolt_core::game::w4c_rest3::W4cRest3Effect;
use bolt_core::{
    LpPaEffect, LpPbEffect, P5Is, P5Static, W3cBAct, W3cBEffect, W3cBWho, W4cP1Event, W4cP1Was, W4cP1When,
    W4cP1Who, W4cP1Whose, W4cP2Gives, W4cP2Who, W4cP5Effect, W4cRestrictGoal, W4cRestrictRule,
    W4cRestrictWhen, W4cRestrictWho, W4cRestrictWhose,
};

/// Outlaws (CR 700.12).
const OUTLAWS: &[&str] = &["Assassin", "Mercenary", "Pirate", "Rogue", "Warlock"];

/// "[Group] get +P/+T and have [keywords]." (game/w4c_p5.rs)
fn group(d: &mut CardDef, who: P5Static, power: i32, toughness: i32, keywords: Keywords) {
    static_on(d, Scope::W4cP5(who), false, keywords);
    let st = d.statics.last_mut().expect("just added");
    (st.power, st.toughness) = (power, toughness);
}

fn create(def: usize) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n: 1,
    }
}

/// "Whenever a [these] you control dies", the source and what dies with it included.
fn yours_dies(was: &'static [W4cP1Was]) -> When {
    When::LaneW4cP1(W4cP1When::new(
        W4cP1Event::Dies,
        W4cP1Who::Any,
        W4cP1Whose::You,
        was,
    ))
}

/// "Add `n` [color]. Spend this mana only [so]."
fn add_for(color: Color, n: u8, use_: W4cManaUse) -> Effect {
    Effect::LaneW4cMana(W4cManaEffect::Add {
        mana: ManaSource::of(&[color]),
        n: W4cManaCount::Fixed(n),
        use_: Some(use_),
        rider: None,
    })
}

/// "Whenever you cast [such a spell]" (game/w3c_c.rs).
fn cast(c: W3cCast) -> When {
    When::W3cC(W3cWhen::YouCast(c))
}

/// "Look at the top six cards of your library. You may put an Aura or Equipment card from among them onto
/// the battlefield. ... Put the rest of those cards on the bottom of your library in a random order."
static SKYHUNTER: W4cP4Look = W4cP4Look {
    who: W4cP4Who::You,
    from: W4cP4From::Top(W4cP4Count::Fixed(6)),
    how: W4cP4How::Look,
    takes: &[W4cP4Take::new(
        W4cP4HowMany::UpTo(1),
        W4cP4Match::AnyOf(&[W4cP4Match::Subtype("Aura"), W4cP4Match::Subtype("Equipment")]),
        W4cP4To::Battlefield,
    )],
    rest: W4cP4Rest::BottomRandom,
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Lanes p5 (the group) and p1 (a creature that dies with this is seen). The Pest is black and
        // green by `TOKEN_COLORS`.
        "Blight Mound" => s(
            &[
                "Attacking Pests you control get +1/+0 and have menace.",
                "Whenever a nontoken creature you control dies, create a 1/1 black and green Pest creature token with \"When this token dies, you gain 1 life.\"",
            ],
            |d, t| {
                let pests = P5Static::of(&[P5Is::You, P5Is::Attacking, P5Is::Subtype("Pest")]);
                group(d, pests, 1, 0, Keywords::MENACE);
                let dies = yours_dies(&[W4cP1Was::Creature, W4cP1Was::Nontoken]);
                on(d, dies, vec![], vec![create(t.pest)]);
            },
        ),
        // Lanes p5 (the last chapter) and tokens (the Robot Villain).
        "Age of Ultron" => s(
            &[
                "I — For each opponent, destroy up to one target nonartifact creature that player controls.",
                "II — For each opponent, you create a 2/2 colorless Robot Villain artifact creature token.",
                "III — Artifact creatures you control gain deathtouch until end of turn. Put a +1/+1 counter on each of them.",
            ],
            |d, t| {
                let theirs = Filter { nonartifact: true, ..OPP_CREATURE };
                let targets = per_player(theirs, bolt_core::LpPdSlot::EachUpTo);
                chapter(d, 1, up_to(targets, per_slot(theirs, Effect::Destroy)));
                let robots = Effect::CreateTokenPerOpponent(t.grown("robot_villain_2_2_artifact"));
                chapter(d, 2, Ability::new(vec![], vec![robots]));
                const WHO: &[P5Is] = &[P5Is::You, P5Is::Artifact, P5Is::Creature];
                let touch = W4cP5Effect::GroupEot {
                    who: WHO,
                    power: 0,
                    toughness: 0,
                    keywords: Keywords::DEATHTOUCH,
                };
                let grow = W4cP5Effect::CountersOnGroup { who: WHO, n: 1 };
                chapter(d, 3, Ability::new(vec![], vec![Effect::LaneW4cP5(touch), Effect::LaneW4cP5(grow)]));
            },
        ),
        // Lanes p5 and p2.
        "Zombie Master" => s(
            &[
                "Other Zombie creatures have swampwalk.",
                "Other Zombies have \"{B}: Regenerate this permanent.\"",
            ],
            |d, _| {
                let walk = P5Static {
                    landwalk: Some("Swamp"),
                    ..P5Static::of(&[P5Is::Other, P5Is::Creature, P5Is::Subtype("Zombie")])
                };
                group(d, walk, 0, 0, Keywords::NONE);
                let others = W4cP2Who { other: true, ..W4cP2Who::all("Zombie") };
                let a = Activated {
                    mana: ManaCost::parse("{B}").expect("cost"),
                    ability: Ability::new(vec![], vec![Effect::RegenerateSelf]),
                    ..Activated::default()
                };
                d.mana_ext.w4c_p2.grant(others, W4cP2Gives::activated(a));
            },
        ),
        // Lanes p5 and p11.
        "Cathedral Acolyte" => s(
            &[
                "Each creature you control with a counter on it has ward {1}.",
                "{T}: Put a +1/+1 counter on target creature that entered this turn.",
            ],
            |d, _| {
                let countered = P5Static {
                    ward: 1,
                    ..P5Static::of(&[P5Is::You, P5Is::Creature, P5Is::Counter])
                };
                group(d, countered, 0, 0, Keywords::NONE);
                let fresh = Filter { w4c_p11: &[C::EnteredThisTurn], ..CREATURE };
                activated(d, "", true, vec![fresh], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        // Lanes p5 and p1.
        "Crossway Troublemakers" => s(
            &[
                "Attacking Vampires you control have deathtouch and lifelink.",
                "Whenever a Vampire you control dies, you may pay 2 life. If you do, draw a card.",
            ],
            |d, _| {
                let vampires = P5Static::of(&[P5Is::You, P5Is::Attacking, P5Is::Subtype("Vampire")]);
                group(d, vampires, 0, 0, Keywords::DEATHTOUCH.with(Keywords::LIFELINK));
                let pay = W3cBEffect::May {
                    who: W3cBWho::You,
                    act: W3cBAct::PayLife(2),
                    then: &[Effect::Draw { who: Who::You, n: 1 }],
                    otherwise: &[],
                };
                on(d, yours_dies(&[W4cP1Was::Subtype("Vampire")]), vec![], vec![Effect::LaneW3cB(pay)]);
            },
        ),
        // Lanes p5, copy2 (the trigger) and tokens.
        "On Wings of Gold" => s(
            &[
                "Creatures you control that are Zombies and/or tokens get +1/+1 and have flying.",
                "Whenever one or more cards leave your graveyard, create a 1/1 white Zombie creature token.",
            ],
            |d, t| {
                let who = P5Static::of(&[
                    P5Is::You,
                    P5Is::Creature,
                    P5Is::Any(&[P5Is::Subtype("Zombie"), P5Is::Token]),
                ]);
                group(d, who, 1, 1, Keywords::FLYING);
                let left = When::W4cCopy2(W4cCopy2When::CardsLeftYourGraveyard);
                on(d, left, vec![], vec![create(t.grown("zombie_1_1_white"))]);
            },
        ),
        // Lane mana. The land's ability as Gift of Paradise's (w3_d16), once per color.
        "Discreet Retreat" => s(
            &[
                "Enchant land",
                "Enchanted land has \"{T}: Add two mana of any one color. Spend this mana only to cast outlaw spells or activate abilities of outlaw sources.\"",
                "Whenever you cast your first outlaw spell each turn, you draw a card and you lose 1 life.",
            ],
            |d, _| {
                d.aura = true;
                let land = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    lands: true,
                    ..Filter::ANY
                };
                d.spell = Some(Ability::new(vec![land], vec![]));
                for c in Color::ALL {
                    let two = add_for(c, 2, W4cManaUse::SubtypeSpellsOrAbilities(OUTLAWS));
                    let n = activated(d, "", false, vec![], vec![two]);
                    d.activated[n].granted_to_attached = true;
                    d.activated[n].tap_attached = true;
                }
                let first = W3cCast {
                    subtypes: OUTLAWS,
                    first: true,
                    ..W3cCast::of(W3cKind::Any)
                };
                on(d, cast(first), vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
            },
        ),
        // Lane mana: "two mana of different colors" is one ability per pair.
        "Interplanar Beacon" => s(
            &[
                "Whenever you cast a planeswalker spell, you gain 1 life.",
                "{T}: Add {C}.",
                "{1}, {T}: Add two mana of different colors. Spend this mana only to cast planeswalker spells.",
            ],
            |d, _| {
                let walker = cast(W3cCast::of(W3cKind::Planeswalker));
                on(d, walker, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
                d.mana = Some(ManaSource { colors: [false; 5], colorless: true });
                for (k, a) in Color::ALL.into_iter().enumerate() {
                    for b in Color::ALL.into_iter().skip(k + 1) {
                        let two = [a, b].map(|c| add_for(c, 1, W4cManaUse::PlaneswalkerSpells));
                        activated(d, "{1}", true, vec![], two.to_vec());
                    }
                }
            },
        ),
        // Lane p2, as Gemcutter Buccaneer's Treasures. "Doctor's companion" is a deck-building rule (CR
        // 702.124m), nothing in play.
        "Dan Lewis" => s(
            &[
                "Noncreature, non-Equipment artifacts you control are Equipment in addition to their other types and have \"Equipped creature gets +1/+0\" and equip {1}.",
                "Doctor's companion",
            ],
            |d, _| {
                let artifacts = W4cP2Who {
                    creature: false,
                    artifact: true,
                    w4c_rest3_not_creature_or_equipment: true,
                    ..W4cP2Who::YOUR_CREATURES
                };
                let mut of = d.clone();
                of.statics.clear();
                attached(&mut of, false, 1, 0, Keywords::NONE);
                let equip = Activated {
                    mana: ManaCost::parse("{1}").expect("cost"),
                    sorcery: true, // CR 702.6a
                    ability: Ability::new(vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }]),
                    ..Activated::default()
                };
                let ext = &mut d.mana_ext.w4c_p2;
                ext.grant(artifacts, Arc::new(W4cP2Gives::Subtype("Equipment")));
                ext.grant(artifacts, Arc::new(W4cP2Gives::Static(of.statics[0])));
                ext.grant(artifacts, W4cP2Gives::activated(equip));
            },
        ),
        // Lanes gypick (the place) and p11 (the target).
        "Lost to Legend" => s(
            &["Put target nonland historic permanent into its owner's library fourth from the top."],
            |d, _| {
                let historic = Filter {
                    controller: Controller::Any,
                    w4c_p11: &[C::AnyOf(&[C::Artifact, C::Legendary, C::Subtype("Saga")])],
                    ..OPP_NONLAND
                };
                let to = W4cGypickEffect::IntoLibraryBeneath {
                    slot: 0,
                    above: W4cGypickAbove::N(3),
                };
                spell(d, vec![historic], vec![to.effect()]);
            },
        ),
        // Lane p4's look, then this lane's attaching, as lane asl's.
        "Armored Skyhunter" => s(
            &["Whenever this creature attacks, look at the top six cards of your library. You may put an Aura or Equipment card from among them onto the battlefield. If an Equipment is put onto the battlefield this way, you may attach it to a creature you control. Put the rest of those cards on the bottom of your library in a random order."],
            |d, _| {
                let look = Effect::LaneW4cP4(W4cP4Effect::Look(&SKYHUNTER));
                let attach = Effect::LaneW4cRest3(W4cRest3Effect::MayAttachTaken);
                on(d, When::Attacks, vec![], vec![look, attach]);
            },
        ),
        // Written by lane gyreturn; the choice of what returning Auras enchant is lane bugs8's.
        "Eiganjo Dynastorian" => s(
            &["Whenever you attack with two or more creatures, this creature becomes prepared."],
            |d, _| {
                let all = Effect::LaneLpPb(LpPbEffect::ReturnAllEnchantmentCardsFromGraveyard);
                d.prepare.card = true;
                d.omen = Some(bolt_core::Omen {
                    name: "Replenish".into(),
                    cost: ManaCost::parse("{3}{W}").expect("cost"),
                    instant: false,
                    spell: Ability::new(vec![], vec![all]),
                });
                let prepared = vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)];
                on(d, When::YouAttackWithAtLeast(2), vec![], prepared);
            },
        ),
        // Written by lane tokpieces; the token is lane tokens3's.
        "Old One Eye" => s(
            &[
                "Other creatures you control have trample.",
                "When Old One Eye enters, create a 5/5 green Tyranid creature token.",
                "Fast Healing — At the beginning of your first main phase, you may discard two cards. If you do, return this card from your graveyard to your hand.",
            ],
            |d, t| {
                static_on(d, Scope::OtherYourCreatures, false, Keywords::TRAMPLE);
                on(d, When::Enters, vec![], vec![create(t.grown("tyranid_5_5_green"))]);
                let heal = W3cBEffect::May {
                    who: W3cBWho::You,
                    act: W3cBAct::Discard(2),
                    then: &[Effect::ReturnSelfToHand],
                    otherwise: &[],
                };
                on(d, When::W4cTokFirstMainFromGraveyard, vec![], vec![Effect::LaneW3cB(heal)]);
            },
        ),
        // Written by lane singles (the monarch's control); the attack rules are lane restrict's.
        "Fealty to the Realm" => s(
            &[
                "Enchant creature",
                "When this Aura enters, you become the monarch.",
                "The monarch controls enchanted creature.",
                "Enchanted creature attacks each combat if able and can't attack you.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                d.lp_pb.w4c_singles.monarch_controls_enchanted = true;
                let it = W4cRestrictWho::all(W4cRestrictWhose::Attached);
                for rule in [
                    W4cRestrictRule::MustAttack(it, W4cRestrictGoal::Any),
                    W4cRestrictRule::CantAttackYouAlone(it),
                ] {
                    d.mana_ext.w4c_restrict.rules.push((W4cRestrictWhen::Always, rule));
                }
            },
        ),
        // Stomp as lane prevent's Impractical Joke.
        "Bonecrusher Giant // Stomp" => s(
            &[
                "Whenever this creature becomes the target of a spell, this creature deals 2 damage to that spell's controller.",
                "Omen: Damage can't be prevented this turn. Stomp deals 2 damage to any target.",
            ],
            |d, _| {
                let sting = Effect::LaneW4cRest3(W4cRest3Effect::DamageAboutPlayer(2));
                on(d, When::W4cRest3TargetOfSpell, vec![], vec![sting]);
                let sure = Effect::LaneW4cDmgmod(W4cDmgmodEffect::DamageCantBePreventedThisTurn);
                omen(d, Ability::new(vec![Filter::ANY], vec![sure, damage(2, Recipient::Target(0))]));
                d.adventure = true;
            },
        ),
        _ => None,
    }
}

pub const W4_C_REST3_SCRIPTED: &[&str] = &[
    "Blight Mound",
    "Age of Ultron",
    "Zombie Master",
    "Cathedral Acolyte",
    "Crossway Troublemakers",
    "On Wings of Gold",
    "Discreet Retreat",
    "Interplanar Beacon",
    "Dan Lewis",
    "Lost to Legend",
    "Armored Skyhunter",
    "Eiganjo Dynastorian",
    "Old One Eye",
    "Fealty to the Realm",
    "Bonecrusher Giant // Stomp",
];
