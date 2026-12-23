//! Cards push 4, engine lane fight2: precon cards with attack and block rules
//! (bolt-core/src/game/w4c_fight2.rs, w4c_restrict.rs, w4c_restrict2.rs). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/w4_c_fight2.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{
    LpPdCheck, W3cAttack, W3cBAct, W3cBEffect, W3cBWho, W3cCount, W3cObjs, W3cThen, W3cTokens,
};
use bolt_core::{
    LpPEffect, W4cFight2Effect as Fight, W4cRestrictBlockers as By, W4cRestrictEffect,
    W4cRestrictGoal as Goal, W4cRestrictOn as OnWhat, W4cRestrictRule as Rule, W4cRestrictUntil as Until,
    W4cRestrictWhen as RuleWhen, W4cRestrictWhich as Which, W4cRestrictWho as These, W4cRestrictWhom as Whom,
    W4cRestrictWhose as Whose,
};

/// A static ability: the rule holds while the permanent is on the battlefield.
fn rule(d: &mut CardDef, r: Rule) {
    d.mana_ext.w4c_restrict.rules.push((RuleWhen::Always, r));
}

fn fight(e: Fight) -> Effect {
    Effect::LaneW4cRestrict(W4cRestrictEffect::Fight2(e))
}

/// "The active player may pay. If they don't, `otherwise`."
fn they_pay_or(act: W3cBAct, otherwise: Effect) -> Effect {
    Effect::LaneW3cB(W3cBEffect::May {
        who: W3cBWho::ActivePlayer,
        act,
        then: &[],
        otherwise: vec![otherwise].leak(),
    })
}

/// A rule for the rest of the turn.
fn this_turn(rule: Rule) -> Effect {
    Effect::LaneW4cRestrict(W4cRestrictEffect::Rule {
        rule,
        on: OnWhat::Nothing,
        until: Until::EndOfTurn,
    })
}

