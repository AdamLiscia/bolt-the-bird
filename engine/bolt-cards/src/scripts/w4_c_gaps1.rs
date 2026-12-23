//! Cards push 4, core lane gaps1: commanders of the Commander precons nobody had been given (Star
//! Trek first), and a few spells their decks still needed (bolt-core/src/game/w4c_gaps1.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_gaps1.rs.

use super::*;
use bolt_core::effect::{
    W3cAttack, W3cCast, W3cCount, W3cIf, W3cKind, W3cObjs, W3cRider, W3cThen, W3cTokens, W3cWhen, W3cWhich,
};
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAOn, W3cAStat, W3cAWhat, W3cAWho};
use bolt_core::{
    W3cDAmount, W3cDCount, W3cDSpellCost, W3cDSpells, W3cHCount, W3cHEffect, W4cBatchGroup, W4cBatchWhen,
    W4cGaps1Effect as E, W4cGaps1If as If, W4cGaps1When as On, W4cRestrictRule, W4cRestrictWhen,
    W4cRestrictWho,
};

fn g1(e: E) -> Effect {
    Effect::LaneW4cGaps1(e)
}

fn when(w: On) -> When {
    When::W4cGaps1(w)
}

fn token(def: usize, n: u8) -> Effect {
    let who = Who::You;
    Effect::CreateToken { who, def, n }
}

fn pay(cost: &str) -> Effect {
    Effect::MayPay(ManaCost::parse(cost).expect("cost"))
}

/// Put `n` +1/+1 counters on these.
fn counters(n: W3cACount, on: W3cAOn) -> Effect {
    W3cAEffect::Run(n, W3cADo::Counters(on)).effect()
}

/// "[This or] another [subtype] you control enters", the permanent in the trigger's `extra`.
fn yours_enters(subtype: &'static str, other: bool) -> When {
    When::W3cC(W3cWhen::Enters(W3cWhich {
        other,
        creature: false,
        yours: Some(true),
        subtype: Some(subtype),
        ..W3cWhich::CREATURE
    }))
}

/// "Except it's a 5/5 artifact creature in addition to its other types and has haste."
fn saheelis_copy(d: &mut CardDef) {
    d.types.artifact = true;
    d.types.creature = true;
    (d.power, d.toughness) = (5, 5);
    d.keywords = d.keywords.with(Keywords::HASTE);
}

const ANY_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};
const ONE: W3cACount = W3cACount::Fixed(1);
const YOUR_CREATURES: W3cACount = W3cACount::Permanents(W3cAWho::You, W3cAWhat::CREATURE);
const BEGIN: When = When::BeginCombatYourTurn;
const HEROES: W4cBatchWhen = W4cBatchWhen::one_or_more(W4cBatchGroup {
    subtypes: &["Mutant", "Ninja", "Turtle"],
    ..W4cBatchGroup::YOURS
});
const SPIRITS: W3cAOn = W3cAOn::Each(
    W3cAWho::You,
    W3cAWhat {
        subtypes: &["Spirit"],
        ..W3cAWhat::ANY
    },
);

