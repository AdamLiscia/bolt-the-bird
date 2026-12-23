//! Cards push 4, engine lane ones2: precon cards that each need one small piece of their own
//! (bolt-core/src/game/w4c_ones2.rs). Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_ones2.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpHEffect, LpPdCheck, SubsystemEffect, W4cOnes2Effect as One, W4cOnes2When};
use bolt_core::{W4cBecome, W4cTypeEffect, W4cTypeWho};
use bolt_core::{W4cControlCheck, W4cControlTo as To, W4cControlUntil as Until};
use bolt_core::{W4cControlDo as Do, W4cControlEffect as Ctl, W4cControlWhat as What};
use bolt_core::{
    W4cRestrictEffect, W4cRestrictGoal, W4cRestrictOn, W4cRestrictRule, W4cRestrictUntil, W4cRestrictWho,
};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

fn lane(e: One) -> Effect {
    Effect::LaneW4cOnes2(e)
}

/// "When this enchantment enters, it becomes an Aura with enchant creature. Manifest the top card of
/// your library and attach this enchantment to it. Enchanted creature has [keywords]."
fn aura_on_manifested(d: &mut CardDef, keywords: Keywords) {
    uses(d);
    d.mana_ext.w4c_facedown.card = true;
    on(d, When::Enters, vec![], vec![lane(One::BecomeAuraOnManifested)]);
    attached(d, false, 0, 0, keywords);
}

fn gain(what: What, to: To, until: Until) -> Effect {
    Effect::LaneW4cControl(Ctl::Gain { what, to, until })
}

fn rule(rule: W4cRestrictRule, on: W4cRestrictOn, until: W4cRestrictUntil) -> Effect {
    Effect::LaneW4cRestrict(W4cRestrictEffect::Rule { rule, on, until })
}

/// Daybound in front, nightbound on the back face, which it returns.
fn daybound(d: &mut CardDef) -> &mut CardDef {
    uses(d);
    d.mana_ext.w4c_ones2.daybound = true;
    let back = d.back.as_mut().expect("a double-faced card");
    back.mana_ext.w4c_ones2.nightbound = true;
    back
}

