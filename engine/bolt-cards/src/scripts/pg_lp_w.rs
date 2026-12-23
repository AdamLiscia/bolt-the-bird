//! Playgroup decks, Mac lane W: RuricMo's Witherbloom, the Balancer (NL 608, "Creatures are
//! friends and food"). Conventions: docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests:
//! tests/pg_lp_w.rs. Engine pieces: bolt-core/src/game/lp_w.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpWEffect;

/// A modal double-faced card's back: a land that taps for `colors`, entering tapped (`tapped`) or
/// asking 3 life to enter untapped (the Zendikar Rising pathway-less lands).
fn mdfc_land(d: &mut CardDef, colors: &[Color], tapped: bool) {
    d.modal_back = true;
    let b = d.back.as_mut().expect("the land face");
    if tapped {
        b.enters_tapped = true;
    } else {
        b.shock_land = true;
        b.zones.shock_life = 3;
    }
    b.mana = Some(ManaSource::of(colors));
}

const PAY_3_LIFE_BACK: [&str; 1] =
    ["Back: As this land enters, you may pay 3 life. If you don't, it enters tapped."];

/// "any number of target creature cards [from your graveyard] that each have a different mana value
/// X or less": one slot per mana value it could have (0 through 9; X up to 9 covers every board).
const AGADEEM_SLOTS: u8 = 10;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Agadeem's Awakening // Agadeem, the Undercrypt" => s(
            &[
                "Return from your graveyard to the battlefield any number of target creature cards that each have a different mana value X or less.",
                PAY_3_LIFE_BACK[0],
                "Back: {T}: Add {B}.",
            ],
            |d, _| {
                let card = Filter {
                    mana_value_at_most_x: true,
                    different_mana_value: true,
                    ..graveyard_cards(true, Controller::You)
                };
                let mut a = Ability::new(vec![card; AGADEEM_SLOTS as usize], (0..AGADEEM_SLOTS).map(Effect::Reanimate).collect());
                a.min_targets = Some(0);
                d.spell = Some(a);
                mdfc_land(d, &[Color::Black], false);
            },
        ),
        "Army of the Damned" => s(
            &["Create thirteen tapped 2/2 black Zombie creature tokens.", "Flashback {7}{B}{B}{B}"],
            |d, t| {
                d.flashback = ManaCost::parse("{7}{B}{B}{B}");
                spell(d, vec![], vec![Effect::CreateTokensTapped { def: t.zombie, n: 13 }]);
            },
        ),
        "Bridgeworks Battle // Tanglespan Bridgeworks" => s(
            &[
                "Target creature you control gets +2/+2 until end of turn. It fights up to one target creature you don't control.",
                PAY_3_LIFE_BACK[0],
                "Back: {T}: Add {G}.",
            ],
            |d, _| {
                // One opponent: "you don't control" is the opponent's.
                let mut a = Ability::new(
                    vec![YOUR_CREATURE, OPP_CREATURE],
                    vec![Effect::Pump { slot: 0, power: 2, toughness: 2 }, Effect::FightBetween { a: 0, b: 1 }],
                );
                a.min_targets = Some(1); // the second target is "up to one"
                d.spell = Some(a);
                mdfc_land(d, &[Color::Green], false);
            },
        ),
        "Defend the Rider" => s(
            &[
                "Choose one —",
                "• Target permanent you control gains hexproof and indestructible until end of turn.",
                "• Create a 1/1 colorless Pilot creature token with \"This token saddles Mounts and crews Vehicles as though its power were 2 greater.\"",
            ],
            |d, t| {
                let yours = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                let k = Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE);
                modes(
                    d,
                    vec![
                        Ability::new(vec![yours], vec![Effect::Grant { slot: 0, keywords: k }]),
                        Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.pilot, n: 1 }]),
                    ],
                );
            },
        ),
        "Diabolic Revelation" => s(
            &["Search your library for up to X cards, put those cards into your hand, then shuffle."],
            |d, _| spell(d, vec![], vec![Effect::LaneLpW(LpWEffect::SearchAnyUpToX)]),
        ),
        "Disciple of Freyalise // Garden of Freyalise" => s(
            &[
                "When this creature enters, you may sacrifice another creature. If you do, you gain X life and draw X cards, where X is that creature's power.",
                PAY_3_LIFE_BACK[0],
                "Back: {T}: Add {G}.",
            ],
            |d, _| {
                // Disciple of Bolas's effect, made optional ("you may").
                may(d, When::Enters, vec![], vec![Effect::SacrificeAnotherGainAndDrawPower]);
                mdfc_land(d, &[Color::Green], false);
            },
        ),
        "Eternal Scourge" => s(
            &[
                "You may cast this card from exile.",
                "When this creature becomes the target of a spell or ability an opponent controls, exile this creature.",
            ],
            |d, _| {
                d.zones.cast_from_exile = true;
                on(d, When::LpWBecomesTargetOfOpponent, vec![], vec![Effect::LaneLpW(LpWEffect::ExileSource)]);
            },
        ),
        "Fell the Profane // Fell Mire" => s(
            &["Destroy target creature or planeswalker.", PAY_3_LIFE_BACK[0], "Back: {T}: Add {B}."],
            |d, _| {
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![Effect::Destroy(0)]);
                mdfc_land(d, &[Color::Black], false);
            },
        ),
        "Hagra Mauling // Hagra Broodpit" => s(
            &[
                "This spell costs {1} less to cast if an opponent controls no basic lands.",
                "Destroy target creature.",
                "Back: This land enters tapped.",
                "Back: {T}: Add {B}.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::IfOpponentControlsNoBasicLand(1));
                spell(d, vec![CREATURE], vec![Effect::Destroy(0)]);
                mdfc_land(d, &[Color::Black], true);
            },
        ),
        "In Garruk's Wake" => s(&["Destroy all creatures you don't control and all planeswalkers you don't control."], |d, _| {
            let wrath = LpWEffect::DestroyAllYouDontControl { planeswalkers: true, no_regen: false };
            spell(d, vec![], vec![Effect::LaneLpW(wrath)]);
        }),
        "Khalni Garden" => s(
            &["This land enters tapped.", "When this land enters, create a 0/1 green Plant creature token.", "{T}: Add {G}."],
            |d, t| {
                d.enters_tapped = true;
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.plant, n: 1 }]);
                d.mana = Some(ManaSource::of(&[Color::Green]));
            },
        ),
        "Lifestream's Blessing" => s(
            &[
                "Draw X cards, where X is the greatest power among creatures you controlled as you cast this spell. If this spell was cast from exile, you gain twice X life.",
                "Foretell {4}{G}",
            ],
            |d, _| {
                d.zones.amount_greatest_power_on_cast = true;
                spell(d, vec![], vec![Effect::LaneLpW(LpWEffect::DrawAmountGainTwiceIfCastFromExile)]);
                foretell(d, "{4}{G}");
            },
        ),
        "Mycoloth" => s(
            &[
                "Devour 2",
                "At the beginning of your upkeep, create a 1/1 green Saproling creature token for each +1/+1 counter on this creature.",
            ],
            |d, t| {
                d.mana_ext.devour = 2;
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::CreateTokensPerLastCounters { def: t.saproling }]);
            },
        ),
        "Pest Infestation" => s(
            &["Destroy up to X target artifacts and/or enchantments. Create twice X 1/1 black and green Pest creature tokens with \"When this token dies, you gain 1 life.\""],
            |d, t| {
                d.mana_ext.w4c_bugs18.leaves_at_once = true;
                // "Up to X" (as Kozilek's Command): twelve slots, no more than X of them filled.
                const UP_TO: u8 = 12;
                let what = Filter { up_to_x: true, ..ARTIFACT_OR_ENCHANTMENT };
                let mut effects: Vec<Effect> = (0..UP_TO).map(Effect::Destroy).collect();
                effects.push(Effect::CreateTokensX { def: t.pest });
                effects.push(Effect::CreateTokensX { def: t.pest });
                let mut a = Ability::new(vec![what; UP_TO as usize], effects);
                a.min_targets = Some(0);
                d.spell = Some(a);
            },
        ),
        "Plague Wind" => s(&["Destroy all creatures you don't control. They can't be regenerated."], |d, _| {
            let wrath = LpWEffect::DestroyAllYouDontControl { planeswalkers: false, no_regen: true };
            spell(d, vec![], vec![Effect::LaneLpW(wrath)]);
        }),
        "Plumb the Forbidden" => s(
            &[
                "As an additional cost to cast this spell, you may sacrifice one or more creatures. When you do, copy this spell for each creature sacrificed this way.",
                "You draw a card and lose 1 life.",
            ],
            |d, _| {
                // Cast offers no sacrifice, or `Action::CastWith` naming the first creature (as
                // casualty 0); `Decision::LpWSacrificeMoreCreatures` picks the rest.
                d.extra_cost = Some(ExtraCost::Casualty(0));
                d.zones.sacrifice_any_number_for_copies = true;
                on(d, When::YouCastThis, vec![], vec![Effect::LaneLpW(LpWEffect::CopySourceSpellPerSacrificed)]);
                spell(d, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
            },
        ),
        "Revitalizing Repast // Old-Growth Grove" => s(
            &[
                "Put a +1/+1 counter on target creature. It gains indestructible until end of turn.",
                "Back: This land enters tapped.",
                "Back: {T}: Add {B} or {G}.",
            ],
            |d, _| {
                spell(
                    d,
                    vec![CREATURE],
                    vec![Effect::Counters { slot: 0, n: 1 }, Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE }],
                );
                mdfc_land(d, &[Color::Black, Color::Green], true);
            },
        ),
        "Sedgemoor Witch" => s(
            &[
                "Ward—Pay 3 life.",
                "Magecraft — Whenever you cast or copy an instant or sorcery spell, create a 1/1 black and green Pest creature token with \"When this token dies, you gain 1 life.\"",
            ],
            |d, t| {
                d.ward_life = Some(3);
                on(d, When::YouCastOrCopyInstantOrSorcery, vec![], vec![Effect::CreateToken { who: Who::You, def: t.pest, n: 1 }]);
            },
        ),
        "Sprout Swarm" => s(&["Convoke", "Buyback {3}", "Create a 1/1 green Saproling creature token."], |d, t| {
            d.mana_ext.convoke = true;
            d.kicker = ManaCost::parse("{3}");
            d.zones.buyback_mana = true;
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.saproling, n: 1 }]);
        }),
        "Szat's Will" => s(
            &[
                "Choose one. If you control a commander as you cast this spell, you may choose both instead.",
                "• Each opponent sacrifices a creature they control with the greatest power.",
                "• Exile all opponents' graveyards, then create X 0/1 black Thrull creature tokens, where X is the greatest power among creature cards exiled this way.",
            ],
            |d, t| {
                let sac = Effect::SacrificeGreatestPower(Who::EachOpponent);
                let exile = Effect::LaneLpW(LpWEffect::ExileOpponentsGraveyardsTokensPerGreatestPower { def: t.thrull });
                modes(
                    d,
                    vec![Ability::new(vec![], vec![sac]), Ability::new(vec![], vec![exile]), Ability::new(vec![], vec![sac, exile])],
                );
                d.last_mode_needs_commander = true;
            },
        ),
        "Tend the Pests" => s(
            &[
                "As an additional cost to cast this spell, sacrifice a creature.",
                "Create X 1/1 black and green Pest creature tokens with \"When this token dies, you gain 1 life,\" where X is the sacrificed creature's power.",
            ],
            |d, t| {
                d.extra_cost = Some(ExtraCost::SacrificeCreature);
                spell(d, vec![], vec![Effect::LaneLpW(LpWEffect::TokensPerSacrificedPower { def: t.pest })]);
            },
        ),
        "Verdant Command" => s(
            &[
                "Choose two —",
                "• Target player creates two tapped 1/1 green Squirrel creature tokens.",
                "• Counter target loyalty ability of a planeswalker.",
                "• Exile target card from a graveyard.",
                "• Target player gains 3 life.",
            ],
            |d, t| {
                let loyalty = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    abilities: true,
                    loyalty_ability: true,
                    ..Filter::ANY
                };
                let card = graveyard_cards(false, Controller::Any);
                let part = |i: usize, slot: u8| -> (Filter, Effect) {
                    match i {
                        0 => (Filter::PLAYER, Effect::LaneLpW(LpWEffect::TargetPlayerCreatesTapped { slot, def: t.squirrel, n: 2 })),
                        1 => (loyalty, Effect::CounterSpellOrAbility(slot)),
                        2 => (card, Effect::Exile(slot)),
                        _ => (Filter::PLAYER, Effect::GainLife { who: Who::TargetPlayer(slot), n: 3 }),
                    }
                };
                // Each pair of modes is one mode (as Kozilek's Command).
                let mut pairs = Vec::new();
                for a in 0..4 {
                    for b in a + 1..4 {
                        let (f1, e1) = part(a, 0);
                        let (f2, e2) = part(b, 1);
                        pairs.push(Ability::new(vec![f1, f2], vec![e1, e2]));
                    }
                }
                modes(d, pairs);
            },
        ),
        "Witherbloom, the Balancer" => s(
            &["Affinity for creatures", "Instant and sorcery spells you cast have affinity for creatures."],
            |d, _| {
                d.reduction = Some(Reduction::PerCreatureYouControl);
                d.zones.instant_sorcery_affinity_for_creatures = true;
            },
        ),
        _ => None,
    }
}