pub(super) fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Star Trek ----
        "Commander Spock" => s(
            &["Strange new worlds — Whenever Commander Spock enters or attacks, reveal the top card of your library. You may cast that card without paying its mana cost if that spell's mana value is equal to or less than the number of differently named lands you control. If it's a land card, you may put it onto the battlefield tapped. If that card is still on top of your library, draw a card."],
            |d, _| {
                for w in [When::Enters, When::Attacks] {
                    on(d, w, vec![], vec![g1(E::RevealTopCastOrPut)]);
                }
            },
        ),
        "The Borg Queen" => s(
            &[
                "Artifact creatures you control get +2/+2.",
                "Whenever The Borg Queen enters or attacks, target opponent exiles cards from the top of their library until they exile a creature card. Assimilate that card. They put the rest on the bottom in a random order.",
            ],
            |d, _| {
                static_on(d, Scope::YourArtifactCreatures, false, Keywords::NONE);
                let buff = d.statics.last_mut().expect("just added");
                (buff.power, buff.toughness) = (2, 2);
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                for w in [When::Enters, When::Attacks] {
                    on(d, w, vec![opponent], vec![g1(E::AssimilateFromLibraryOf(0))]);
                }
            },
        ),
        "Worf, Defiant Commander" => s(
            &[
                "When Worf enters, create a 2/1 red Klingon Warrior creature token with haste.",
                "Battlefront — Whenever you attack, exile the top X cards of your library, where X is the number of opponents you attacked this turn. Until the end of your next turn, you may play those cards.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![token(t.grown("klingon_warrior_2_1_red_haste"), 1)]);
                on(d, When::YouAttack, vec![], vec![g1(E::ExileTopPerOpponentAttacked)]);
            },
        ),
        // ---- the other commanders ----
        "Jace, Multiverse Architect" => s(
            &[
                "At the beginning of combat on each opponent's turn, they may pay {2}. If they don't, creatures they control can't attack Jaces you control this turn.",
                "+1: Draw two cards, then put a card from your hand on the bottom of your library.",
                "−3: Exile another target planeswalker or creature you control. Reveal cards from the top of your library until you reveal a creature or planeswalker card. Put that card onto the battlefield and the rest on the bottom of your library in a random order.",
                "Jace, Multiverse Architect can be your commander.",
            ],
            |d, _| {
                let theirs = Condition::W4cGaps1If(If::OpponentsTurn);
                let toll = vec![g1(E::ActiveMayPayOrCantAttackJaces)];
                conditional(d, When::BeginCombatEachTurn, theirs, vec![], toll);
                loyalty(d, 1, Ability::new(vec![], vec![draw(2), g1(E::HandCardToBottom)]));
                let mine = Filter { other: true, ..CREATURE_OR_PLANESWALKER.controlled_by(Controller::You) };
                let swap = vec![Effect::Exile(0), g1(E::RevealUntilCreatureOrPlaneswalker)];
                loyalty(d, -3, Ability::new(vec![mine], swap));
                // "can be your commander": a deckbuilding permission; the engine takes any commander.
            },
        ),
        "Captain America, Team Leader" => s(
            &["Whenever another Hero you control enters, it gains vigilance and haste until end of turn. Put a +1/+1 counter on that Hero and a +1/+1 counter on Captain America."],
            |d, _| {
                let gains = W3cAEffect::Grant(W3cAOn::Extra, Keywords::VIGILANCE.with(Keywords::HASTE)).effect();
                let effects = vec![gains, counters(ONE, W3cAOn::Extra), Effect::CountersSelf { n: 1 }];
                on(d, yours_enters("Hero", true), vec![], effects);
            },
        ),
        "Invisible Woman" => s(
            &[
                "At the beginning of combat on your turn, if you've cast a noncreature spell this turn, create a 0/3 colorless Wall creature token with defender and reach.",
                "Whenever you attack, you may pay {R}{G}{W}{U}. When you do, target creature gets +1/+0 until end of turn for each creature you control and can't be blocked this turn.",
            ],
            |d, t| {
                let cast = Condition::W3cC(W3cIf::CastNoncreatureThisTurn);
                conditional(d, BEGIN, cast, vec![], vec![token(t.grown("wall_0_3_defender_reach"), 1)]);
                on(d, When::YouAttack, vec![], vec![pay("{R}{G}{W}{U}"), Effect::Reflexive(2)]);
                let pump = W3cADo::Pump { on: W3cAOn::Slot(0), power: 1, toughness: 0 };
                let unseen = Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE };
                on(d, When::Never, vec![CREATURE], vec![W3cAEffect::Run(YOUR_CREATURES, pump).effect(), unseen]);
            },
        ),
        "Dina, Essence Brewer" => s(
            &[
                "Whenever you sacrifice a creature, draw a card. This ability triggers only once each turn.",
                "{2}, {T}, Sacrifice another creature: You gain X life and put X +1/+1 counters on target creature you control, where X is the sacrificed creature's power.",
            ],
            |d, _| {
                on(d, when(On::YouSacrificeCreatureOnceEachTurn), vec![], vec![draw(1)]);
                let power = W3cAEffect::Keep(W3cACount::Extra(W3cAStat::Power)).effect();
                let gain = W3cAEffect::Run(W3cACount::Kept, W3cADo::GainLife(W3cAWho::You)).effect();
                let grow = counters(W3cACount::Kept, W3cAOn::Slot(0));
                let n = activated(d, "{2}", true, vec![YOUR_CREATURE], vec![power, gain, grow]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].victim_in_extra = true;
            },
        ),
        "Quintorius, History Chaser" => s(
            &[
                "Whenever one or more cards leave your graveyard, create a 3/2 red and white Spirit creature token.",
                "+1: You may discard a card. If you do, draw two cards, then mill a card.",
                "−4: Spirits you control gain double strike and vigilance until end of turn.",
                "Quintorius, History Chaser can be your commander.",
            ],
            |d, t| {
                on(d, When::CardsLeaveYourGraveyard, vec![], vec![token(t.grown("spirit_3_2_red_white"), 1)]);
                let rummage = vec![Effect::MayDiscardThen, draw(2), Effect::Mill { who: Who::You, n: 1 }];
                loyalty(d, 1, Ability::new(vec![], rummage));
                let keywords = Keywords::DOUBLE_STRIKE.with(Keywords::VIGILANCE);
                loyalty(d, -4, Ability::new(vec![], vec![W3cAEffect::Grant(SPIRITS, keywords).effect()]));
                // "can be your commander": a deckbuilding permission; the engine takes any commander.
            },
        ),
        "Rootha, Mastering the Moment" => s(
            &["At the beginning of combat on your turn, if you've cast an instant or sorcery spell this turn, create an X/X blue and red Elemental creature token with flying and haste, where X is the greatest mana value among instant and sorcery spells you've cast this turn."],
            |d, t| {
                let def = t.grown("elemental_x_blue_red_flying_haste");
                let cast = Condition::InstantsSorceriesCastThisTurnAtLeast(1);
                conditional(d, BEGIN, cast, vec![], vec![g1(E::TokenOfGreatestSpellCast(def))]);
            },
        ),
        "Zimone, Infinite Analyst" => s(
            &[
                "The first spell you cast with {X} in its mana cost each turn costs {1} less to cast for each +1/+1 counter on Zimone.",
                "Whenever you cast your first spell with {X} in its mana cost each turn, put two +1/+1 counters on Zimone.",
            ],
            |d, _| {
                let per = W3cDAmount::Per(W3cDCount::PlusCountersOnSource, 1);
                let mut less = W3cDSpellCost::less(W3cDSpells::WithX, per);
                less.first_each_turn = true;
                d.mana_ext.w3c_d.spell_costs.push(less);
                let first_x = W3cCast { has_x: true, first: true, ..W3cCast::of(W3cKind::Any) };
                on(d, When::W3cC(W3cWhen::YouCast(first_x)), vec![], vec![Effect::CountersSelf { n: 2 }]);
            },
        ),
        "Auntie Ool, Cursewretch" => s(
            &[
                "Ward—Blight 2.",
                "Whenever one or more -1/-1 counters are put on a creature, draw a card if you control that creature. If you don't control it, its controller loses 1 life.",
            ],
            |d, _| {
                on(d, when(On::Ward), vec![], vec![g1(E::CounterUnlessBlight(2))]);
                on(d, when(On::MinusCountersPutOnCreature), vec![], vec![g1(E::DrawIfYoursElseLoseOne)]);
            },
        ),
        "Heroes in a Half Shell" => s(
            &[
                "Whenever one or more Mutants, Ninjas, and/or Turtles you control deal combat damage to a player, put a +1/+1 counter on each of those creatures and draw a card.",
            ],
            |d, _| on(d, When::W4cBatch(&HEROES), vec![], vec![g1(E::CounterOnEachOfThose), draw(1)]),
        ),
        "Shiko and Narset, Unified" => s(
            &[
                "Flurry — Whenever you cast your second spell each turn, copy that spell if it targets a permanent or player, and you may choose new targets for the copy. If you don't copy a spell this way, draw a card.",
            ],
            |d, _| flurry(d, vec![], vec![g1(E::CopySpellThatTargetsElseDraw)]),
        ),
        "Saheeli, Radiant Creator" => s(
            &[
                "Whenever you cast an Artificer or artifact spell, you get {E} .",
                "At the beginning of combat on your turn, you may pay {E}{E}{E}. When you do, create a token that's a copy of target permanent you control, except it's a 5/5 artifact creature in addition to its other types and has haste. Sacrifice it at the beginning of the next end step.",
            ],
            |d, _| {
                on(d, when(On::YouCastSubtypeOrArtifact("Artificer")), vec![], vec![Effect::Energy(1)]);
                let pay = W3cHEffect::MayPayEnergy { n: W3cHCount::Fixed(3), then: &[Effect::Reflexive(2)] };
                on(d, BEGIN, vec![], vec![Effect::LaneW3cH(pay)]);
                let copy = W3cTokens {
                    rider: Some(W3cRider(saheelis_copy)),
                    then: W3cThen::SacrificeAtEnd,
                    ..W3cTokens::of(W3cObjs::Slot(0))
                };
                let yours = Filter { controller: Controller::You, ..ANY_PERMANENT };
                on(d, When::Never, vec![yours], vec![copy.effect()]);
            },
        ),
        "Neyali, Suns' Vanguard" => s(
            &[
                "Attacking tokens you control have double strike.",
                "Whenever one or more tokens you control attack a player, exile the top card of your library. During any turn you attacked with a token, you may play that card.",
            ],
            |d, _| {
                static_on(d, Scope::YourAttackingTokens, false, Keywords::DOUBLE_STRIKE);
                let exile = vec![g1(E::ExileTopPlayableWhenTokensAttacked)];
                on(d, when(On::TokensAttackAPlayer), vec![], exile);
            },
        ),
        "Satya, Aetherflux Genius" => s(
            &[
                "Whenever Satya attacks, create a tapped and attacking token that's a copy of up to one other target nontoken creature you control. You get {E}{E} . At the beginning of the next end step, sacrifice that token unless you pay an amount of {E} equal to its mana value.",
            ],
            |d, _| {
                let copy = W3cTokens {
                    tapped: true,
                    attacking: W3cAttack::Choose,
                    ..W3cTokens::of(W3cObjs::Slot(0))
                };
                let other = Filter { other: true, nontoken: true, ..YOUR_CREATURE };
                let effects = vec![
                    g1(E::ForgetCreated),
                    copy.effect(),
                    g1(E::CreatedAtNextEndStep(1)),
                    Effect::Energy(2),
                ];
                d.triggers.push(Trigger { when: When::Attacks, ability: up_to(vec![other], effects) });
                on(d, When::Never, vec![], vec![g1(E::SacrificeUnlessPayEnergyManaValue)]);
            },
        ),
        "Pantlaza, Sun-Favored" => s(
            &["Whenever Pantlaza or another Dinosaur you control enters, you may discover X, where X is that creature's toughness. Do this only once each turn."],
            |d, _| {
                let effects = vec![
                    Effect::StopIfDoneThisTurn,
                    Effect::MayContinue,
                    Effect::MarkDoneThisTurn,
                    g1(E::DiscoverToughness),
                ];
                on(d, yours_enters("Dinosaur", false), vec![], effects);
            },
        ),
        "Clavileño, First of the Blessed" => s(
            &["Whenever you attack, target attacking Vampire that isn't a Demon becomes a Demon in addition to its other types. It gains \"When this creature dies, draw a card and create a tapped 4/3 white and black Vampire Demon creature token with flying.\""],
            |d, t| {
                let vampire = Filter {
                    attacking: true,
                    subtype: Some("Vampire"),
                    not_subtype: Some("Demon"),
                    ..CREATURE
                };
                on(d, When::YouAttack, vec![vampire], vec![g1(E::BecomesDemonGainsDies { slot: 0, trigger: 1 })]);
                let demon = W3cADo::TokensTapped { def: t.grown("vampire_demon_4_3_white_black_flying") };
                on(d, When::Never, vec![], vec![draw(1), W3cAEffect::Run(ONE, demon).effect()]);
            },
        ),
        "Admiral Brass, Unsinkable" => s(
            &[
                "When Admiral Brass enters, mill four cards.",
                "At the beginning of combat on your turn, you may return target Pirate creature card from your graveyard to the battlefield with a finality counter on it. It has base power and toughness 4/4. It gains haste until end of turn.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 4 }]);
                let pirate = Filter { subtype: Some("Pirate"), ..graveyard_cards(true, Controller::You) };
                let back = g1(E::ReturnWithFinality { slot: 0, power: 4, toughness: 4 });
                on(d, BEGIN, vec![pirate], vec![Effect::MayContinue, back]);
            },
        ),
        "Sidar Jabari of Zhalfir" => s(
            &[
                "Eminence — Whenever you attack with one or more Knights, if Sidar Jabari is in the command zone or on the battlefield, draw a card, then discard a card.",
                "Whenever Sidar Jabari deals combat damage to a player, return target Knight creature card from your graveyard to the battlefield.",
            ],
            |d, _| {
                let here = Condition::W4cGaps1If(If::InCommandZoneOrOnBattlefield);
                conditional(d, when(On::EminenceAttackWith("Knight")), here, vec![], vec![draw(1), discard(1)]);
                let knight = Filter { subtype: Some("Knight"), ..graveyard_cards(true, Controller::You) };
                on(d, When::DealsCombatDamageToPlayer, vec![knight], vec![Effect::Reanimate(0)]);
            },
        ),
        "Galadriel, Elven-Queen" => s(
            &["Will of the council — At the beginning of combat on your turn, if another Elf entered the battlefield under your control this turn, starting with you, each player votes for dominion or guidance. If dominion gets more votes, the Ring tempts you, then you put a +1/+1 counter on your Ring-bearer. If guidance gets more votes or the vote is tied, draw a card."],
            |d, _| {
                let elf = Condition::W4cGaps1If(If::AnotherEnteredThisTurn("Elf"));
                conditional(d, BEGIN, elf, vec![], vec![g1(E::CouncilOfDominion)]);
            },
        ),
        "Éowyn, Shieldmaiden" => s(
            &[
                "At the beginning of combat on your turn, if another Human entered the battlefield under your control this turn, create two 2/2 red Human Knight creature tokens with trample and haste. Then if you control six or more Humans, draw a card.",
            ],
            |d, t| {
                let human = Condition::W4cGaps1If(If::AnotherEnteredThisTurn("Human"));
                let six = g1(E::DrawIfYouControl { subtype: "Human", n: 6 });
                conditional(d, BEGIN, human, vec![], vec![token(t.human_knight_2_trample_haste, 2), six]);
            },
        ),
        "Osgir, the Reconstructor" => s(
            &[
                "{1}, Sacrifice an artifact: Target creature you control gets +2/+0 until end of turn.",
                "{X}, {T}, Exile an artifact card with mana value X from your graveyard: Create two tokens that are copies of the exiled card. Activate only as a sorcery.",
            ],
            |d, _| {
                let pump = Effect::Pump { slot: 0, power: 2, toughness: 0 };
                let n = activated(d, "{1}", false, vec![YOUR_CREATURE], vec![pump]);
                d.activated[n].sacrifice_artifact = true;
                let two = W3cTokens { n: W3cCount::N(2), ..W3cTokens::of(W3cObjs::Extra) };
                let n = activated(d, "{X}", true, vec![], vec![two.effect()]);
                d.activated[n].w4c_gaps1_exile_artifact_mv_x = true;
                d.activated[n].victim_in_extra = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Ghired, Conclave Exile" => s(
            &[
                "When Ghired enters, create a 4/4 green Rhino creature token with trample.",
                "Whenever Ghired attacks, populate. The token enters tapped and attacking.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![token(t.grown("rhino_4_4_green_trample"), 1)]);
                let populate = vec![g1(E::ForgetCreated), Effect::Populate, g1(E::CreatedEnterAttacking)];
                on(d, When::Attacks, vec![], populate);
            },
        ),
        "Leinore, Autumn Sovereign" => s(
            &["Coven — At the beginning of combat on your turn, put a +1/+1 counter on up to one target creature you control. Then if you control three or more creatures with different powers, draw a card."],
            |d, _| {
                let effects = vec![Effect::Counters { slot: 0, n: 1 }, g1(E::DrawIfCoven)];
                d.triggers.push(Trigger { when: BEGIN, ability: up_to(vec![YOUR_CREATURE], effects) });
            },
        ),
        // Horsemanship is lane restrict's rule (bolt-core/src/game/w4c_restrict.rs).
        "Lu Xun, Scholar General" => s(
            &["Horsemanship", "Whenever Lu Xun deals damage to an opponent, you may draw a card."],
            |d, _| {
                let riders = W4cRestrictRule::Horsemanship(W4cRestrictWho::THIS);
                d.mana_ext.w4c_restrict.rules.push((W4cRestrictWhen::Always, riders));
                on(d, When::DealsDamageToOpponent, vec![], vec![Effect::MayContinue, draw(1)]);
            },
        ),
        // ---- spells ----
        "Scrap Mastery" => s(
            &["Each player exiles all artifact cards from their graveyard, then sacrifices all artifacts they control, then puts all cards they exiled this way onto the battlefield."],
            |d, _| spell(d, vec![], vec![g1(E::ExileAndReturnArtifacts)]),
        ),
        "Grip of Phyresis" => s(
            &["Gain control of target Equipment, then create a 0/0 black Phyrexian Germ creature token and attach that Equipment to it."],
            |d, t| {
                let equipment = Filter { subtype: Some("Equipment"), ..ANY_PERMANENT };
                spell(d, vec![equipment], vec![g1(E::TakeEquipmentOntoToken { slot: 0, def: t.germ })]);
            },
        ),
        "Ancient Excavation" => s(
            &[
                "Draw cards equal to the number of cards in your hand, then discard a card for each card drawn this way.",
                "Basic landcycling {2}",
            ],
            |d, _| {
                spell(d, vec![], vec![g1(E::DrawHandSizeThenDiscardDrawn)]);
                let land = search(SearchFor::BasicLand, SearchTo::Hand);
                let n = activated(d, "{2}", false, vec![], vec![land]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        _ => None,
    }
}

/// The cards of this lane, for the text test in lib.rs.
pub const W4_C_GAPS1_SCRIPTED: &[&str] = &[
    "Commander Spock",
    "The Borg Queen",
    "Worf, Defiant Commander",
    "Jace, Multiverse Architect",
    "Captain America, Team Leader",
    "Invisible Woman",
    "Dina, Essence Brewer",
    "Quintorius, History Chaser",
    "Rootha, Mastering the Moment",
    "Zimone, Infinite Analyst",
    "Auntie Ool, Cursewretch",
    "Heroes in a Half Shell",
    "Shiko and Narset, Unified",
    "Saheeli, Radiant Creator",
    "Neyali, Suns' Vanguard",
    "Satya, Aetherflux Genius",
    "Pantlaza, Sun-Favored",
    "Clavileño, First of the Blessed",
    "Admiral Brass, Unsinkable",
    "Sidar Jabari of Zhalfir",
    "Galadriel, Elven-Queen",
    "Éowyn, Shieldmaiden",
    "Osgir, the Reconstructor",
    "Ghired, Conclave Exile",
    "Leinore, Autumn Sovereign",
    "Lu Xun, Scholar General",
    "Scrap Mastery",
    "Grip of Phyresis",
    "Ancient Excavation",
];