/// A card with this lane's hooks (it turns them on in a game).
fn uses(d: &mut CardDef) {
    d.mana_ext.w4c_ones2.uses = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Boggart Cursecrafter's trigger, for two types.
        "Curzon Dax, Bound by Blood" => s(
            &[
                "Whenever another Klingon or Warrior you control dies, Curzon Dax deals 1 damage to each opponent.",
                "When Curzon Dax dies, you may put a creature card with mana value 3 or less from your hand onto the battlefield.",
            ],
            |d, _| {
                d.lp_pb.another_dies_subtypes = Some(&["Klingon", "Warrior"]);
                on(d, When::LpPbAnotherSubtypeDies, vec![], vec![damage(1, Recipient::EachOpponent)]);
                on(d, When::Dies, vec![], vec![lane(One::MayPutCreatureFromHandMvAtMost(3))]);
            },
        ),
        "Nurgle's Conscription" => s(
            &["Put target creature card from an opponent's graveyard onto the battlefield tapped under your control, then exile that player's graveyard."],
            |d, _| {
                let effects = vec![Effect::ReanimateTapped(0), lane(One::ExileGraveyardOfOwner(0))];
                spell(d, vec![graveyard_cards(true, Controller::Opponent)], effects);
            },
        ),
        "Trial // Error" => s(
            &[
                "Return all creatures blocking or blocked by target creature to their owner's hand.",
                "Split: Counter target multicolored spell.",
            ],
            |d, _| {
                spell(d, vec![CREATURE], vec![lane(One::BounceBlockingOrBlockedBy(0))]);
                let multicolored = Filter { lp_pd_check: LpPdCheck::Multicolored, ..SPELL };
                omen(d, Ability::new(vec![multicolored], vec![Effect::Counter(0)]));
            },
        ),
        // The second ability is the card's own, beside the one every monarch has (CR 724.2).
        "Archivist of Gondor" => s(
            &[
                "When your commander deals combat damage to a player, if there is no monarch, you become the monarch.",
                "At the beginning of the monarch's end step, that player draws a card.",
            ],
            |d, _| {
                uses(d);
                let hits = When::W4cOnes2(W4cOnes2When::YourCommanderHitsPlayer);
                on(d, hits, vec![], vec![lane(One::BecomeMonarchIfNone)]);
                let end = When::W4cOnes2(W4cOnes2When::MonarchsEndStep);
                on(d, end, vec![], vec![Effect::Draw { who: Who::ActivePlayer, n: 1 }]);
            },
        ),
        "Molten Disaster" => s(
            &[
                "Kicker {R}",
                "If this spell was kicked, it has split second.",
                "Molten Disaster deals X damage to each creature without flying and each player.",
            ],
            |d, _| {
                uses(d);
                d.mana_ext.multikicker = ManaCost::parse("{R}");
                d.mana_ext.w4c_ones2.kicked_once_with_x = true;
                d.mana_ext.w4c_ones2.kicked_split_second = true;
                let creatures = Effect::DamageX { to: Recipient::EachCreature { without_flying: true } };
                spell(d, vec![], vec![creatures, Effect::DamageX { to: Recipient::EachPlayer }]);
            },
        ),
        "Flood of Tears" => s(
            &["Return all nonland permanents to their owners' hands. If you return four or more nontoken permanents you control this way, you may put a permanent card from your hand onto the battlefield."],
            |d, _| {
                let effects = vec![lane(One::BounceAllNonlandIfYoursAtLeast(4)), Effect::PermanentsFromHandUpTo(1)];
                spell(d, vec![], effects);
            },
        ),
        "Day of the Dragons" => s(
            &[
                "When this enchantment enters, exile all creatures you control. Then create that many 5/5 red Dragon creature tokens with flying.",
                "When this enchantment leaves the battlefield, sacrifice all Dragons you control. Then return the exiled cards to the battlefield under your control.",
            ],
            |d, t| {
                uses(d);
                on(d, When::Enters, vec![], vec![lane(One::ExileYourCreaturesCreateThatMany(t.red_dragon_5))]);
                let back = vec![lane(One::SacrificeAllYours("Dragon")), lane(One::ReturnLinked { yours: true })];
                on(d, When::LeavesBattlefield, vec![], back);
            },
        ),
        "Wren's Run Packmaster" => s(
            &[
                "Champion an Elf",
                "{2}{G}: Create a 2/2 green Wolf creature token.",
                "Wolves you control have deathtouch.",
            ],
            |d, t| {
                uses(d);
                on(d, When::Enters, vec![], vec![lane(One::Champion("Elf"))]);
                on(d, When::LeavesBattlefield, vec![], vec![lane(One::ReturnLinked { yours: false })]);
                let wolf = Effect::CreateToken { who: Who::You, def: t.wolf_green, n: 1 };
                activated(d, "{2}{G}", false, vec![], vec![wolf]);
                static_on(d, Scope::OtherYourSubtype("Wolf"), false, Keywords::DEATHTOUCH);
                static_on(d, Scope::This, false, Keywords::DEATHTOUCH);
                let own = d.statics.last_mut().expect("just added");
                own.condition = Some(StaticCondition::W4cOnes2SourceIs("Wolf"));
            },
        ),
        "Trade Secrets" => s(
            &["Target opponent draws two cards, then you draw up to four cards. That opponent may repeat this process as many times as they choose."],
            |d, _| spell(d, vec![OPPONENT], vec![lane(One::TradeSecrets(0))]),
        ),
        // Trigger 0 is the "whenever": one for each card drawn, its target picked at random.
        "Explosion of Riches" => s(
            &["Draw a card, then each other player may draw a card. Whenever a card is drawn this way, Explosion of Riches deals 5 damage to target opponent chosen at random from among your opponents."],
            |d, _| {
                spell(d, vec![], vec![lane(One::EachMayDraw), lane(One::TriggerPerCardDrawn)]);
                on(d, When::Never, vec![OPPONENT], vec![damage(5, Recipient::Target(0))]);
                d.lp_pb.w3c_g.random_targets = &[0];
            },
        ),
        "Archon of Valor's Reach" => s(
            &[
                "As this creature enters, choose artifact, enchantment, instant, sorcery, or planeswalker.",
                "Players can't cast spells of the chosen type.",
            ],
            |d, _| {
                uses(d);
                d.mana_ext.w4c_ones2.nobody_casts_chosen_type = true;
            },
        ),
        "Archfiend of Spite" => s(
            &[
                "Whenever a source an opponent controls deals damage to this creature, that source's controller loses that much life unless they sacrifice that many permanents of their choice.",
                "Madness {3}{B}{B}",
            ],
            |d, _| {
                uses(d);
                let hurt = When::W4cOnes2(W4cOnes2When::DealtDamageByOpponentsSource);
                on(d, hurt, vec![], vec![lane(One::ControllerLosesLifeOrSacrifices)]);
                d.mana_ext.madness = ManaCost::parse("{3}{B}{B}");
                on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
            },
        ),
        "Altar of the Pantheon" => s(
            &[
                "Your devotion to each color and each combination of colors is increased by one.",
                "{T}: Add one mana of any color. If you control a God, a Demigod, or a legendary enchantment, you gain 1 life.",
            ],
            |d, _| {
                uses(d);
                d.mana = Some(ManaSource::of(&Color::ALL));
                d.mana_ext.w4c_ones2.pantheon = true;
            },
        ),
        // The search (`Effect::Search`, older than this lane) puts each card it finds onto the battlefield
        // in turn, then shuffles once. By CR 603.6a they enter together: with Elesh Norn, Mother of
        // Machines found after another Praetor, that one's enters ability should trigger twice too.
        "Realmbreaker, the Invasion Tree" => s(
            &[
                "{2}, {T}: Target opponent mills three cards. Put a land card from their graveyard onto the battlefield tapped under your control. It gains \"If this land would leave the battlefield, exile it instead of putting it anywhere else.\"",
                "{10}, {T}, Sacrifice Realmbreaker: Search your library for any number of Praetor cards, put them onto the battlefield, then shuffle.",
            ],
            |d, _| {
                uses(d);
                let mill = Effect::Mill { who: Who::TargetPlayer(0), n: 3 };
                activated(d, "{2}", true, vec![OPPONENT], vec![mill, lane(One::LandFromGraveyardOf(0))]);
                let praetors = Effect::Search {
                    what: SearchFor::Subtype("Praetor"),
                    to: SearchTo::Battlefield { tapped: false },
                    n: u8::MAX,
                    kicked_n: None,
                };
                let n = activated(d, "{10}", true, vec![], vec![praetors]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // ---- with lane control's pieces (game/w4c_control.rs) ----
        "Shipbreaker Kraken" => s(
            &[
                "{6}{U}{U}: Monstrosity 4.",
                "When this creature becomes monstrous, tap up to four target creatures. Those creatures don't untap during their controllers' untap steps for as long as you control this creature.",
            ],
            |d, _| {
                d.mana_ext.w4c_control.effects = true;
                activated(d, "{6}{U}{U}", false, vec![], vec![lane(One::Monstrosity(4))]);
                let each = |i, what| Effect::LaneW4cControl(Ctl::Each(What::Slot(i), what));
                let tap = (0..4).map(|i| each(i, Do::Tap));
                let hold = (0..4).map(|i| each(i, Do::HeldWhileYouControlSource));
                d.triggers.push(Trigger {
                    when: When::LpHBecomesMonstrous,
                    ability: up_to(vec![CREATURE; 4], tap.chain(hold).collect()),
                });
            },
        ),
        "Faith's Fetters" => s(
            &[
                "Enchant permanent",
                "When this Aura enters, you gain 4 life.",
                "Enchanted permanent can't attack or block, and its activated abilities can't be activated unless they're mana abilities.",
            ],
            |d, _| {
                uses(d);
                d.aura = true;
                d.spell = Some(Ability::new(vec![PERMANENT], vec![]));
                d.mana_ext.w4c_control.enchants_permanent = true;
                on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 4 }]);
                d.zones.enchanted_cant_attack_or_block = true;
                d.mana_ext.w4c_ones2.enchanted_only_mana_abilities = true;
            },
        ),
        "Immovable Rod" => s(
            &[
                "You may choose not to untap this artifact during your untap step.",
                "Whenever this artifact becomes untapped, venture into the dungeon.",
                "{3}{W}, {T}: For as long as this artifact remains tapped, another target permanent loses all abilities and can't attack or block.",
            ],
            |d, _| {
                d.mana_ext.w4c_control.effects = true;
                d.mana_ext.w4c_control.may_stay_tapped = true;
                on(d, When::BecomesUntapped, vec![], vec![Effect::Subsystem(SubsystemEffect::Venture)]);
                let another = Filter { other: true, ..PERMANENT };
                let hold = Ctl::Each(What::Slot(0), Do::SuppressWhileSourceTapped);
                activated(d, "{3}{W}", true, vec![another], vec![Effect::LaneW4cControl(hold)]);
            },
        ),
        // Trigger 1 stands for the ability the token gains.
        "Timothar, Baron of Bats" => s(
            &[
                "Ward—Discard a card.",
                "Whenever another nontoken Vampire you control dies, you may pay {1} and exile it. If you do, create a 1/1 black Bat creature token with flying. It gains \"When this token deals combat damage to a player, sacrifice it and return the exiled card to the battlefield tapped.\"",
            ],
            |d, t| {
                uses(d);
                d.ward_discard = true;
                let died = When::W4cOnes2(W4cOnes2When::AnotherNontokenYoursDies("Vampire"));
                let bat = One::ExileDeadCardCreateReturner { def: t.bat, trigger: 1 };
                let pay = Effect::MayPay(ManaCost::parse("{1}").expect("cost"));
                on(d, died, vec![], vec![lane(One::OnlyIfDeadCardIsThere), pay, lane(bat)]);
                on(d, When::Never, vec![], vec![lane(One::SacrificeReturnerForCard)]);
            },
        ),
        "Inquisitor Eisenhorn" => s(
            &[
                "You may reveal the first card you draw each turn as you draw it. Whenever you reveal an instant or sorcery card this way, create Cherubael, a legendary 4/4 black Demon creature token with flying.",
                "Whenever Inquisitor Eisenhorn deals combat damage to a player, investigate that many times.",
            ],
            |d, t| {
                uses(d);
                d.mana_ext.w4c_ones2.may_reveal_first_draw = true;
                let shown = When::W4cOnes2(W4cOnes2When::FirstDrawRevealedInstantOrSorcery);
                let cherubael = Effect::CreateToken { who: Who::You, def: t.grown("cherubael"), n: 1 };
                on(d, shown, vec![], vec![cherubael]);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![lane(One::InvestigateAmount(t.clue))]);
            },
        ),
        "Tovolar's Huntmaster" => s(
            &[
                "When this creature enters, create two 2/2 green Wolf creature tokens.",
                "Daybound",
                "Back: Whenever this creature enters or attacks, create two 2/2 green Wolf creature tokens.",
                "Back: {2}{G}{G}: Another target Wolf or Werewolf you control fights target creature you don't control.",
                "Back: Nightbound",
            ],
            |d, t| {
                let wolves = Effect::CreateToken { who: Who::You, def: t.wolf_green, n: 2 };
                on(d, When::Enters, vec![], vec![wolves]);
                let b = daybound(d);
                on(b, When::Enters, vec![], vec![wolves]);
                on(b, When::Attacks, vec![], vec![wolves]);
                let one = Filter { other: true, subtypes_any: &["Wolf", "Werewolf"], ..YOUR_CREATURE };
                activated(b, "{2}{G}{G}", false, vec![one, OPP_CREATURE], vec![Effect::FightBetween { a: 0, b: 1 }]);
            },
        ),
        "Arlinn, the Pack's Hope" => s(
            &[
                "Daybound",
                "+1: Until your next turn, you may cast creature spells as though they had flash, and each creature you control enters with an additional +1/+1 counter on it.",
                "−3: Create two 2/2 green Wolf creature tokens.",
                "Back: Nightbound",
                "Back: +2: Add {R}{G}.",
                "Back: 0: Until end of turn, Arlinn becomes a 5/5 Werewolf creature with trample, indestructible, and haste.",
            ],
            |d, t| {
                loyalty(d, 1, Ability::new(vec![], vec![lane(One::CreaturesFlashAndEnterBigger)]));
                let wolves = Effect::CreateToken { who: Who::You, def: t.wolf_green, n: 2 };
                loyalty(d, -3, Ability::new(vec![], vec![wolves]));
                let b = daybound(d);
                let (r, g) = (Effect::AddMana { color: Color::Red, n: 1 }, Effect::AddMana { color: Color::Green, n: 1 });
                loyalty(b, 2, Ability::new(vec![], vec![r, g]));
                let keywords = Keywords::TRAMPLE.with(Keywords::INDESTRUCTIBLE).with(Keywords::HASTE);
                let wolf = vec![lane(One::SourceBecomesCreature(5, 5, "Werewolf")), Effect::GrantSelf { keywords }];
                loyalty(b, 0, Ability::new(vec![], wolf));
            },
        ),
        "Lightform" => s(
            &[
                "When this enchantment enters, it becomes an Aura with enchant creature. Manifest the top card of your library and attach this enchantment to it.",
                "Enchanted creature has flying and lifelink.",
            ],
            |d, _| aura_on_manifested(d, Keywords::FLYING.with(Keywords::LIFELINK)),
        ),
        "Cloudform" => s(
            &[
                "When this enchantment enters, it becomes an Aura with enchant creature. Manifest the top card of your library and attach this enchantment to it.",
                "Enchanted creature has flying and hexproof.",
            ],
            |d, _| aura_on_manifested(d, Keywords::FLYING.with(Keywords::HEXPROOF)),
        ),
        "Assimilate the Wounded" => s(
            &["For each opponent, assimilate up to one target creature card from that player's graveyard that was put there from the battlefield this turn."],
            |d, _| {
                uses(d);
                let card = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    graveyard: Some(true),
                    from_battlefield_this_turn: true,
                    controller: Controller::Opponent, // the graveyard's owner
                    ..Filter::ANY
                };
                let slots = per_player(card, bolt_core::LpPdSlot::EachUpTo);
                d.spell = Some(up_to(slots, vec![lane(One::AssimilateTargets)]));
            },
        ),
        "The Akroan War" => s(
            &[
                "I — Gain control of target creature for as long as this Saga remains on the battlefield.",
                "II — Until your next turn, creatures your opponents control attack each combat if able.",
                "III — Each tapped creature deals damage to itself equal to its power.",
            ],
            |d, _| {
                uses(d);
                d.mana_ext.w4c_control.effects = true;
                let steal = gain(What::Slot(0), To::You, Until::WhileSourceOnBattlefield);
                chapter(d, 1, Ability::new(vec![Filter::CREATURE], vec![steal]));
                let attack = W4cRestrictRule::MustAttack(W4cRestrictWho::OPPONENTS, W4cRestrictGoal::Any);
                let attack = rule(attack, W4cRestrictOn::Nothing, W4cRestrictUntil::YourNextTurn);
                chapter(d, 2, Ability::new(vec![], vec![attack]));
                chapter(d, 3, Ability::new(vec![], vec![lane(One::TappedCreaturesHitThemselves)]));
            },
        ),
        "Domineering Will" => s(
            &["Target player gains control of up to three target nonattacking creatures until end of turn. Untap those creatures. They block this turn if able."],
            |d, _| {
                uses(d);
                d.mana_ext.w4c_control.effects = true;
                let calm = Filter { lp_pd_check: LpPdCheck::W4cControl(W4cControlCheck::NotAttacking), ..Filter::CREATURE };
                let mut effects = Vec::new();
                for n in 1..=3 {
                    effects.push(gain(What::Slot(n), To::PlayerInSlot(0), Until::EndOfTurn));
                }
                for n in 1..=3 {
                    effects.push(Effect::UntapTarget(n));
                }
                let blocks = W4cRestrictRule::MustBlock(W4cRestrictWho::THIS);
                for n in 1..=3 {
                    effects.push(rule(blocks, W4cRestrictOn::Slot(n), W4cRestrictUntil::EndOfTurn));
                }
                let mut a = Ability::new(vec![Filter::PLAYER, calm, calm, calm], effects);
                a.min_targets = Some(1); // the player
                d.spell = Some(a);
            },
        ),
        "Master Warcraft" => s(
            &[
                "Cast this spell only before attackers are declared.",
                "You choose which creatures attack this turn.",
                "You choose which creatures block this turn and how those creatures block.",
            ],
            |d, _| {
                uses(d);
                d.mana_ext.w4c_ones2.cast_before_attackers = true;
                let this_turn = |r| rule(r, W4cRestrictOn::Nothing, W4cRestrictUntil::EndOfTurn);
                let attacks = this_turn(W4cRestrictRule::YouChooseAttackers);
                let blocks = this_turn(W4cRestrictRule::YouChooseBlocks);
                spell(d, vec![], vec![attacks, blocks]);
            },
        ),
        // The restriction and the requirement are lane restrict2's, the rest lane control's.
        "Alexios, Deimos of Kosmos" => s(
            &[
                "Alexios attacks each combat if able, can't be sacrificed, and can't attack its owner.",
                "At the beginning of each player's upkeep, that player gains control of Alexios, untaps it, and puts a +1/+1 counter on it. It gains haste until end of turn.",
            ],
            |d, _| {
                d.mana_ext.w4c_control.effects = true;
                d.mana_ext.w4c_control.cant_be_sacrificed = true;
                for r in [
                    W4cRestrictRule::MustAttack(W4cRestrictWho::THIS, W4cRestrictGoal::Any),
                    W4cRestrictRule::CantAttackOwner(W4cRestrictWho::THIS),
                ] {
                    d.mana_ext.w4c_restrict.rules.push((bolt_core::W4cRestrictWhen::Always, r));
                }
                let each = |does| Effect::LaneW4cControl(Ctl::Each(What::Source, does));
                let effects = vec![
                    gain(What::Source, To::ActivePlayer, Until::Forever),
                    each(Do::Untap),
                    each(Do::PlusCountersByActivePlayer(1)),
                    each(Do::Gains(Keywords::HASTE)),
                ];
                on(d, When::Upkeep { your_turn_only: false }, vec![], effects);
            },
        ),
        // Assimilating a permanent: lane control's control change, lane type's types.
        "The Best of Both Worlds" => s(
            &[
                "I — Assimilate target nonartifact creature an opponent controls.",
                "II — Artifact creatures you control get +2/+2 until end of turn.",
                "III — Exile the Borg assimilated with this Saga, then return it to the battlefield under its owner's control.",
            ],
            |d, _| {
                use bolt_core::{W4cMassAct, W4cMassEffect, W4cMassKind, W4cMassTest, W4cMassWho};
                uses(d);
                d.mana_ext.w4c_control.effects = true;
                let borg = W4cBecome {
                    creature: true,
                    artifact: true,
                    only_creature_type: Some("Borg"),
                    ..W4cBecome::default()
                };
                let assimilate = vec![
                    gain(What::Slot(0), To::You, Until::Forever),
                    Effect::LaneW4cControl(Ctl::Each(What::Slot(0), Do::PlusCounters(1))),
                    Effect::LaneW4cType(W4cTypeEffect::Become { who: W4cTypeWho::Slot(0), how: borg, for_good: true }),
                    lane(One::NoteAssimilated(0)),
                ];
                let target = Filter { nonartifact: true, ..OPP_CREATURE };
                chapter(d, 1, Ability::new(vec![target], assimilate));
                let pump = Effect::LaneW4cMass(W4cMassEffect::All {
                    who: W4cMassWho::You,
                    tests: &[
                        W4cMassTest::OneOf(&[W4cMassKind::Artifact]),
                        W4cMassTest::OneOf(&[W4cMassKind::Creature]),
                    ],
                    acts: &[W4cMassAct::Pump(2, 2)],
                });
                chapter(d, 2, Ability::new(vec![], vec![pump]));
                chapter(d, 3, Ability::new(vec![], vec![lane(One::ReturnAssimilated)]));
            },
        ),
        _ => None,
    }
}

pub const W4_C_ONES2_SCRIPTED: &[&str] = &[
    "Curzon Dax, Bound by Blood",
    "Nurgle's Conscription",
    "Trial // Error",
    "Archivist of Gondor",
    "Molten Disaster",
    "Flood of Tears",
    "Day of the Dragons",
    "Wren's Run Packmaster",
    "Trade Secrets",
    "Explosion of Riches",
    "Archon of Valor's Reach",
    "Archfiend of Spite",
    "Altar of the Pantheon",
    "Realmbreaker, the Invasion Tree",
    "Shipbreaker Kraken",
    "Faith's Fetters",
    "Immovable Rod",
    "Timothar, Baron of Bats",
    "Inquisitor Eisenhorn",
    "Tovolar's Huntmaster",
    "Arlinn, the Pack's Hope",
    "Lightform",
    "Cloudform",
    "Assimilate the Wounded",
    "The Akroan War",
    "Domineering Will",
    "Master Warcraft",
    "Alexios, Deimos of Kosmos",
    "The Best of Both Worlds",
];