/// "Foretell {cost}": during your turn, {2} exiles it from your hand face down; cast it on a later
/// turn for its foretell cost (as pg_d1's).
fn foretell(d: &mut CardDef, cost: &str) {
    d.mana_ext.foretell = ManaCost::parse(cost);
    let n = activated(d, "{2}", false, vec![], vec![]);
    d.activated[n].foretell = true;
    d.activated[n].your_turn_only = true;
}

pub const PG_LP_W_SCRIPTED: &[&str] = &[
    "Agadeem's Awakening // Agadeem, the Undercrypt",
    "Army of the Damned",
    "Bridgeworks Battle // Tanglespan Bridgeworks",
    "Defend the Rider",
    "Diabolic Revelation",
    "Disciple of Freyalise // Garden of Freyalise",
    "Eternal Scourge",
    "Fell the Profane // Fell Mire",
    "Hagra Mauling // Hagra Broodpit",
    "In Garruk's Wake",
    "Khalni Garden",
    "Lifestream's Blessing",
    "Mycoloth",
    "Pest Infestation",
    "Plague Wind",
    "Plumb the Forbidden",
    "Revitalizing Repast // Old-Growth Grove",
    "Sedgemoor Witch",
    "Sprout Swarm",
    "Szat's Will",
    "Tend the Pests",
    "Verdant Command",
    "Witherbloom, the Balancer",
];
