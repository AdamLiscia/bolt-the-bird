//! Cards push 4 core, lane set3: cards whose engine pieces and tokens came from other lanes (phases,
//! dietrig, copy2, castcost, cond, tokens). Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_set3.rs.

use super::*;
use bolt_core::effect::{W4cCopy2Effect, W4cCopy2When};
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAWhat, W3cAWho};
use bolt_core::{
    LpBEffect, W4cAddcostEffect, W4cCond, W4cCondCount, W4cCondWho, W4cDrEffect, W4cP1Effect, W4cP1Event,
    W4cP1Return, W4cP1Was, W4cP1When, W4cP1Who, W4cP1Whose, W4cPhasesAmount, W4cPhasesEffect,
};

const fn create(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

/// Tokens exiled at the beginning of the next end step: the effect that makes them, the exile being the
/// trigger this adds. A token's X/X is `xx`.
fn until_next_end(d: &mut CardDef, def: usize, n: W4cPhasesAmount, xx: Option<W4cPhasesAmount>) -> Effect {
    d.mana_ext.w4c_phases.card = true;
    let trigger = d.triggers.len();
    let exile = Effect::LaneW4cPhases(W4cPhasesEffect::ExileNotedTokens);
    on(d, When::Never, vec![], vec![exile]);
    Effect::LaneW4cPhases(W4cPhasesEffect::TokensExiledNextEnd { def, n, xx, trigger })
}

/// "[When], if [condition], [effects]."
fn on_when(d: &mut CardDef, w: When, c: &'static W4cCond, effects: Vec<Effect>) {
    on(d, w, vec![], effects);
    d.triggers.last_mut().expect("just added").ability.condition = Some(Condition::W4cCond(c));
}

/// Devotion to white and black of at least seven.
const SEVEN_WHITE_BLACK: W4cCond = W4cCond::AtLeast(
    W4cCondWho::You,
    W4cCondCount::Devotion([true, false, true, false, false]),
    7,
);
const SIX_POWER: W4cCond = W4cCond::SourcePowerAtLeast(6);

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Manaform Hellkite" => s(
            &["Whenever you cast a noncreature spell, create an X/X red Dragon Illusion creature token with flying and haste, where X is the amount of mana spent to cast that spell. Exile that token at the beginning of the next end step."],
            |d, t| {
                let def = t.grown("dragon_illusion_x_red_flying_haste");
                let spent = W4cPhasesAmount::ManaSpentOnTriggeringSpell;
                let dragon = until_next_end(d, def, W4cPhasesAmount::Fixed(1), Some(spent));
                on(d, When::YouCastNoncreatureManaSpent, vec![], vec![dragon]);
            },
        ),
        "Elemental Mastery" => s(
            &[
                "Enchant creature",
                "Enchanted creature has \"{T}: Create X 1/1 red Elemental creature tokens with haste, where X is this creature's power. Exile them at the beginning of the next end step.\"",
            ],
            |d, t| {
                d.aura = true;
                spell(d, vec![CREATURE], vec![]);
                d.mana_ext.w4c_phases.remembers_attached = true;
                let def = t.grown("elemental_1_1_red_haste");
                let elementals = until_next_end(d, def, W4cPhasesAmount::GrantedToPower, None);
                let n = activated(d, "", false, vec![], vec![elementals]);
                d.activated[n].granted_to_attached = true;
                d.activated[n].tap_attached = true; // {T}: the enchanted creature taps
            },
        ),
        "Rampart Architect" => s(
            &[
                "Whenever this creature enters or attacks, create a 1/3 white Wall creature token with defender.",
                "Whenever a creature you control with defender dies, you may search your library for a basic land card, put that card onto the battlefield tapped, then shuffle.",
            ],
            |d, t| {
                let wall = create(t.grown("wall_1_3_white_defender"), 1);
                on(d, When::Enters, vec![], vec![wall]);
                on(d, When::Attacks, vec![], vec![wall]);
                const DEFENDER: &[W4cP1Was] = &[W4cP1Was::Creature, W4cP1Was::HadKeywords(Keywords::DEFENDER)];
                let dies = W4cP1When::new(W4cP1Event::Dies, W4cP1Who::Any, W4cP1Whose::You, DEFENDER);
                let find = search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true });
                may(d, When::LaneW4cP1(dies), vec![], vec![find]);
            },
        ),
        "Oni-Cult Anvil" => s(
            &[
                "Whenever one or more artifacts you control leave the battlefield during your turn, create a 1/1 colorless Construct artifact creature token. This ability triggers only once each turn.",
                "{T}, Sacrifice an artifact: This artifact deals 1 damage to each opponent. You gain 1 life.",
            ],
            |d, t| {
                let leaves = W4cP1When::new(W4cP1Event::Leaves, W4cP1Who::Any, W4cP1Whose::You, &[W4cP1Was::Artifact])
                    .your_turn()
                    .once_each_turn();
                let construct = create(t.grown("construct_1_1_artifact"), 1);
                on(d, When::LaneW4cP1(leaves), vec![], vec![construct]);
                let gain = Effect::GainLife { who: Who::You, n: 1 };
                let n = activated(d, "", true, vec![], vec![damage(1, Recipient::EachOpponent), gain]);
                d.activated[n].sacrifice_artifact = true;
            },
        ),
        "Sorin, Lord of Innistrad" => s(
            &[
                "+1: Create a 1/1 black Vampire creature token with lifelink.",
                "\u{2212}2: You get an emblem with \"Creatures you control get +1/+0.\"",
                "\u{2212}6: Destroy up to three target creatures and/or other planeswalkers. Return each card put into a graveyard this way to the battlefield under your control.",
            ],
            |d, t| {
                let vampire = create(t.grown("vampire_1_1_black_lifelink"), 1);
                loyalty(d, 1, Ability::new(vec![], vec![vampire]));
                loyalty(d, -2, Ability::new(vec![], vec![Effect::Emblem(EmblemKind::W4cDrPlusPower(1))]));
                let target = Filter {
                    players: false,
                    creatures: true,
                    planeswalkers: true,
                    w4c_set3_other_planeswalker: true,
                    ..Filter::ANY
                };
                let effects = vec![
                    Effect::LaneW4cP1(W4cP1Effect::DestroyTargets),
                    Effect::LaneW4cDr(W4cDrEffect::ReturnEachThisWay(W4cP1Return::YOURS)),
                ];
                loyalty(d, -6, up_to(vec![target; 3], effects));
            },
        ),
        // Lane copy2's script, which waited for the token.
        "Frontline Heroism" => s(
            &[
                "When this enchantment enters, create a 1/1 red Soldier creature token with haste.",
                "Whenever you cast a spell that targets only a single creature you control, create a 1/1 red Soldier creature token with haste, then copy that spell. The copy targets that token.",
            ],
            |d, t| {
                let soldier = create(t.grown("soldier_1_1_red_haste"), 1);
                on(d, When::Enters, vec![], vec![soldier]);
                let copy = Effect::LaneW4cCopy2(W4cCopy2Effect::CopyThatSpellOntoCreated);
                on(d, When::W4cCopy2(W4cCopy2When::CastTargetingOneOfYours), vec![], vec![soldier, copy]);
            },
        ),
        // Lane copy2's script, which waited for the token.
        "Wort, the Raidmother" => s(
            &[
                "When Wort enters, create two 1/1 red and green Goblin Warrior creature tokens.",
                "Each red or green instant or sorcery spell you cast has conspire.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![create(t.grown("goblin_warrior_1_1_red_green"), 2)]);
                d.gr_pc.w4c_copy2.grants_conspire = true;
            },
        ),
        // Lane castcost's script, which waited for the token.
        "Formless Genesis" => s(
            &[
                "Changeling",
                "Create an X/X colorless Shapeshifter creature token with changeling and deathtouch, where X is the number of land cards in your graveyard.",
                "Retrace",
            ],
            |d, t| {
                let lands = W3cACount::Cards(W3cAWho::You, W3cAWhat::LAND);
                let token = W3cADo::TokenXx { def: t.grown("shapeshifter_x_changeling_deathtouch") };
                spell(d, vec![], vec![W3cAEffect::Run(lands, token).effect()]);
                d.changeling = true;
                d.mana_ext.retrace = true;
            },
        ),
        // Lane castcost's script, which waited for the token.
        "Adipose Offspring" => s(
            &[
                "Emerge {5}{W}",
                "When this creature enters, create a 2/2 white Alien creature token. If this creature's emerge cost was paid, instead create X of those tokens, where X is the sacrificed creature's toughness.",
            ],
            |d, t| {
                d.mana_ext.w4c_addcost.castcost.emerge = Some(ManaCost::parse("{5}{W}").expect("cost"));
                let def = t.grown("alien_2_2_white");
                let aliens = Effect::LaneW4cAddcost(W4cAddcostEffect::CreateTokenOrToughnessIfEmerged { def });
                on(d, When::Enters, vec![], vec![aliens]);
            },
        ),
        "Angelic Sell-Sword" => s(
            &[
                "Whenever this creature or another nontoken creature you control enters, create a 1/1 red Mercenary creature token with \"{T}: Target creature you control gets +1/+0 until end of turn. Activate only as a sorcery.\"",
                "Whenever this creature attacks, if its power is 6 or greater, draw a card.",
            ],
            |d, t| {
                let mercenary = create(t.grown("mercenary_1_1_red_pump"), 1);
                on(d, When::Enters, vec![], vec![mercenary]);
                on(d, When::AnotherNontokenCreatureYouControlEnters, vec![], vec![mercenary]);
                on_when(d, When::Attacks, &SIX_POWER, vec![draw(1)]);
                d.mana_ext.w4c_cond.card = true; // its last known power
            },
        ),
        "March of the Canonized" => s(
            &[
                "When this enchantment enters, create X 1/1 white Vampire creature tokens with lifelink.",
                "At the beginning of your upkeep, if your devotion to white and black is seven or greater, create a 4/3 white and black Vampire Demon creature token with flying.",
            ],
            |d, t| {
                let vampires = Effect::LaneLpB(LpBEffect::CreateTokensSourceX(t.vampire_lifelink));
                on(d, When::Enters, vec![], vec![vampires]);
                let demon = create(t.grown("vampire_demon_4_3_white_black_flying"), 1);
                on_when(d, When::Upkeep { your_turn_only: true }, &SEVEN_WHITE_BLACK, vec![demon]);
            },
        ),
        _ => None,
    }
}

/// Every card this lane scripts.
pub const W4_C_SET3_SCRIPTED: &[&str] = &[
    "Manaform Hellkite",
    "Elemental Mastery",
    "Rampart Architect",
    "Oni-Cult Anvil",
    "Sorin, Lord of Innistrad",
    "Frontline Heroism",
    "Wort, the Raidmother",
    "Formless Genesis",
    "Adipose Offspring",
    "Angelic Sell-Sword",
    "March of the Canonized",
];
