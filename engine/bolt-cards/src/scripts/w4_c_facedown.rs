//! Push 4 core, lane facedown: manifest, megamorph, disguise and turned-face-up triggers (engine:
//! game/w4c_facedown.rs). Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_facedown.rs.

use super::*;
use bolt_core::{W4cFacedownEffect, W4cFacedownWhen, W4cFacedownWho};

/// "Whenever a permanent you control is turned face up".
const ANY_UP: When = When::W4cFacedown(W4cFacedownWhen::YoursTurnedUp {
    creature: false,
    another: false,
    once: false,
});
/// The same, "if it's a creature" (or "a creature you control").
const CREATURE_UP: When = When::W4cFacedown(W4cFacedownWhen::YoursTurnedUp {
    creature: true,
    another: false,
    once: false,
});
const FACE_DOWN_ENTERS: When = When::W4cFacedown(W4cFacedownWhen::FaceDownCreatureEnters);

fn e(effect: W4cFacedownEffect) -> Effect {
    Effect::LaneW4cFacedown(effect)
}

fn manifest_top() -> Effect {
    e(W4cFacedownEffect::ManifestTop(W4cFacedownWho::You))
}

fn manifest_dread() -> Effect {
    e(W4cFacedownEffect::ManifestDread)
}

/// A card of this lane: the engine's hooks run.
fn lane(d: &mut CardDef) {
    d.mana_ext.w4c_facedown.card = true;
}

fn megamorph(d: &mut CardDef, cost: &str) {
    lane(d);
    d.morph = ManaCost::parse(cost);
    d.mana_ext.w4c_facedown.megamorph = true;
}

