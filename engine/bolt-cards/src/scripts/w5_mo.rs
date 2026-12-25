//! Cards push 5, lane MO: the remaining Standard and Modern meta pool cards that are on no other lane, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_mo.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAOn, W3cAStat, W3cAWhat, W3cAWho};
use bolt_core::W4cMassAct as Act;
use bolt_core::W4cMassCmp::AtMost;
use bolt_core::W4cMassEffect as Mass;
use bolt_core::W4cMassKind::{Artifact, Flier, Land};
use bolt_core::W4cMassNum::N;
use bolt_core::W4cMassTest::{ManaValue, NamedLikeSlot, NoneOf, OneOf};
use bolt_core::W4cMassWho::{Everyone, You};
use bolt_core::{W3cHCount, W3cHEffect, W3cHFrom, W3cHKinds, W4cMassTest, W4cMassWho};

/// `acts` on every permanent of `who` that passes `tests` (lane mass's `all`).
fn all(who: W4cMassWho, tests: &'static [W4cMassTest], acts: &'static [Act]) -> Effect {
    Effect::LaneW4cMass(Mass::All { who, tests, acts })
}

/// "{cost}: Level N", as a sorcery (Does Machines' Class levels).
fn level(d: &mut CardDef, n: u8, cost: &str) {
    let k = activated(d, cost, false, vec![], vec![Effect::ClassLevelUp(n)]);
    d.activated[k].sorcery = true;
    d.activated[k].level_up_to = n;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Boros Charm's "target player or planeswalker".
        "Lava Spike" => s(&["Lava Spike deals 3 damage to target player or planeswalker."], |d, _| {
            let player_or_pw = Filter { creatures: false, ..Filter::ANY };
            spell(d, vec![player_or_pw], vec![damage(3, Recipient::Target(0))]);
        }),
        // Lane mass: every artifact you control, to its owner's hand.
        "Retract" => s(&["Return all artifacts you control to their owner's hand."], |d, _| {
            spell(d, vec![], vec![all(You, &[OneOf(&[Artifact])], &[Act::ReturnToHand])]);
        }),
        // Lane mass's "until the source leaves" exile, every player's permanents.
        "Temporary Lockdown" => s(
            &["When this enchantment enters, exile each nonland permanent with mana value 2 or less until this enchantment leaves the battlefield."],
            |d, _| {
                let small = all(Everyone, &[NoneOf(&[Land]), ManaValue(AtMost, N(2))], &[Act::ExileUntilSourceLeaves]);
                on(d, When::Enters, vec![], vec![small]);
            },
        ),
        // Does Machines' levels; Zealous Lorecaster's return; Ral's Otter (grown).
        "Stormchaser's Talent" => s(
            &[
                "When this Class enters, create a 1/1 blue and red Otter creature token with prowess.",
                "{3}{U}: Level 2",
                "When this Class becomes level 2, return target instant or sorcery card from your graveyard to your hand.",
                "{5}{U}: Level 3",
                "Whenever you cast an instant or sorcery spell, create a 1/1 blue and red Otter creature token with prowess.",
            ],
            |d, t| {
                let otter = Effect::CreateToken { who: Who::You, def: t.grown("otter_ur_prowess"), n: 1 };
                on(d, When::Enters, vec![], vec![otter]);
                level(d, 2, "{3}{U}");
                level(d, 3, "{5}{U}");
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                let back = Ability::new(vec![card], vec![Effect::Bounce(0)]);
                d.triggers.push(Trigger { when: When::ClassBecomesLevel(2), ability: back });
                conditional(d, When::YouCastInstantOrSorcery, Condition::ClassLevelAtLeast(3), vec![], vec![otter]);
            },
        ),
        // "Your choice of" as Inspirit's modal trigger; the offspring copy has the trigger too. Cap
        // (as Inspirit): the keyword is chosen as the trigger goes on the stack (a mode, CR 700.2b),
        // not on resolution, so opponents see it before they respond.
        "Manifold Mouse" => s(
            &[
                "Offspring {2}",
                "At the beginning of combat on your turn, target Mouse you control gains your choice of double strike or trample until end of turn.",
            ],
            |d, _| {
                d.offspring = ManaCost::parse("{2}");
                let mouse = Filter { subtype: Some("Mouse"), ..YOUR_CREATURE };
                let grant = |k| Ability::new(vec![mouse], vec![Effect::Grant { slot: 0, keywords: k }]);
                on_modal(d, When::BeginCombatYourTurn, None, vec![grant(Keywords::DOUBLE_STRIKE), grant(Keywords::TRAMPLE)]);
            },
        ),
        "Nettle Sentinel" => s(
            &[
                "This creature doesn't untap during your untap step.",
                "Whenever you cast a green spell, you may untap this creature.",
            ],
            |d, _| {
                d.doesnt_untap = true;
                may(d, When::YouCastColor(4), vec![], vec![Effect::UntapSelf]);
            },
        ),
        // The Royal Role as Gylwain's (grown).
        "Royal Treatment" => s(
            &["Target creature you control gains hexproof until end of turn. Create a Royal Role token attached to that creature."],
            |d, t| {
                let role = Effect::CreateRoleAttached { def: t.grown("royal_role"), slot: 0 };
                spell(d, vec![YOUR_CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF }, role]);
            },
        ),
        // The Monster Role as Syr Armont's (grown).
        "Monstrous Rage" => s(
            &["Target creature gets +2/+0 until end of turn. Create a Monster Role token attached to it."],
            |d, t| {
                let role = Effect::CreateRoleAttached { def: t.grown("monster_role"), slot: 0 };
                spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 2, toughness: 0 }, role]);
            },
        ),
        // Thousand-Year Elixir's static; Barrowin's untargeted return (up to one: the "may").
        "Tyvar, Jubilant Brawler" => s(
            &[
                "You may activate abilities of creatures you control as though those creatures had haste.",
                "+1: Untap up to one target creature.",
                "\u{2212}2: Mill three cards, then you may return a creature card with mana value 2 or less from your graveyard to the battlefield.",
            ],
            |d, _| {
                d.creatures_abilities_haste = true;
                loyalty(d, 1, up_to(vec![CREATURE], vec![Effect::UntapTarget(0)]));
                let mill = Effect::Mill { who: Who::You, n: 3 };
                loyalty(d, -2, Ability::new(vec![], vec![mill, Effect::ReturnCreatureMvAtMostToBattlefield(2)]));
            },
        ),
        // The tap cost as The Cabbage Merchant's (the player names the creature; never the source).
        // Cap (inherited from that recipe): the named creature is filtered through `target_ok`, so
        // a creature you control with shroud can't be tapped for the cost, though a cost doesn't target.
        "Tyvar, the Pummeler" => s(
            &[
                "Tap another untapped creature you control: Tyvar gains indestructible until end of turn. Tap it.",
                "{3}{G}{G}: Creatures you control get +X/+X until end of turn, where X is the greatest power among creatures you control.",
            ],
            |d, _| {
                let grant = Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE };
                let n = activated(d, "", false, vec![], vec![grant, Effect::TapSelf]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                let x = W3cACount::Greatest(W3cAStat::Power, W3cAWho::You, W3cAWhat::CREATURE);
                let on = W3cAOn::Each(W3cAWho::You, W3cAWhat::CREATURE);
                let pump = W3cAEffect::Run(x, W3cADo::Pump { on, power: 1, toughness: 1 }).effect();
                activated(d, "{3}{G}{G}", false, vec![], vec![pump]);
            },
        ),
        "Flamecache Gecko" => s(
            &[
                "When this creature enters, if an opponent lost life this turn, add {B}{R}.",
                "{1}{R}, Discard a card: Draw a card.",
            ],
            |d, _| {
                let br = vec![Effect::AddMana { color: Color::Black, n: 1 }, Effect::AddMana { color: Color::Red, n: 1 }];
                on_if(d, Condition::OpponentLostLifeThisTurn, vec![], br);
                let n = activated(d, "{1}{R}", false, vec![], vec![draw(1)]);
                d.activated[n].discard_any_card = true;
            },
        ),
        // "Pay {3} or discard a card": two equip abilities, the player picks which cost to pay.
        "Bloodthorn Flail" => s(&["Equipped creature gets +2/+1.", "Equip—Pay {3} or discard a card."], |d, _| {
            attached(d, false, 2, 1, Keywords::NONE);
            equip(d, "{3}");
            equip(d, "");
            d.activated.last_mut().expect("the discard equip").discard_any_card = true;
        }),
        // Harrow's land sacrifice.
        "Shard Volley" => s(
            &["As an additional cost to cast this spell, sacrifice a land.", "Shard Volley deals 3 damage to any target."],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeLand);
                spell(d, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]);
            },
        ),
        // Goblin Engineer's artifact sacrifice.
        "Atog" => s(&["Sacrifice an artifact: This creature gets +2/+2 until end of turn."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::PumpSelf { power: 2, toughness: 2 }]);
            d.activated[n].sacrifice_artifact = true;
        }),
        // Lane mass's "the target, or a permanent with the same name".
        "Echoing Truth" => s(
            &["Return target nonland permanent and all other permanents with the same name as that permanent to their owners' hands."],
            |d, _| {
                let nonland = Filter { controller: Controller::Any, ..OPP_NONLAND };
                spell(d, vec![nonland], vec![all(Everyone, &[NamedLikeSlot(0)], &[Act::ReturnToHand])]);
            },
        ),
        // Rolling Temblor's sweep; the right half as lane mass's fliers.
        "Rough // Tumble" => s(
            &[
                "Rough deals 2 damage to each creature without flying.",
                "Split: Tumble deals 6 damage to each creature with flying.",
            ],
            |d, _| {
                spell(d, vec![], vec![damage(2, Recipient::EachCreature { without_flying: true })]);
                omen(d, Ability::new(vec![], vec![all(Everyone, &[OneOf(&[Flier])], &[Act::Damage(N(6))])]));
            },
        ),
        "Dead // Gone" => s(
            &["Dead deals 2 damage to target creature.", "Split: Return target creature you don't control to its owner's hand."],
            |d, _| {
                spell(d, vec![CREATURE], vec![damage(2, Recipient::Target(0))]);
                omen(d, Ability::new(vec![OPP_CREATURE], vec![Effect::Bounce(0)]));
            },
        ),
        // Shadowstorm Vizier's trigger (cycling discards the card, CR 702.29a).
        "Flameblade Adept" => s(
            &["Whenever you cycle or discard a card, this creature gets +1/+0 until end of turn."],
            |d, _| on(d, When::YouDiscard, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]),
        ),
        // Gnarlwood Dryad's delirium static, with trample.
        "Wildfire Wickerfolk" => s(
            &["Delirium — This creature gets +1/+1 and has trample as long as there are four or more card types among cards in your graveyard."],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::TRAMPLE);
                let st = d.statics.last_mut().expect("the static");
                (st.power, st.toughness) = (1, 1);
                st.condition = Some(StaticCondition::LpPbDelirium);
            },
        ),
        // Force of Negation's exile-counter.
        "Faerie Trickery" => s(
            &["Counter target non-Faerie spell. If that spell is countered this way, exile it instead of putting it into its owner's graveyard."],
            |d, _| spell(d, vec![Filter { not_subtype: Some("Faerie"), ..SPELL }], vec![Effect::CounterExile(0)]),
        ),
        // Prize Pig's "then if there are N or more counters" (core lane H); Galvanic Iteration's copy.
        "Cursed Recording" => s(
            &[
                "Whenever you cast an instant or sorcery spell, put a time counter on this artifact. Then if there are seven or more time counters on it, remove those counters and it deals 20 damage to you.",
                "{T}: When you next cast an instant or sorcery spell this turn, copy that spell. You may choose new targets for the copy.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                const TIME: Effect = Effect::LaneW3cH(W3cHEffect::Put { on: W3cHFrom::Source, kind: W3cHKinds::TIME, n: 1 });
                const BLOW: &[Effect] = &[
                    Effect::LaneW3cH(W3cHEffect::RemoveAll { from: W3cHFrom::Source, kinds: W3cHKinds::TIME }),
                    Effect::Damage { amount: 20, kicked: None, to: Recipient::You },
                ];
                let check = Effect::LaneW3cH(W3cHEffect::If {
                    count: W3cHCount::OnSource(W3cHKinds::TIME),
                    at_least: 7,
                    then: BLOW,
                    otherwise: &[],
                });
                on(d, When::YouCastInstantOrSorcery, vec![], vec![TIME, check]);
                let copy = d.triggers.len();
                on(d, When::Never, vec![], vec![Effect::CopySpellNewTargets]);
                activated(d, "", true, vec![], vec![Effect::CopyNextInstantOrSorceryThisTurn(copy)]);
            },
        ),
        // Up to one target: with none chosen the pump still happens; with the one target gone the
        // trigger doesn't resolve (CR 608.2b). "You may have" asks (MayContinue).
        "Kraul Harpooner" => s(
            &["Undergrowth — When this creature enters, choose up to one target creature you don't control with flying. This creature gets +X/+0 until end of turn, where X is the number of creature cards in your graveyard, then you may have this creature fight that creature."],
            |d, _| {
                let flier = Filter { creature_needs_flying: true, ..OPP_CREATURE };
                let x = W3cACount::Cards(W3cAWho::You, W3cAWhat::CREATURE);
                let pump = W3cAEffect::Run(x, W3cADo::Pump { on: W3cAOn::Source, power: 1, toughness: 0 }).effect();
                let a = up_to(vec![flier], vec![pump, Effect::MayContinue, Effect::Fight(0)]);
                d.triggers.push(Trigger { when: When::Enters, ability: a });
            },
        ),
        // Restoration Angel's may-blink, any other permanent of yours, back under its owner's control.
        "Felidar Guardian" => s(
            &["When this creature enters, you may exile another target permanent you control, then return that card to the battlefield under its owner's control."],
            |d, _| {
                let another = Filter { players: false, any_permanent: true, other: true, controller: Controller::You, ..Filter::ANY };
                may(d, When::Enters, vec![another], vec![Effect::BlinkSlotToOwner(0)]);
            },
        ),
        // Gift as Peerless Recycling's ({0} kicker; the opponent chosen as it resolves).
        "Dewdrop Cure" => s(
            &[
                "Gift a card",
                "Return up to two target creature cards each with mana value 2 or less from your graveyard to the battlefield. If the gift was promised, instead return up to three target creature cards each with mana value 2 or less from your graveyard to the battlefield.",
            ],
            |d, _| {
                d.mp_pc.role = bolt_core::MpPcRole::GiftOpponent;
                d.kicker = ManaCost::parse("{0}");
                let small = Filter { max_mana_value: Some(2), ..graveyard_cards(true, Controller::You) };
                let back = |k: u8| (0..k).map(Effect::Reanimate).collect::<Vec<_>>();
                d.spell = Some(up_to(vec![small; 2], back(2)));
                let mut gifted = vec![Effect::GiftCard];
                gifted.extend(back(3));
                d.kicked_spell = Some(up_to(vec![small; 3], gifted));
            },
        ),
        // "Choose one" as two {T} abilities with the same cost (as Bloodthorn Flail's two equips).
        // The cost as Scholar of New Horizons's (w3_c_h): the player names the permanent, then the
        // kind. Cap (as Inspirit's): a charge counter is the artifact's own `kind_counters`.
        "Power Conduit" => s(
            &[
                "{T}, Remove a counter from a permanent you control: Choose one \u{2014}",
                "\u{2022} Put a charge counter on target artifact.",
                "\u{2022} Put a +1/+1 counter on target creature.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true; // w3_c_h's `lane`
                let charge = Effect::LaneLpPb(bolt_core::LpPbEffect::G9(bolt_core::G9Effect::KindCountersOn(0, 1)));
                let n = activated(d, "", true, vec![ARTIFACT], vec![charge]);
                d.activated[n].w3c_h.from_any_permanent = true;
                let n = activated(d, "", true, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                d.activated[n].w3c_h.from_any_permanent = true;
            },
        ),
        _ => None,
    }
}

pub const W5_MO_SCRIPTED: &[&str] = &[
    "Lava Spike",
    "Retract",
    "Temporary Lockdown",
    "Stormchaser's Talent",
    "Manifold Mouse",
    "Nettle Sentinel",
    "Royal Treatment",
    "Monstrous Rage",
    "Tyvar, Jubilant Brawler",
    "Tyvar, the Pummeler",
    "Flamecache Gecko",
    "Bloodthorn Flail",
    "Shard Volley",
    "Atog",
    "Echoing Truth",
    "Rough // Tumble",
    "Dead // Gone",
    "Flameblade Adept",
    "Wildfire Wickerfolk",
    "Faerie Trickery",
    "Cursed Recording",
    "Kraul Harpooner",
    "Felidar Guardian",
    "Dewdrop Cure",
    "Power Conduit",
];
