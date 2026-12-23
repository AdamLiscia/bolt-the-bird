//! Cards push 4, lane parked2: the rest of lane parked's cards, with the lanes count2, actcost, casttrig
//! and p910, and bolt-core's game/w4c_parked2.rs.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_parked2.rs.

use super::*;
use bolt_core::effect::{W3cBAct, W3cBEffect, W3cBWho};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cATo, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::game::w4c_count2::{W4cCount2Count, W4cCount2EntersX, W4cCount2Ext};
use bolt_core::game::w4c_parked2::W4cParked2Effect;
use bolt_core::{
    W4cActcostEffect, W4cActcostPrice, W4cCasttrigAmount, W4cCasttrigEffect, W4cCasttrigKind,
    W4cCasttrigSpell, W4cCasttrigWhen, W4cCasttrigWho, W4cP910What, W4cP910When,
};

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// Ravenous (CR 702.156), as lane count2's Zoanthrope: X counters, and a card if X is 5 or more. Its
/// other "when this enters" abilities have that X too.
fn ravenous(d: &mut CardDef) {
    d.subsystems.w4c_count2 = Some(Box::new(W4cCount2Ext {
        enters_x: Some(W4cCount2EntersX::Cast),
        ..W4cCount2Ext::default()
    }));
    d.enters_with_x_counters = true;
    let one = run(W4cCount2Count::XAtLeast(5).count(), Do::Draw(W::You));
    conditional(
        d,
        When::Enters,
        Condition::W4cCount2XAtLeast(5),
        vec![],
        vec![one],
    );
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- X of the spell it was (lane count2) ----
        "Exocrine" => s(
            &[
                "Ravenous",
                "Bio-plasmic Barrage — When this creature enters, it deals X damage to each player and each other creature.",
            ],
            |d, _| {
                ravenous(d);
                let all = W3cATo::EachPlayerAndTheir(W::Everyone, What::CREATURE.other());
                on(d, When::Enters, vec![], vec![run(N::X, Do::Damage(all))]);
            },
        ),
        "Sporocyst" => s(
            &[
                "Ravenous",
                "Spore Chimney — When this creature enters, search your library for up to X basic land cards, put them onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                ravenous(d);
                let lands = Effect::LaneW4cParked2(W4cParked2Effect::SearchXBasicsTapped);
                on(d, When::Enters, vec![], vec![lands]);
            },
        ),
        // ---- "you may pay" (lane actcost) ----
        "Elenda and Azor" => s(
            &[
                "Flying, ward {2}",
                "Whenever Elenda and Azor attacks, you may pay {X}{W}{U}{B}. If you do, draw X cards.",
                "At the beginning of each end step, you may pay 4 life. If you do, create a number of 1/1 black Vampire Knight creature tokens with lifelink equal to the number of cards you've drawn this turn.",
            ],
            |d, t| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                d.ward = ManaCost::parse("{2}");
                let pay = W4cActcostEffect::MayPayX(W4cActcostPrice::mana(0, [1, 1, 1, 0, 0]));
                let effects = vec![Effect::LaneW4cActcost(pay), run(N::X, Do::Draw(W::You))];
                on(d, When::Attacks, vec![], effects);
                let def = t.grown("vampire_knight_1_1_black_lifelink");
                let knights = vec![run(N::Drawn(W::You), Do::Tokens { who: W::You, def })];
                let pay = Effect::LaneW3cB(W3cBEffect::May {
                    who: W3cBWho::You,
                    act: W3cBAct::PayLife(4),
                    then: knights.leak(),
                    otherwise: &[],
                });
                on(d, When::EndStep { your_turn_only: false }, vec![], vec![pay]);
            },
        ),
        // ---- the colors of a spell (lane casttrig) ----
        "Jenson Carthalion, Druid Exile" => s(
            &[
                "Whenever you cast a multicolored spell, scry 1. If that spell was all colors, create a 4/4 white Angel creature token with flying and vigilance.",
                "{5}, {T}: Add {W}{U}{B}{R}{G}.",
            ],
            |d, t| {
                let cast = W4cCasttrigWhen::casts(W4cCasttrigSpell {
                    multicolored: true,
                    amount: W4cCasttrigAmount::Colors,
                    ..W4cCasttrigSpell::of(W4cCasttrigWho::You, W4cCasttrigKind::Any)
                });
                let angel = vec![Effect::CreateToken { who: Who::You, def: t.angel_4_vigilance, n: 1 }];
                let all_five = W4cCasttrigEffect::IfAtLeast { n: 5, then: angel.leak(), otherwise: &[] };
                on(d, cast, vec![], vec![Effect::Scry { n: 1 }, Effect::LaneW4cCasttrig(all_five)]);
                let wubrg = Color::ALL.iter().map(|&color| Effect::AddMana { color, n: 1 }).collect();
                activated(d, "{5}", true, vec![], wubrg); // as Crystal Quarry
            },
        ),
        // ---- triggers about an opponent (lane p910) ----
        "Battle Mammoth" => s(
            &[
                "Whenever a permanent you control becomes the target of a spell or ability an opponent controls, you may draw a card.",
                "Foretell {2}{G}{G}",
            ],
            |d, _| {
                let aimed_at = When::W4cP910(W4cP910When::YoursTargetedByOpponent(W4cP910What::Any));
                may(d, aimed_at, vec![], vec![draw(1)]);
                d.mana_ext.foretell = ManaCost::parse("{2}{G}{G}");
                let n = activated(d, "{2}", false, vec![], vec![]);
                d.activated[n].foretell = true;
                d.activated[n].your_turn_only = true;
            },
        ),
        "Pain Distributor" => s(
            &[
                "Whenever a player casts their first spell each turn, they create a Treasure token.",
                "Whenever an artifact an opponent controls is put into a graveyard from the battlefield, this creature deals 1 damage to that player.",
            ],
            |d, t| {
                d.lp_pa.first_spell_each_turn_trigger = Some(d.triggers.len()); // as The Lord of Pain's
                let treasure = run(N::Fixed(1), Do::Tokens { who: W::About, def: t.treasure });
                on(d, When::Never, vec![], vec![treasure]);
                let hit = run(N::Fixed(1), Do::Damage(W3cATo::Players(W::About)));
                on(d, When::W4cP910(W4cP910When::OpponentArtifactDies { level: 0 }), vec![], vec![hit]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_PARKED2_SCRIPTED: &[&str] = &[
    "Exocrine",
    "Sporocyst",
    "Elenda and Azor",
    "Jenson Carthalion, Druid Exile",
    "Battle Mammoth",
    "Pain Distributor",
];
