//! Push 3 core, lane X: the cards with "you may sacrifice another creature or artifact"
//! (engine/bolt-core/src/game/w3c_x.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_x.rs.

use super::*;
use bolt_core::W3cXEffect;

/// "You may sacrifice another creature or artifact. If you do, `then`."
fn may_sacrifice_another(then: Vec<Effect>) -> Vec<Effect> {
    let ask = Effect::LaneW3cX(W3cXEffect::MaySacrificeAnotherArtifactOrCreature);
    [vec![ask], then].concat()
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Automated Warfare System" => s(
            &["Whenever this creature attacks, you may sacrifice another creature or artifact. If you do, draw a card."],
            |d, _| on(d, When::Attacks, vec![], may_sacrifice_another(vec![draw(1)])),
        ),
        "Beetle-Headed Merchants" => s(
            &["Whenever this creature attacks, you may sacrifice another creature or artifact. If you do, draw a card and put a +1/+1 counter on this creature."],
            |d, _| {
                let then = vec![draw(1), Effect::CountersSelf { n: 1 }];
                on(d, When::Attacks, vec![], may_sacrifice_another(then));
            },
        ),
        "Swarm Culler" => s(
            &["Whenever this creature becomes tapped, you may sacrifice another creature or artifact. If you do, draw a card."],
            |d, _| on(d, When::BecomesTapped, vec![], may_sacrifice_another(vec![draw(1)])),
        ),
        "Comet Crawler" => s(
            &["Whenever this creature attacks, you may sacrifice another creature or artifact. If you do, this creature gets +2/+0 until end of turn."],
            |d, _| {
                let then = vec![Effect::PumpSelf { power: 2, toughness: 0 }];
                on(d, When::Attacks, vec![], may_sacrifice_another(then));
            },
        ),
        "Khan, Vengeful Heart" => s(
            &[
                "When Khan enters, you may sacrifice another creature or artifact. If you do, draw two cards.",
                "You may cast this card from exile.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], may_sacrifice_another(vec![draw(2)]));
                d.zones.cast_from_exile = true;
            },
        ),
        "The Sackville-Bagginses" => s(
            &[
                "When The Sackville-Bagginses enter, you may sacrifice another creature or artifact. If you do, draw a card and create a Treasure token.",
                "Whenever you sacrifice a token, target opponent loses 1 life.",
            ],
            |d, t| {
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                on(d, When::Enters, vec![], may_sacrifice_another(vec![draw(1), treasure]));
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let lose = Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 };
                on(d, When::YouSacrificeToken, vec![opponent], vec![lose]);
            },
        ),
        _ => None,
    }
}

pub const W3_C_X_SCRIPTED: &[&str] = &[
    "Automated Warfare System",
    "Beetle-Headed Merchants",
    "Swarm Culler",
    "Comet Crawler",
    "Khan, Vengeful Heart",
    "The Sackville-Bagginses",
];
