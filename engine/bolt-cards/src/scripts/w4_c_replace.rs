//! Cards push 4, engine lane replace: "instead" effects (CR 614). Engine piece:
//! bolt-core/src/game/w4c_replace.rs. Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_replace.rs (parked cards are listed there).
#![allow(unused_imports)]

use super::*;
use bolt_core::{W4cReplaceDies, W4cReplaceEffect};

const ARTIFACT_OR_CREATURE_YOU_CONTROL: Filter = Filter {
    artifacts: true,
    ..YOUR_CREATURE
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Abundance" => s(
            &["If you would draw a card, you may instead choose land or nonland and reveal cards from the top of your library until you reveal a card of the chosen kind. Put that card into your hand and put all other cards revealed this way on the bottom of your library in any order."],
            |d, _| {
                d.lp_pb.w4c_replace.on = true;
                d.lp_pb.w4c_replace.draw_land_or_nonland = true;
            },
        ),
        "Benevolent Hydra" => s(
            &[
                "This creature enters with X +1/+1 counters on it.",
                "If one or more +1/+1 counters would be put on another creature you control, that many plus one +1/+1 counters are put on it instead.",
                "{T}, Remove a +1/+1 counter from this creature: Put a +1/+1 counter on another target creature you control.",
            ],
            |d, _| {
                d.enters_with_x_counters = true;
                // KNOWN CAP (accepted by the merger, 12-23): with a counter doubler or halver in play
                // the order is the engine's fixed one, as for Hardened Scales: plus one, then double.
                d.lp_pb.w4c_replace.on = true;
                d.lp_pb.w4c_replace.another_creature_counters_plus_one = true;
                let another = Filter { other: true, ..YOUR_CREATURE };
                let n = activated(d, "", true, vec![another], vec![Effect::Counters { slot: 0, n: 1 }]);
                d.activated[n].remove_plus_counters = 1;
            },
        ),
        "Divine Visitation" => s(
            &["If one or more creature tokens would be created under your control, that many 4/4 white Angel creature tokens with flying and vigilance are created instead."],
            |d, t| {
                d.lp_pb.w4c_replace.on = true;
                d.lp_pb.w4c_replace.creature_tokens_instead = Some(t.angel_4_vigilance);
            },
        ),
        "Dryad Militant" => s(
            &["If an instant or sorcery card would be put into a graveyard from anywhere, exile it instead."],
            |d, _| {
                d.lp_pb.w4c_replace.on = true;
                d.lp_pb.w4c_replace.instants_sorceries_exiled = true;
            },
        ),
        "Enhanced Surveillance" => s(
            &[
                "You may look at an additional two cards each time you surveil.",
                "Exile this enchantment: Shuffle your graveyard into your library.",
            ],
            |d, _| {
                d.lp_pb.w4c_replace.on = true;
                d.lp_pb.w4c_replace.surveil_two_more = true;
                let shuffle = Effect::LaneW4cReplace(W4cReplaceEffect::ShuffleYourGraveyardIntoLibrary);
                let n = activated(d, "", false, vec![], vec![shuffle]);
                d.activated[n].exile_self = true;
            },
        ),
        "Eruth, Tormented Prophet" => s(
            &["If you would draw a card, exile the top two cards of your library instead. You may play those cards this turn."],
            |d, _| {
                d.lp_pb.w4c_replace.on = true;
                d.lp_pb.w4c_replace.draw_exiles_to_play = 2;
            },
        ),
        "Esix, Fractal Bloom" => s(
            &["The first time you would create one or more tokens during each of your turns, you may instead choose a creature other than Esix and create that many tokens that are copies of that creature."],
            |d, _| {
                d.lp_pb.w4c_replace.on = true;
                d.lp_pb.w4c_replace.first_tokens_copy_another_creature = true;
            },
        ),
        "Exquisite Archangel" => s(
            &["If you would lose the game, instead exile this creature and your life total becomes equal to your starting life total."],
            |d, _| {
                d.lp_pb.w4c_replace.on = true;
                d.lp_pb.w4c_replace.lose_exiles_this_resets_life = true;
            },
        ),
        "Holo-Engineer" => s(
            &[
                "When this creature enters, create a 3/3 colorless Illusion artifact creature token.",
                "If one or more tokens would be created under your control, that many 3/3 colorless Illusion artifact creature tokens are created instead.",
            ],
            |d, t| {
                let def = t.grown("illusion_3_3_artifact");
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 1 }]);
                d.lp_pb.w4c_replace.on = true;
                d.lp_pb.w4c_replace.tokens_instead = Some(def);
            },
        ),
        "Kalitas, Traitor of Ghet" => s(
            &[
                "If a nontoken creature an opponent controls would die, instead exile that card and create a 2/2 black Zombie creature token.",
                "{2}{B}, Sacrifice another Vampire or Zombie: Put two +1/+1 counters on Kalitas.",
            ],
            |d, t| {
                d.lp_pb.w4c_replace.on = true;
                d.lp_pb.w4c_replace.opponents_nontoken_creatures_exiled = Some(W4cReplaceDies { token: Some(t.zombie), life: 0 });
                let n = activated(d, "{2}{B}", false, vec![], vec![Effect::CountersSelf { n: 2 }]);
                d.activated[n].sacrifice_subtype = Some("Vampire");
                d.activated[n].lp_v.sacrifice_or_subtype = Some("Zombie");
                d.activated[n].sacrifice_another = true;
            },
        ),
        "Loading Zone" => s(
            &[
                "If one or more counters would be put on a creature, Spacecraft, or Planet you control, twice that many of each of those kinds of counters are put on it instead.",
                "Warp {G}",
            ],
            |d, _| {
                d.lp_pb.w4c_replace.on = true;
                d.lp_pb.w4c_replace.creature_spacecraft_planet_counters_doubled = true;
                d.warp = ManaCost::parse("{G}");
            },
        ),
        "Moonlit Meditation" => s(
            &[
                "Enchant artifact or creature you control",
                "The first time you would create one or more tokens each turn, you may instead create that many tokens that are copies of enchanted permanent.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![ARTIFACT_OR_CREATURE_YOU_CONTROL], vec![]));
                d.lp_pb.w4c_replace.on = true;
                d.lp_pb.w4c_replace.first_tokens_copy_enchanted = true;
            },
        ),
        "Syncopate" => s(
            &["Counter target spell unless its controller pays {X}. If that spell is countered this way, exile it instead of putting it into its owner's graveyard."],
            |d, _| {
                d.lp_pb.w4c_replace.on = true;
                spell(d, vec![SPELL], vec![Effect::LaneW4cReplace(W4cReplaceEffect::CounterUnlessPaysXExile(0))]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_REPLACE_SCRIPTED: &[&str] = &[
    "Abundance",
    "Benevolent Hydra",
    "Divine Visitation",
    "Dryad Militant",
    "Enhanced Surveillance",
    "Eruth, Tormented Prophet",
    "Esix, Fractal Bloom",
    "Exquisite Archangel",
    "Holo-Engineer",
    "Kalitas, Traitor of Ghet",
    "Loading Zone",
    "Moonlit Meditation",
    "Syncopate",
];
