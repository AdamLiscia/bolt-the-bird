//! Cards push 4, lane U5: cards in Nerd Leagues decks that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_u5.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::RestrictedManaUse;
use bolt_core::{G13Effect, GrowPcEffect, LpNsEffect, LpPaEffect, LpPbEffect, LpVEffect, S13Effect};

fn pa(e: LpPaEffect) -> Effect {
    Effect::LaneLpPa(e)
}

fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

/// "Miracle [cost]" (CR 702.94), as Banishing Stroke.
fn miracle(d: &mut CardDef, cost: &str) {
    d.lp_ns.miracle = ManaCost::parse(cost);
    let window = Effect::LaneLpNs(LpNsEffect::MiracleCastWindow);
    on(d, When::LpNsMiracle, vec![], vec![window]);
}

/// "[cost], {T}, Sacrifice this: Look at the top `n` cards of your library. You may reveal a [subtype]
/// card from among them and put it into your hand. Put the rest on the bottom ... in a random order."
fn sacrifice_to_find(d: &mut CardDef, cost: &str, n: u8, subtypes: &'static [&'static str]) {
    let look = Effect::LookAtTop {
        n,
        pick: Pick::SubtypesAny(subtypes),
        chosen_to: LookTo::Hand,
        rest_to: LookRest::BottomRandom,
    };
    let i = activated(d, cost, true, vec![], vec![look]);
    d.activated[i].sacrifice_self = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Devastation Tide" => s(
            &["Return all nonland permanents to their owners' hands.", "Miracle {1}{U}"],
            |d, _| {
                spell(d, vec![], vec![Effect::BounceAllExceptLandsAndSubtypes(&[])]);
                miracle(d, "{1}{U}");
            },
        ),
        // As Mudflat Village (black).
        "Lupinflower Village" => s(
            &[
                "{T}: Add {C}.",
                "{T}: Add {W}. Spend this mana only to cast a creature spell.",
                "{1}{W}, {T}, Sacrifice this land: Look at the top six cards of your library. You may reveal a Bat, Bird, Mouse, or Rabbit card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                colorless(d);
                activated(d, "", true, vec![], vec![Effect::AddCreatureSpellMana(1, Color::White)]);
                sacrifice_to_find(d, "{1}{W}", 6, &["Bat", "Bird", "Mouse", "Rabbit"]);
            },
        ),
        "Orb of Dragonkind" => s(
            &[
                "{1}, {T}: Add two mana in any combination of colors. Spend this mana only to cast Dragon spells or activate abilities of Dragons.",
                "{R}, {T}, Sacrifice this artifact: Look at the top seven cards of your library. You may reveal a Dragon card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                let mana = Effect::AddRestrictedMana {
                    n: 2,
                    use_: RestrictedManaUse::DragonSpellOrAbility,
                };
                activated(d, "{1}", true, vec![], vec![mana]);
                sacrifice_to_find(d, "{R}", 7, &["Dragon"]);
            },
        ),
        // Charge counters are its own kind (`kind_counters`).
        "Long-Range Sensor" => s(
            &[
                "Whenever you attack a player, put a charge counter on this artifact.",
                "{1}, Remove two charge counters from this artifact: Discover 4. Activate only as a sorcery.",
            ],
            |d, _| {
                on(d, When::YouAttack, vec![], vec![Effect::KindCounterSelf(1)]);
                // Once for each player attacked, as Horizon Explorer.
                d.mp_pa.attack_a_player_trigger = Some(d.triggers.len() - 1);
                let n = activated(d, "{1}", false, vec![], vec![Effect::Discover(4)]);
                d.activated[n].remove_kind_counters = 2;
                d.activated[n].sorcery = true;
            },
        ),
        // Tower counters are its own kind (`kind_counters`).
        "Helix Pinnacle" => s(
            &[
                "{X}: Put X tower counters on this enchantment.",
                "At the beginning of your upkeep, if there are 100 or more tower counters on this enchantment, you win the game.",
            ],
            |d, _| {
                let counters = Effect::LaneLpPb(LpPbEffect::G13(G13Effect::KindCountersSelfX));
                activated(d, "{X}", false, vec![], vec![counters]);
                let upkeep = When::Upkeep { your_turn_only: true };
                conditional(d, upkeep, Condition::SourceKindCountersAtLeast(100), vec![], vec![Effect::WinTheGame]);
            },
        ),
        // The gift as Peerless Recycling's.
        "Dewdrop Cure" => s(
            &[
                "Gift a card",
                "Return up to two target creature cards each with mana value 2 or less from your graveyard to the battlefield. If the gift was promised, instead return up to three target creature cards each with mana value 2 or less from your graveyard to the battlefield.",
            ],
            |d, _| {
                d.mp_pc.role = bolt_core::MpPcRole::GiftOpponent;
                d.kicker = ManaCost::parse("{0}");
                let card = Filter {
                    max_mana_value: Some(2),
                    ..graveyard_cards(true, Controller::You)
                };
                d.spell = Some(up_to(vec![card; 2], vec![Effect::Reanimate(0), Effect::Reanimate(1)]));
                d.kicked_spell = Some(up_to(
                    vec![card; 3],
                    vec![Effect::GiftCard, Effect::Reanimate(0), Effect::Reanimate(1), Effect::Reanimate(2)],
                ));
            },
        ),
        "Hydroelectric Specimen // Hydroelectric Laboratory" => s(
            &[
                "When this creature enters, you may change the target of target instant or sorcery spell with a single target to this creature.",
                "Back: As this land enters, you may pay 3 life. If you don't, it enters tapped.",
                "Back: {T}: Add {U}.",
            ],
            |d, _| {
                let target = Filter {
                    spell_instant_or_sorcery: true,
                    single_target: true,
                    ..SPELL
                };
                may(d, When::Enters, vec![target], vec![Effect::ChangeATargetToSource(0)]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Hydroelectric Laboratory");
                b.shock_land = true;
                b.zones.shock_life = 3;
                b.mana = Some(ManaSource::of(&[Color::Blue]));
            },
        ),
        "Fight Rigging" => s(
            &[
                "Hideaway 5",
                "At the beginning of combat on your turn, put a +1/+1 counter on target creature you control. Then if you control a creature with power 7 or greater, you may play the exiled card without paying its mana cost.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Hideaway(5)]);
                // The free play as Cemetery Tampering's, with its graveyard check always met.
                let effects = vec![
                    Effect::Counters { slot: 0, n: 1 },
                    Effect::GateControlPowerAtLeast(7),
                    Effect::LaneS13(S13Effect::PlayHideawayIfGraveyardAtLeast(0)),
                ];
                on(d, When::BeginCombatYourTurn, vec![YOUR_CREATURE], effects);
            },
        ),
        "Beorn the Fierce" => s(
            &[
                "Other Bears you control get +2/+2.",
                "At the beginning of combat on your turn, put a trample counter on up to one target creature you control. It becomes a Bear in addition to its other types. Then if you control three or more Bears, draw two cards.",
            ],
            |d, _| {
                static_on(d, Scope::OtherYourSubtype("Bear"), false, Keywords::NONE);
                let lord = d.statics.last_mut().expect("just added");
                lord.power = 2;
                lord.toughness = 2;
                let effects = vec![
                    Effect::KeywordCounter {
                        slot: 0,
                        keywords: Keywords::TRAMPLE,
                    },
                    Effect::LaneLpV(LpVEffect::SlotBecomesSubtypes(0, &["Bear"])),
                    pa(LpPaEffect::StopUnlessControlSubtype { sub: "Bear", n: 3 }),
                    draw(2),
                ];
                d.triggers.push(Trigger {
                    when: When::BeginCombatYourTurn,
                    ability: up_to(vec![YOUR_CREATURE], effects),
                });
            },
        ),
        "Tempest Technique" => s(
            &[
                "Storm",
                "Enchant creature you control",
                "Enchanted creature gets +1/+1 for each enchantment you control.",
            ],
            |d, _| {
                on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpell { storm: true }]);
                d.aura = true;
                d.spell = Some(Ability::new(vec![YOUR_CREATURE], vec![]));
                attached(d, false, 1, 1, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerEnchantmentYouControl);
            },
        ),
        _ => None,
    }
}

pub const W4_U5_SCRIPTED: &[&str] = &[
    "Devastation Tide",
    "Lupinflower Village",
    "Orb of Dragonkind",
    "Long-Range Sensor",
    "Helix Pinnacle",
    "Dewdrop Cure",
    "Hydroelectric Specimen // Hydroelectric Laboratory",
    "Fight Rigging",
    "Beorn the Fierce",
    "Tempest Technique",
];