fn disguise(d: &mut CardDef, cost: &str) {
    lane(d);
    d.morph = ManaCost::parse(cost);
    d.lp_pc.disguise = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Hooded Hydra" => s(
            &[
                "This creature enters with X +1/+1 counters on it.",
                "When this creature dies, create a 1/1 green Snake creature token for each +1/+1 counter on it.",
                "Morph {3}{G}{G}",
                "As this creature is turned face up, put five +1/+1 counters on it.",
            ],
            |d, t| {
                lane(d);
                d.enters_with_x_counters = true;
                on(d, When::Dies, vec![], vec![Effect::CreateTokensPerLastCounters { def: t.snake_green }]);
                d.morph = ManaCost::parse("{3}{G}{G}");
                d.mana_ext.w4c_facedown.face_up_counters = 5;
            },
        ),
        "Scroll of Fate" => s(&["{T}: Manifest a card from your hand."], |d, _| {
            lane(d);
            activated(d, "", true, vec![], vec![e(W4cFacedownEffect::ManifestFromHand)]);
        }),
        "Trail of Mystery" => s(
            &[
                "Whenever a face-down creature you control enters, you may search your library for a basic land card, reveal it, put it into your hand, then shuffle.",
                "Whenever a permanent you control is turned face up, if it's a creature, it gets +2/+2 until end of turn.",
            ],
            |d, _| {
                lane(d);
                may(d, FACE_DOWN_ENTERS, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                on(d, CREATURE_UP, vec![], vec![e(W4cFacedownEffect::PumpThat { power: 2, toughness: 2 })]);
            },
        ),
        "Orochi Soul-Reaver" => s(
            &[
                "Ninjutsu {3}{B}",
                "Whenever one or more creatures you control deal combat damage to a player, create a Treasure token and manifest the top card of that player's library.",
            ],
            |d, t| {
                lane(d);
                let n = activated(d, "{3}{B}", false, vec![], vec![Effect::LaneLpCl(bolt_core::LpClEffect::Ninjutsu)]);
                d.activated[n].lpcl_ninjutsu = true;
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                let theirs = e(W4cFacedownEffect::ManifestTop(W4cFacedownWho::DamagedPlayer));
                on(d, When::YourCreaturesDealCombatDamageToPlayer, vec![], vec![treasure, theirs]);
            },
        ),
        "Ainok Survivalist" => s(
            &[
                "Megamorph {1}{G}",
                "When this creature is turned face up, destroy target artifact or enchantment an opponent controls.",
            ],
            |d, _| {
                megamorph(d, "{1}{G}");
                let theirs = ARTIFACT_OR_ENCHANTMENT.controlled_by(Controller::Opponent);
                on(d, When::TurnedFaceUp, vec![theirs], vec![Effect::Destroy(0)]);
            },
        ),
        "Deathmist Raptor" => s(
            &[
                "Whenever a permanent you control is turned face up, you may return this card from your graveyard to the battlefield face up or face down.",
                "Megamorph {4}{G}",
            ],
            |d, _| {
                megamorph(d, "{4}{G}");
                let when = When::W4cFacedown(W4cFacedownWhen::YoursTurnedUpFromGraveyard);
                on(d, when, vec![], vec![e(W4cFacedownEffect::ReturnSourceUpOrDown)]);
            },
        ),
        "Experiment Twelve" => s(
            &[
                "Whenever this creature or another creature you control is turned face up, put +1/+1 counters on that creature equal to its power.",
                "Disguise {4}{G}",
            ],
            |d, _| {
                disguise(d, "{4}{G}");
                on(d, CREATURE_UP, vec![], vec![e(W4cFacedownEffect::CountersThatEqualPower)]);
            },
        ),
        "Thieving Amalgam" => s(
            &[
                "At the beginning of each opponent's upkeep, you manifest the top card of that player's library.",
                "Whenever a creature you control but don't own dies, its owner loses 2 life and you gain 2 life.",
            ],
            |d, _| {
                lane(d);
                let theirs = e(W4cFacedownEffect::ManifestTop(W4cFacedownWho::ActivePlayer));
                conditional(d, When::Upkeep { your_turn_only: false }, Condition::NotYourTurn, vec![], vec![theirs]);
                let when = When::W4cFacedown(W4cFacedownWhen::UnownedCreatureDies);
                on(d, when, vec![], vec![e(W4cFacedownEffect::OwnerLosesYouGain(2))]);
            },
        ),
        "Whisperwood Elemental" => s(
            &[
                "At the beginning of your end step, manifest the top card of your library.",
                "Sacrifice this creature: Until end of turn, face-up nontoken creatures you control gain \"When this creature dies, manifest the top card of your library.\"",
            ],
            |d, _| {
                lane(d);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![manifest_top()]);
                on(d, When::W4cFacedown(W4cFacedownWhen::Granted), vec![], vec![manifest_top()]);
                let n = activated(d, "", false, vec![], vec![e(W4cFacedownEffect::GrantOnDeath { trigger: 1 })]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Glitch Interpreter" => s(
            &[
                "When this creature enters, if you control no face-down permanents, return this creature to its owner's hand and manifest dread.",
                "Whenever one or more colorless creatures you control deal combat damage to a player, draw a card.",
            ],
            |d, _| {
                lane(d);
                on_if(d, Condition::W4cFacedownNoneFaceDown, vec![], vec![Effect::BounceSelf, manifest_dread()]);
                let when = When::W4cFacedown(W4cFacedownWhen::ColorlessCreaturesHitPlayer);
                on(d, when, vec![], vec![draw(1)]);
            },
        ),
        "Growing Dread" => s(
            &[
                "When this enchantment enters, manifest dread.",
                "Whenever you turn a permanent face up, put a +1/+1 counter on it.",
            ],
            |d, _| {
                lane(d);
                on(d, When::Enters, vec![], vec![manifest_dread()]);
                let counter = e(W4cFacedownEffect::CountersThat { n: 1, if_creature: false });
                on(d, When::W4cFacedown(W4cFacedownWhen::YouTurnUp), vec![], vec![counter]);
            },
        ),
        "Kaust, Eyes of the Glade" => s(
            &[
                "Whenever a creature you control that was turned face up this turn deals combat damage to a player, draw a card.",
                "{T}: Turn target face-down attacking creature you control face up.",
            ],
            |d, _| {
                lane(d);
                let when = When::W4cFacedown(W4cFacedownWhen::TurnedUpCreatureHitsPlayer);
                on(d, when, vec![], vec![draw(1)]);
                let target = Filter { attacking: true, w4c_facedown: true, ..YOUR_CREATURE };
                activated(d, "", true, vec![target], vec![e(W4cFacedownEffect::TurnUpSlot(0))]);
            },
        ),
        "Showstopping Surprise" => s(
            &["Choose target creature you control. Turn it face up if it's face down. Then it deals damage equal to its power to each other creature."],
            |d, _| {
                lane(d);
                let hit = e(W4cFacedownEffect::SlotDealsPowerToEachOther(0));
                spell(d, vec![YOUR_CREATURE], vec![e(W4cFacedownEffect::TurnUpSlot(0)), hit]);
            },
        ),
        "Temur War Shaman" => s(
            &[
                "When this creature enters, manifest the top card of your library.",
                "Whenever a permanent you control is turned face up, if it's a creature, you may have it fight target creature you don't control.",
            ],
            |d, _| {
                lane(d);
                on(d, When::Enters, vec![], vec![manifest_top()]);
                may(d, CREATURE_UP, vec![OPP_CREATURE], vec![e(W4cFacedownEffect::FightThat(0))]);
            },
        ),
        "Den Protector" => s(
            &[
                "Creatures with power less than this creature's power can't block it.",
                "Megamorph {1}{G}",
                "When this creature is turned face up, return target card from your graveyard to your hand.",
            ],
            |d, _| {
                megamorph(d, "{1}{G}");
                d.not_blocked_by_lesser_power = true;
                on(d, When::TurnedFaceUp, vec![graveyard_cards(false, Controller::You)], vec![Effect::Bounce(0)]);
            },
        ),
        "Hidden Dragonslayer" => s(
            &[
                "Megamorph {2}{W}",
                "When this creature is turned face up, destroy target creature with power 4 or greater an opponent controls.",
            ],
            |d, _| {
                megamorph(d, "{2}{W}");
                let big = Filter { creature_min_power: Some(4), ..OPP_CREATURE };
                on(d, When::TurnedFaceUp, vec![big], vec![Effect::Destroy(0)]);
            },
        ),
        "Silumgar Assassin" => s(
            &[
                "Creatures with power greater than this creature's power can't block it.",
                "Megamorph {2}{B}",
                "When this creature is turned face up, destroy target creature with power 3 or less an opponent controls.",
            ],
            |d, _| {
                megamorph(d, "{2}{B}");
                d.mana_ext.w4c_facedown.not_blocked_by_greater_power = true;
                let small = Filter { creature_max_power: Some(3), ..OPP_CREATURE };
                on(d, When::TurnedFaceUp, vec![small], vec![Effect::Destroy(0)]);
            },
        ),
        "Stratus Dancer" => s(
            &[
                "Megamorph {1}{U}",
                "When this creature is turned face up, counter target instant or sorcery spell.",
            ],
            |d, _| {
                megamorph(d, "{1}{U}");
                let target = Filter { spell_instant_or_sorcery: true, ..SPELL };
                on(d, When::TurnedFaceUp, vec![target], vec![Effect::Counter(0)]);
            },
        ),
        "Salt Road Ambushers" => s(
            &[
                "Whenever another permanent you control is turned face up, if it's a creature, put two +1/+1 counters on it.",
                "Megamorph {3}{G}{G}",
            ],
            |d, _| {
                megamorph(d, "{3}{G}{G}");
                let when = When::W4cFacedown(W4cFacedownWhen::YoursTurnedUp { creature: true, another: true, once: false });
                on(d, when, vec![], vec![e(W4cFacedownEffect::CountersThat { n: 2, if_creature: true })]);
            },
        ),
        "Secret Plans" => s(
            &[
                "Face-down creatures you control get +0/+1.",
                "Whenever a permanent you control is turned face up, draw a card.",
            ],
            |d, _| {
                lane(d);
                static_on(d, Scope::W4cFacedownYours, false, Keywords::NONE);
                d.statics.last_mut().expect("just pushed").toughness = 1;
                on(d, ANY_UP, vec![], vec![draw(1)]);
            },
        ),
        "Mastery of the Unseen" => s(
            &[
                "Whenever a permanent you control is turned face up, you gain 1 life for each creature you control.",
                "{3}{W}: Manifest the top card of your library.",
            ],
            |d, _| {
                lane(d);
                on(d, ANY_UP, vec![], vec![Effect::GainLifePerCreatureYouControl]);
                activated(d, "{3}{W}", false, vec![], vec![manifest_top()]);
            },
        ),
        "They Came from the Pipes" => s(
            &[
                "When this enchantment enters, manifest dread twice.",
                "Whenever a face-down creature you control enters, draw a card.",
            ],
            |d, _| {
                lane(d);
                on(d, When::Enters, vec![], vec![manifest_dread(), manifest_dread()]);
                on(d, FACE_DOWN_ENTERS, vec![], vec![draw(1)]);
            },
        ),
        "True Identity" => s(
            &[
                "Whenever this enchantment or another permanent you control is turned face up, scry 1, then draw a card. This ability triggers only once each turn.",
                "Disguise {W}",
            ],
            |d, _| {
                disguise(d, "{W}");
                let when = When::W4cFacedown(W4cFacedownWhen::YoursTurnedUp { creature: false, another: false, once: true });
                on(d, when, vec![], vec![Effect::Scry { n: 1 }, draw(1)]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_FACEDOWN_SCRIPTED: &[&str] = &[
    "Hooded Hydra",
    "Scroll of Fate",
    "Trail of Mystery",
    "Orochi Soul-Reaver",
    "Ainok Survivalist",
    "Deathmist Raptor",
    "Experiment Twelve",
    "Thieving Amalgam",
    "Whisperwood Elemental",
    "Glitch Interpreter",
    "Growing Dread",
    "Kaust, Eyes of the Glade",
    "Showstopping Surprise",
    "Temur War Shaman",
    "Den Protector",
    "Hidden Dragonslayer",
    "Silumgar Assassin",
    "Stratus Dancer",
    "Salt Road Ambushers",
    "Secret Plans",
    "Mastery of the Unseen",
    "They Came from the Pipes",
    "True Identity",
];