const OPPONENT: Filter = Filter {
    controller: Controller::Opponent,
    ..Filter::PLAYER
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Shielding Plax" => s(
            &[
                "Enchant creature",
                "When this Aura enters, draw a card.",
                "Enchanted creature can't be the target of spells or abilities your opponents control.",
            ],
            |d, _| {
                d.aura = true;
                spell(d, vec![CREATURE], vec![]);
                on(d, When::Enters, vec![], vec![draw(1)]);
                rule(d, Rule::CantBeYourOpponentsTarget(These::all(Whose::Attached)));
            },
        ),
        "Angler Turtle" => s(&["Creatures your opponents control attack each combat if able."], |d, _| {
            rule(d, Rule::MustAttack(These::OPPONENTS, Goal::Any));
        }),
        "Shifting Sliver" => s(&["Slivers can't be blocked except by Slivers."], |d, _| {
            let slivers = These::that(Whose::Anyone, Which::Subtype("Sliver"));
            rule(d, Rule::CantBeBlockedBy(slivers, By::NotSubtype("Sliver")));
        }),
        "Deluxe Dragster" => s(
            &[
                "This Vehicle can't be blocked except by Vehicles.",
                "Whenever this Vehicle deals combat damage to a player, you may cast target instant or sorcery card from that player's graveyard without paying its mana cost. If that spell would be put into a graveyard, exile it instead.",
                "Crew 2",
            ],
            |d, _| {
                rule(d, Rule::CantBeBlockedBy(These::THIS, By::NotSubtype("Vehicle")));
                let card = Filter {
                    instant_or_sorcery: true,
                    mp_that_player: true,
                    ..graveyard_cards(false, Controller::Opponent)
                };
                let cast = Effect::LaneLpP(LpPEffect::MayCastSlotFreeExiledAfter(0));
                on(d, When::DealsCombatDamageToPlayer, vec![card], vec![cast]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        "Willie Lumpkin, Postman" => s(
            &[
                "Willie Lumpkin can't be blocked.",
                "Whenever Willie Lumpkin deals combat damage to an opponent, you draw a card and that player may draw a card. If they do, that player can't attack you or permanents you control during their next turn.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
                let mail = vec![draw(1), fight(Fight::ThatPlayerMayDraw), fight(Fight::CantAttackYouIfDrew)];
                on(d, When::DealsCombatDamageToPlayer, vec![], mail);
            },
        ),
        "Trench Behemoth" => s(
            &[
                "Return a land you control to its owner's hand: Untap this creature. It gains hexproof until end of turn.",
                "Landfall — Whenever a land you control enters, target creature an opponent controls attacks during its controller's next combat phase if able.",
            ],
            |d, _| {
                let hide = vec![Effect::UntapSelf, Effect::GrantSelf { keywords: Keywords::HEXPROOF }];
                let n = activated(d, "", false, vec![], hide);
                d.activated[n].return_land = true;
                on(d, When::LandYouControlEnters, vec![OPP_CREATURE], vec![fight(Fight::AttacksNextCombat(0))]);
            },
        ),
        "Call for Aid" => s(
            &["Gain control of all creatures target opponent controls until end of turn. Untap those creatures. They gain haste until end of turn. You can't attack that player this turn. You can't sacrifice those creatures this turn."],
            |d, _| spell(d, vec![OPPONENT], vec![fight(Fight::BorrowTheirCreatures(0))]),
        ),
        "Speed, Young Avenger" => s(
            &[
                "Whenever you cast a noncreature spell, you may pay {1}. When you do, target creature with haste can't be blocked this turn except by creatures with haste.",
            ],
            |d, _| {
                let hasty = Filter { lp_pd_check: LpPdCheck::W4cFight2Haste, ..CREATURE };
                let run = Effect::LaneW4cRestrict(W4cRestrictEffect::Rule {
                    rule: Rule::CantBeBlockedBy(These::THIS, By::Without(Keywords::HASTE)),
                    on: OnWhat::Slot(0),
                    until: Until::EndOfTurn,
                });
                let n = d.triggers.len() + 1;
                let pay = Effect::MayPay(ManaCost::parse("{1}").expect("cost"));
                on(d, When::YouCastNoncreature, vec![], vec![pay, Effect::Reflexive(n)]);
                on(d, When::Never, vec![hasty], vec![run]);
            },
        ),
        "Leitmotif Composer" => s(
            &[
                "Whenever this creature deals combat damage to a player, draw a card.",
                "Whenever you cast an instant or sorcery spell with mana value 5 or greater, create a token that's a copy of this creature.",
                "{2}{U}: Creatures named Leitmotif Composer can't be blocked this turn.",
            ],
            |d, _| {
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
                let copy = W3cTokens::of(W3cObjs::Source).effect();
                on(d, When::W4cFight2YouCastInstantOrSorceryMvAtLeast(5), vec![], vec![copy]);
                let named = These::that(Whose::Anyone, Which::Named("Leitmotif Composer"));
                activated(d, "{2}{U}", false, vec![], vec![this_turn(Rule::CantBeBlockedBy(named, By::Any))]);
            },
        ),
        "Onakke Oathkeeper" => s(
            &[
                "Creatures can't attack planeswalkers you control unless their controller pays {1} for each creature they control that's attacking a planeswalker you control.",
                "{4}{W}{W}, Exile this card from your graveyard: Return target planeswalker card from your graveyard to the battlefield.",
            ],
            |d, _| {
                rule(d, Rule::AttackTaxWalkers(1));
                let card = Filter {
                    lp_pd_check: LpPdCheck::W4cFight2PlaneswalkerCard,
                    ..graveyard_cards(false, Controller::You)
                };
                let n = activated(d, "{4}{W}{W}", false, vec![card], vec![Effect::Reanimate(0)]);
                d.activated[n].from_graveyard = true;
                d.activated[n].exile_self = true;
            },
        ),
        "Champions of Minas Tirith" => s(
            &[
                "When this creature enters, you become the monarch.",
                "At the beginning of combat on each opponent's turn, if you're the monarch, that opponent may pay {X}, where X is the number of cards in their hand. If they don't, they can't attack you this combat.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                let barred = fight(Fight::ActiveCantAttackYouThisCombat);
                let toll = they_pay_or(W3cBAct::PayGenericActivePlayersHand, barred);
                let when = Condition::W4cFight2MonarchOnOpponentsTurn;
                conditional(d, When::BeginCombatEachTurn, when, vec![], vec![toll]);
            },
        ),
        "Overencumbered" => s(
            &[
                "Enchant opponent",
                "When this Aura enters, enchanted opponent creates a Clue token, a Food token, and a Junk token.",
                "At the beginning of combat on enchanted opponent's turn, that player may pay {1} for each artifact they control. If they don't, creatures can't attack this combat.",
            ],
            |d, t| {
                d.aura = true;
                spell(d, vec![OPPONENT], vec![]);
                d.mana_ext.w4c_restrict.effects = true;
                let junk: &'static [usize] = vec![t.clue, t.food, t.grown("junk")].leak();
                on(d, When::Enters, vec![], vec![fight(Fight::EnchantedPlayerCreates(junk))]);
                let stuck = fight(Fight::ThisCombat(Rule::CantAttack(These::ANYONES, Whom::Anyone)));
                let toll = they_pay_or(W3cBAct::PayGenericActivePlayersArtifacts, stuck);
                let when = Condition::W4cFight2EnchantedPlayersTurn;
                conditional(d, When::BeginCombatEachTurn, when, vec![], vec![toll]);
            },
        ),
        "Nils, Discipline Enforcer" => s(
            &[
                "At the beginning of your end step, for each player, put a +1/+1 counter on up to one target creature that player controls.",
                "Each creature with one or more counters on it can't attack you or planeswalkers you control unless its controller pays {X}, where X is the number of counters on that creature.",
            ],
            |d, _| {
                let targets = per_player(CREATURE, bolt_core::LpPdSlot::EachUpTo);
                let ability = up_to(targets, per_slot(CREATURE, |slot| Effect::Counters { slot, n: 1 }));
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: true }, ability });
                rule(d, Rule::AttackTaxPerCounter(These::that(Whose::Anyone, Which::WithCounter)));
            },
        ),
        "Goblin Cadets" => s(
            &["Whenever this creature blocks or becomes blocked, target opponent gains control of it."],
            |d, _| {
                for when in [When::Blocks, When::BecomesBlocked] {
                    on(d, when, vec![OPPONENT], vec![fight(Fight::SlotPlayerGainsSource(0))]);
                }
            },
        ),
        "Berserker's Frenzy" => s(
            &[
                "Cast this spell only before combat or during combat before blockers are declared.",
                "Roll two d20 and ignore the lower roll.",
                "1\u{2014}14 | Choose any number of creatures. They block this turn if able.",
                "15\u{2014}20 | You choose which creatures block this turn and how those creatures block.",
            ],
            |d, _| {
                d.mana_ext.w4c_restrict.effects = true;
                d.mana_ext.w4c_restrict.cast_before_blocks = true;
                let low: &'static [Effect] = vec![fight(Fight::ChooseCreaturesToBlock)].leak();
                let high: &'static [Effect] = vec![this_turn(Rule::YouChooseOpponentsBlocks)].leak();
                let rows: &'static [(u32, &'static [Effect])] = vec![(1, low), (15, high)].leak();
                let roll = bolt_core::game::w3c_g::W3cGEffect::RollTwoHigher { sides: 20, rows };
                spell(d, vec![], vec![Effect::LaneW3cG(roll)]);
            },
        ),
        "Nacatl War-Pride" => s(
            &[
                "This creature must be blocked by exactly one creature if able.",
                "Whenever this creature attacks, create X tokens that are copies of it and that are tapped and attacking, where X is the number of creatures defending player controls. Exile the tokens at the beginning of the next end step.",
            ],
            |d, _| {
                rule(d, Rule::BlockedByExactlyOne(These::THIS));
                let copies = W3cTokens {
                    n: W3cCount::DefendersCreatures,
                    tapped: true,
                    attacking: W3cAttack::Choose,
                    then: W3cThen::ExileAtEnd,
                    ..W3cTokens::of(W3cObjs::Source)
                };
                on(d, When::Attacks, vec![], vec![copies.effect()]);
            },
        ),
        "Teyo, Geometric Tactician" => s(
            &[
                "When Teyo enters, create a 0/4 white Wall creature token with defender and flying.",
                "+1: You and target opponent each draw a card.",
                "\u{2212}2: Choose left or right. Until your next turn, each player may attack only the nearest opponent in the last chosen direction and planeswalkers controlled by that opponent.",
            ],
            |d, t| {
                d.mana_ext.w4c_restrict.effects = true;
                let wall = t.grown("wall_0_4_white_defender_flying");
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: wall, n: 1 }]);
                loyalty(d, 1, Ability::new(vec![OPPONENT], vec![draw(1), Effect::Draw { who: Who::TargetPlayer(0), n: 1 }]));
                loyalty(d, -2, Ability::new(vec![], vec![fight(Fight::ChooseDirection)]));
            },
        ),
        _ => None,
    }
}

/// Every card this module scripts, for the reports and the load check.
pub const W4_C_FIGHT2_SCRIPTED: &[&str] = &[
    "Shielding Plax",
    "Angler Turtle",
    "Shifting Sliver",
    "Deluxe Dragster",
    "Willie Lumpkin, Postman",
    "Trench Behemoth",
    "Call for Aid",
    "Speed, Young Avenger",
    "Leitmotif Composer",
    "Onakke Oathkeeper",
    "Champions of Minas Tirith",
    "Overencumbered",
    "Nils, Discipline Enforcer",
    "Goblin Cadets",
    "Berserker's Frenzy",
    "Nacatl War-Pride",
    "Teyo, Geometric Tactician",
];
