//! Cards push 4, core lane ready2: nine Commander precon cards of lane pc1 whose pieces are spread over
//! the lanes asl, dmgmod, p5, p11, restrict, targets and tokens. Card text: assets/CMD_oracle_ext.json.
//! Tests: tests/w4_c_ready2.rs. Engine: bolt-core/src/game/w4c_ready2.rs.

use super::*;
use bolt_core::game::w4c_dmgmod::{DmgChange, DmgKind, DmgMod, DmgRecipient, DmgSource};
use bolt_core::{
    LpPaEffect, P5Is, P5Static, W3cHCount, W3cHEffect, W3cHKinds, W3cHWhen, W4cAslEffect, W4cAslFrom,
    W4cAslKind, W4cAslPut, W4cP11Check, W4cReady2Effect, W4cRestrictRule, W4cRestrictWhen, W4cRestrictWho,
    W4cTargetsCount, W4cTargetsRule,
};

/// Slots of Batroc's "up to X targets": more than anyone pays kickers for.
const MANY: u8 = 20;

static TO_THIS: &[DmgMod] = &[DmgMod {
    source: DmgSource::Any,
    to: DmgRecipient::This,
    kind: DmgKind::Combat,
    change: DmgChange::PreventAll,
}];

fn put(what: W4cAslPut) -> Effect {
    Effect::LaneW4cAsl(W4cAslEffect::Put(what))
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Launch Mishap" => s(
            &["Counter target creature or planeswalker spell. Create a 1/1 colorless Thopter artifact creature token with flying."],
            |d, t| {
                let target = Filter {
                    w4c_p11: &[W4cP11Check::AnyOf(&[W4cP11Check::Creature, W4cP11Check::Planeswalker])],
                    ..SPELL
                };
                let thopter = Effect::CreateToken { who: Who::You, def: t.thopter, n: 1 };
                spell(d, vec![target], vec![Effect::Counter(0), thopter]);
            },
        ),
        // X is chosen on resolution: the token's base power and toughness.
        "Pia Nalaar, Chief Mechanic" => s(
            &[
                "Whenever one or more artifact creatures you control deal combat damage to a player, you get {E}{E} .",
                "At the beginning of your end step, you may pay one or more {E}. If you do, create an X/X colorless Vehicle artifact token named Nalaar Aetherjet with flying and crew 2, where X is the amount of {E} paid this way.",
            ],
            |d, t| {
                d.lp_pb.w3c_h.on = true;
                let hits = When::W4cP5GroupHitsPlayer(&[P5Is::You, P5Is::Artifact, P5Is::Creature]);
                on(d, hits, vec![], vec![Effect::Energy(2)]);
                let def = t.grown("nalaar_aetherjet");
                let jet: &'static Effect = Box::leak(Box::new(Effect::CreateTokenXxAmount { def }));
                let paid = W3cHEffect::With { count: W3cHCount::Removed, e: jet };
                let then: &'static [Effect] = Box::leak(Box::new([Effect::LaneW3cH(paid)]));
                let pay = Effect::LaneW3cH(W3cHEffect::MayPayAnyEnergy { then });
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![pay]);
            },
        ),
        "Seraph of the Sword" => s(
            &["Prevent all combat damage that would be dealt to this creature."],
            |d, _| d.zones.w4c_dmgmod.mods = TO_THIS,
        ),
        "Dread Tiller" => s(
            &[
                "When this creature enters, put a -1/-1 counter on target creature.",
                "Whenever a creature with a -1/-1 counter on it dies, you may put a land card from your hand or graveyard onto the battlefield tapped.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                on(d, When::Enters, vec![CREATURE], vec![Effect::MinusCounter(0)]);
                let dies = W3cHWhen::CreatureDiesWith {
                    whose: Controller::Any,
                    nontoken: false,
                    kinds: W3cHKinds::MINUS,
                };
                let land = W4cAslPut {
                    tapped: true,
                    ..W4cAslPut::one(&[W4cAslKind::Land], W4cAslFrom::YourHandOrGraveyard)
                };
                on(d, When::W3cH(dies), vec![], vec![put(land)]);
            },
        ),
        "Ant-Man, Elusive Avenger" => s(
            &[
                "Ant-Man can't be blocked by creatures with greater power.",
                "Whenever Ant-Man deals combat damage to a player, create that many Treasure tokens.",
            ],
            |d, t| {
                let skulk = W4cRestrictRule::Skulk(W4cRestrictWho::THIS);
                d.mana_ext.w4c_restrict.rules.push((W4cRestrictWhen::Always, skulk));
                let gold = Effect::CreateTokensAmount { def: t.treasure };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![gold]);
            },
        ),
        "Avengers Quinjet" => s(
            &[
                "Whenever this Vehicle enters or attacks, choose one —",
                "• You may put a Hero creature card from your hand onto the battlefield.",
                "• Return target Hero creature card from your graveyard to your hand.",
                "Crew 3",
            ],
            |d, _| {
                let hero = W4cAslPut::one(&[W4cAslKind::CreatureOf("Hero")], W4cAslFrom::YourHand);
                let card = Filter { subtype: Some("Hero"), ..graveyard_cards(true, Controller::You) };
                let modes = vec![
                    Ability::new(vec![], vec![put(hero)]),
                    Ability::new(vec![card], vec![Effect::Bounce(0)]),
                ];
                on_modal(d, When::Enters, None, modes.clone());
                on_modal(d, When::Attacks, None, modes);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 3;
            },
        ),
        "Vision, Synthezoid Avenger" => s(
            &[
                "Whenever a player casts a spell, if it isn't that player's turn, choose one —",
                "• Put a +1/+1 counter on Vision.",
                "• Vision phases out.",
            ],
            |d, _| {
                let away = Effect::LaneW4cReady2(W4cReady2Effect::PhaseOutSource);
                let modes = vec![
                    Ability::new(vec![], vec![Effect::CountersSelf { n: 1 }]),
                    Ability::new(vec![], vec![away]),
                ];
                on_modal(d, When::W4cReady2PlayerCastsNotOnTheirTurn, None, modes);
            },
        ),
        // The times he was kicked are his X (`Action::CastX`), so he enters with that many counters.
        "Batroc the Leaper" => s(
            &[
                "Multikicker {2}",
                "Batroc enters with a +1/+1 counter on him for each time he was kicked.",
                "When Batroc enters, he deals damage equal to his power to each of up to X targets, where X is the number of times he was kicked.",
            ],
            |d, _| {
                d.mana_ext.multikicker = ManaCost::parse("{2}");
                d.enters_with_x_counters = true;
                let rule = W4cTargetsRule {
                    at_most: W4cTargetsCount::TimesKicked,
                    ..W4cTargetsRule::NONE
                };
                let any = Filter { w4c: rule, ..Filter::ANY };
                let hit = |k| Effect::LaneLpPa(LpPaEffect::DamageSourcePowerAnyTarget(k));
                let ability = up_to(vec![any; MANY as usize], (0..MANY).map(hit).collect());
                d.triggers.push(Trigger { when: When::Enters, ability });
            },
        ),
        "Everett K. Ross, Hapless Attaché" => s(
            &[
                "Commander creatures you control get +1/+1 and have lifelink.",
                "Whenever an opponent attacks you with two or more creatures, draw a card.",
            ],
            |d, _| {
                let commanders = P5Static::of(&[P5Is::You, P5Is::Creature, P5Is::Commander]);
                static_on(d, Scope::W4cP5(commanders), false, Keywords::LIFELINK);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness) = (1, 1);
                on(d, When::OpponentAttacksWithAtLeastTwo, vec![], vec![draw(1)]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_READY2_SCRIPTED: &[&str] = &[
    "Launch Mishap",
    "Pia Nalaar, Chief Mechanic",
    "Seraph of the Sword",
    "Dread Tiller",
    "Ant-Man, Elusive Avenger",
    "Avengers Quinjet",
    "Vision, Synthezoid Avenger",
    "Batroc the Leaper",
    "Everett K. Ross, Hapless Attaché",
];
