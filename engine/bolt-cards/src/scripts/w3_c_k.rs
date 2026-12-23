//! Cards push 3, lane C_K: cards unlocked by this lane's piece (tokens or a fenced bolt-core theme).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_k.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::W3cKEffect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Violent Eruption" => s(
            &[
                "Violent Eruption deals 4 damage divided as you choose among any number of targets.",
                "Madness {1}{R}{R}",
            ],
            |d, _| {
                // "Any number": up to four targets, each dealt at least 1 (as Bogardan Hellkite's).
                let mut divided = up_to(vec![Filter::ANY; 4], vec![Effect::DividedDamage]);
                divided.divide = 4;
                d.spell = Some(divided);
                // Madness: no life paid (game/w3c_k.rs).
                d.mana_ext.madness = Some(ManaCost::parse("{1}{R}{R}").expect("cost"));
                on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
            },
        ),
        "Aerial Surveyor" => s(
            &[
                "Whenever this Vehicle attacks, if defending player controls more lands than you, search your library for a basic Plains card, put it onto the battlefield tapped, then shuffle.",
                "Crew 2",
            ],
            |d, _| {
                let plains = SearchFor::LandTypes { types: land_types(&["Plains"]), basic: true };
                conditional(
                    d,
                    When::Attacks,
                    // The player it attacks, not any opponent (game/w3c_k.rs).
                    Condition::W3cKDefendingPlayerControlsMoreLands,
                    vec![],
                    vec![search(plains, SearchTo::Battlefield { tapped: true })],
                );
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        "Vindictive Lich" => s(
            &[
                "When this creature dies, choose one or more. Each mode must target a different player.",
                "\u{2022} Target opponent sacrifices a creature of their choice.",
                "\u{2022} Target opponent discards two cards.",
                "\u{2022} Target opponent loses 5 life.",
            ],
            |d, _| {
                // "One or more": a mode for each nonempty set of the three (CR 700.2), one
                // target opponent per chosen mode, each a different player; a set needing more
                // opponents than there are isn't offered (game/w3c_k.rs).
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let mut combos = Vec::new();
                for mask in 1..8u8 {
                    let mut effects = Vec::new();
                    let mut k = 0u8;
                    for i in 0..3u8 {
                        if mask & (1 << i) == 0 {
                            continue;
                        }
                        let who = Who::TargetPlayer(k);
                        effects.push(match i {
                            0 => Effect::SacrificeCreatures { who, n: 1 },
                            1 => Effect::Discard { who, n: 2 },
                            _ => Effect::LoseLife { who, n: 5 },
                        });
                        k += 1;
                    }
                    combos.push(Ability::new(vec![opponent; k as usize], effects));
                }
                on_modal(d, When::Dies, None, combos);
                d.lp_pb.distinct_player_targets = true;
            },
        ),
        "Heavenly Blademaster" => s(
            &[
                "When this creature enters, you may attach any number of Auras and Equipment you control to it.",
                "Other creatures you control get +1/+1 for each Aura and Equipment attached to this creature.",
            ],
            |d, _| {
                // "Any number" includes none, so the "you may" is the decision's `No`.
                on(d, When::Enters, vec![], vec![Effect::LaneW3cK(W3cKEffect::AttachAnyNumberToSource)]);
                // As Kellan, the Fae-Blooded's static.
                static_on(d, Scope::OtherYourCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness, st.scale) = (1, 1, Some(Scale::LpFAuraOrEquipmentAttachedToThis));
            },
        ),
        "Loyal Retainers" => s(
            &["Sacrifice this creature: Return target legendary creature card from your graveyard to the battlefield. Activate only during your turn, before attackers are declared."],
            |d, _| {
                // `legendary_only` on a graveyard target (game.rs `target_ok`, lane K).
                let legend = Filter { legendary_only: true, ..graveyard_cards(true, Controller::You) };
                let n = activated(d, "", false, vec![legend], vec![Effect::Reanimate(0)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].your_turn_only = true;
                d.gr_pc.activate_before_attackers = true; // as Norwood Priestess
            },
        ),
        "Protection Magic" => s(
            &["Put a shield counter on each of up to three target creatures."],
            |d, _| {
                let shield = |n| Effect::LaneW3cK(W3cKEffect::ShieldCounterOnSlot(n));
                d.spell = Some(up_to(vec![CREATURE; 3], vec![shield(0), shield(1), shield(2)]));
            },
        ),
        "Malevolent Whispers" => s(
            &[
                "Gain control of target creature until end of turn. Untap that creature. It gets +2/+0 and gains haste until end of turn.",
                "Madness {3}{R}",
            ],
            |d, _| {
                let effects = vec![
                    Effect::GainControlUntilEot(0),
                    Effect::UntapTarget(0),
                    Effect::Pump { slot: 0, power: 2, toughness: 0 },
                    Effect::Grant { slot: 0, keywords: Keywords::HASTE },
                ];
                spell(d, vec![CREATURE], effects);
                d.mana_ext.madness = Some(ManaCost::parse("{3}{R}").expect("cost"));
                on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
            },
        ),
        _ => None,
    }
}

pub const W3_C_K_SCRIPTED: &[&str] = &["Violent Eruption", "Aerial Surveyor"];
