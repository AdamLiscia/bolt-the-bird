//! Push 4 core, lane become: permanents that become a creature, or stop being one. Card text:
//! assets/CMD_oracle_ext.json. Engine: bolt-core/src/game/w4c_become.rs. Tests:
//! tests/w4_c_become.rs.

use super::*;
use bolt_core::{
    RestrictedManaUse, W4cBecomeEffect, W4cBecomeForm, W4cBecomePt, W4cBecomeWhen, W4cBecomeWho,
};

const BLUE: Option<[bool; 5]> = Some([false, true, false, false, false]);
const RED: Option<[bool; 5]> = Some([false, false, false, true, false]);
const GREEN: Option<[bool; 5]> = Some([false, false, false, false, true]);

static HYDRA: W4cBecomeForm = W4cBecomeForm {
    colors: GREEN,
    subtypes: &["Hydra"],
    ..W4cBecomeForm::new(W4cBecomePt::X)
};
static CITIZEN: W4cBecomeForm = W4cBecomeForm {
    subtypes: &["Citizen"],
    keywords: &[Keywords::HASTE],
    ..W4cBecomeForm::new(W4cBecomePt::TwiceYourGates)
};
static NIGHTMARE_GOD: W4cBecomeForm = W4cBecomeForm {
    legendary: true,
    subtypes: &["Nightmare", "God"],
    keywords: &[Keywords::MENACE, Keywords::DEATHTOUCH],
    ..W4cBecomeForm::new(W4cBecomePt::Fixed(6, 6))
};
static DRAGON: W4cBecomeForm = W4cBecomeForm {
    colors: RED,
    only: Some("Dragon"),
    keywords: &[Keywords::FLYING],
    ..W4cBecomeForm::new(W4cBecomePt::Fixed(4, 4))
};
static LEGENDARY_DRAGON: W4cBecomeForm = W4cBecomeForm {
    legendary: true,
    keywords: &[Keywords::FLYING, Keywords::INDESTRUCTIBLE, Keywords::HASTE],
    colors: RED,
    only: Some("Dragon"),
    ..W4cBecomeForm::new(W4cBecomePt::Fixed(4, 4))
};
static BIRD: W4cBecomeForm = W4cBecomeForm {
    colors: BLUE,
    only: Some("Bird"),
    keywords: &[Keywords::FLYING, Keywords::HEXPROOF],
    combat_damage_trigger: Some(0),
    ..W4cBecomeForm::new(W4cBecomePt::Fixed(3, 3))
};
static ELEMENTAL: W4cBecomeForm = W4cBecomeForm {
    subtypes: &["Elemental"],
    keywords: &[Keywords::TRAMPLE, Keywords::HASTE],
    ..W4cBecomeForm::new(W4cBecomePt::SourcePower)
};
static ARTIFACT_MANA_VALUE: W4cBecomeForm = W4cBecomeForm {
    artifact: true,
    ..W4cBecomeForm::new(W4cBecomePt::ManaValue)
};
static FLYING_ARTIFACT_4_4: W4cBecomeForm = W4cBecomeForm {
    artifact: true,
    keywords: &[Keywords::FLYING],
    ..W4cBecomeForm::new(W4cBecomePt::Fixed(4, 4))
};
static ARTIFACT_4_5: W4cBecomeForm = W4cBecomeForm {
    artifact: true,
    ..W4cBecomeForm::new(W4cBecomePt::Fixed(4, 5))
};

const YOUR_LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    controller: Controller::You,
    ..Filter::ANY
};
const YOUR_PLANESWALKER: Filter = Filter {
    players: false,
    creatures: false,
    controller: Controller::You,
    ..Filter::ANY
};
const ARTIFACT_OR_CREATURE: Filter = Filter {
    players: false,
    planeswalkers: false,
    artifacts: true,
    ..Filter::ANY
};

fn lane(e: W4cBecomeEffect) -> Effect {
    Effect::LaneW4cBecome(e)
}

fn becomes(who: W4cBecomeWho, form: &'static W4cBecomeForm) -> Effect {
    lane(W4cBecomeEffect::Become(who, form))
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Entering as Den of the Bugbear's (w3_l11).
        "Lair of the Hydra" => s(
            &[
                "If you control two or more other lands, this land enters tapped.",
                "{T}: Add {G}.",
                "{X}{G}: Until end of turn, this land becomes an X/X green Hydra creature. It's still a land. X can't be 0.",
            ],
            |d, _| {
                d.enters_tapped_unless_at_most_lands = Some(1);
                d.mana = Some(ManaSource::of(&[Color::Green]));
                activated(d, "{X}{G}", false, vec![], vec![becomes(W4cBecomeWho::Source, &HYDRA)]);
            },
        ),
        "Sage of the Maze" => s(
            &[
                "{T}: Add two mana in any combination of colors.",
                "{T}: Until end of turn, target land you control becomes an X/X Citizen creature with haste in addition to its other types, where X is twice the number of Gates you control. Activate only as a sorcery.",
                "Tap an untapped Gate you control: Untap this creature.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                d.mana_amount = 2;
                let n = activated(d, "", true, vec![YOUR_LAND], vec![becomes(W4cBecomeWho::Targets, &CITIZEN)]);
                d.activated[n].sorcery = true;
                let gate = Filter { subtype: Some("Gate"), ..YOUR_LAND };
                let n = activated(d, "", false, vec![], vec![Effect::UntapSelf]);
                d.activated[n].tap_named_permanent = Some(gate);
            },
        ),
        // Its own entering counts, as for Eidolon of Blossoms (pg_b).
        "Cacophony Unleashed" => s(
            &[
                "When this enchantment enters, if you cast it, destroy all nonenchantment creatures.",
                "Whenever this enchantment or another enchantment you control enters, until end of turn, this enchantment becomes a legendary 6/6 Nightmare God creature with menace and deathtouch. It's still an enchantment.",
            ],
            |d, _| {
                let destroy = lane(W4cBecomeEffect::DestroyNonenchantmentCreatures);
                conditional(d, When::Enters, Condition::CastIt, vec![], vec![destroy]);
                let form = becomes(W4cBecomeWho::Source, &NIGHTMARE_GOD);
                on(d, When::EnchantmentYouControlEnters, vec![], vec![form]);
            },
        ),
        "Sarkhan the Masterless" => s(
            &[
                "Whenever a creature attacks you or a planeswalker you control, each Dragon you control deals 1 damage to that creature.",
                "+1: Until end of turn, each planeswalker you control becomes a 4/4 red Dragon creature and gains flying.",
                "\u{2212}3: Create a 4/4 red Dragon creature token with flying.",
            ],
            |d, t| {
                let ping = lane(W4cBecomeEffect::EachOfYoursDamagesThatCreature("Dragon", 1));
                on(d, When::LpNCreatureAttacksYou, vec![], vec![ping]);
                loyalty(d, 1, Ability::new(vec![], vec![becomes(W4cBecomeWho::YourPlaneswalkers, &DRAGON)]));
                let token = Effect::CreateToken { who: Who::You, def: t.dragon, n: 1 };
                loyalty(d, -3, Ability::new(vec![], vec![token]));
            },
        ),
        // The emblem's draw step as Phyrexian Arena's kin built on `EachDrawStep` (pg_b), "you" being
        // the emblem's owner.
        "Sarkhan, the Dragonspeaker" => s(
            &[
                "+1: Until end of turn, Sarkhan becomes a legendary 4/4 red Dragon creature with flying, indestructible, and haste.",
                "\u{2212}3: Sarkhan deals 4 damage to target creature.",
                "\u{2212}6: You get an emblem with \"At the beginning of your draw step, draw two additional cards\" and \"At the beginning of your end step, discard your hand.\"",
            ],
            |d, _| {
                loyalty(d, 1, Ability::new(vec![], vec![becomes(W4cBecomeWho::Source, &LEGENDARY_DRAGON)]));
                loyalty(d, -3, Ability::new(vec![CREATURE], vec![damage(4, Recipient::Target(0))]));
                conditional(d, When::Never, Condition::YourTurn, vec![], vec![draw(2)]);
                on(d, When::Never, vec![], vec![Effect::YouDiscardHand]);
                let end = When::EndStep { your_turn_only: true };
                let emblems = vec![
                    Effect::Emblem(EmblemKind::Triggered { when: When::EachDrawStep, trigger: 0 }),
                    Effect::Emblem(EmblemKind::Triggered { when: end, trigger: 1 }),
                ];
                loyalty(d, -6, Ability::new(vec![], emblems));
            },
        ),
        // Trigger 0 is the one the Birds gain. At most 20 targets.
        "Sparkshaper Visionary" => s(
            &["At the beginning of combat on your turn, choose any number of target planeswalkers you control. Until end of turn, they become 3/3 blue Bird creatures with flying, hexproof, and \"Whenever this creature deals combat damage to a player, scry 1.\""],
            |d, _| {
                on(d, When::Never, vec![], vec![Effect::Scry { n: 1 }]);
                let birds = becomes(W4cBecomeWho::Targets, &BIRD);
                let mut ability = Ability::new(vec![YOUR_PLANESWALKER; 20], vec![birds]);
                ability.min_targets = Some(0);
                d.triggers.push(Trigger { when: When::BeginCombatYourTurn, ability });
            },
        ),
        "Weeping Angel" => s(
            &[
                "Whenever an opponent casts a creature spell, this creature isn't a creature until end of turn.",
                "If this creature would deal combat damage to a creature, prevent that damage and that creature's owner shuffles it into their library.",
            ],
            |d, _| {
                let when = When::W4cBecome(W4cBecomeWhen::OpponentCastsCreature);
                on(d, when, vec![], vec![lane(W4cBecomeEffect::SourceIsntACreature)]);
                d.zones.w4c_become.combat_damage_shuffles = true;
            },
        ),
        "Corrupted Crossroads" => s(
            &[
                "{T}: Add {C}.",
                "{T}, Pay 1 life: Add one mana of any color. Spend this mana only to cast a spell with devoid.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let use_ = RestrictedManaUse::W4cBecomeDevoidSpell;
                let n = activated(d, "", true, vec![], vec![Effect::AddRestrictedMana { n: 1, use_ }]);
                d.activated[n].life = 1;
            },
        ),
        "Obuun, Mul Daya Ancestor" => s(
            &[
                "At the beginning of combat on your turn, up to one target land you control becomes an X/X Elemental creature with trample and haste until end of turn, where X is Obuun's power. It's still a land.",
                "Landfall \u{2014} Whenever a land you control enters, put a +1/+1 counter on target creature.",
            ],
            |d, _| {
                let land = becomes(W4cBecomeWho::Targets, &ELEMENTAL);
                let mut ability = Ability::new(vec![YOUR_LAND], vec![land]);
                ability.min_targets = Some(0);
                d.triggers.push(Trigger { when: When::BeginCombatYourTurn, ability });
                on(d, When::LandYouControlEnters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Sydri, Galvanic Genius" => s(
            &[
                "{U}: Target noncreature artifact becomes an artifact creature with power and toughness each equal to its mana value until end of turn.",
                "{W}{B}: Target artifact creature gains deathtouch and lifelink until end of turn.",
            ],
            |d, _| {
                let artifact = Filter { noncreature: true, ..ARTIFACT };
                let form = becomes(W4cBecomeWho::Targets, &ARTIFACT_MANA_VALUE);
                activated(d, "{U}", false, vec![artifact], vec![form]);
                let creature = Filter { artifact_cards: true, ..CREATURE };
                let keywords = Keywords::DEATHTOUCH.with(Keywords::LIFELINK);
                activated(d, "{W}{B}", false, vec![creature], vec![Effect::Grant { slot: 0, keywords }]);
            },
        ),
        "I Am Iron Man" => s(
            &[
                "Until end of turn, target artifact or creature becomes an artifact creature with base power and toughness 4/4 and gains flying.",
                "Draw a card.",
            ],
            |d, _| {
                let form = becomes(W4cBecomeWho::Targets, &FLYING_ARTIFACT_4_4);
                spell(d, vec![ARTIFACT_OR_CREATURE], vec![form, draw(1)]);
            },
        ),
        "Mind Transfer Protocol" => s(
            &[
                "Until end of turn, target artifact or creature becomes an artifact creature with base power and toughness 4/5.",
                "Draw a card.",
            ],
            |d, _| {
                let form = becomes(W4cBecomeWho::Targets, &ARTIFACT_4_5);
                spell(d, vec![ARTIFACT_OR_CREATURE], vec![form, draw(1)]);
            },
        ),
        // Parked, ready once merged:
        // - Interplanar Beacon, lane mana: a trigger on casting a planeswalker spell for 1 life, {C},
        //   and "{1}, {T}" once per pair of colors: two `W4cManaEffect::Add` of one mana each with
        //   `W4cManaUse::PlaneswalkerSpells`.
        // - Discreet Retreat, lane mana: Gift of Paradise's granted ability (w3_d16) once per color,
        //   two mana with `SubtypeSpellsOrAbilities` of the five outlaw types, and `W3cCast` with
        //   `first: true` and those subtypes for "your first outlaw spell each turn".
        // - Depthshaker Titan, lane p2 (melee granted to creatures): 20 targets at most of
        //   `Filter { noncreature: true, controller: You, ..ARTIFACT }`, `min_targets` 0, and a form
        //   with `artifact` and `sacrificed_at_end`, 3/3 (tested in tests/w4_c_become.rs).
        _ => None,
    }
}

/// The cards scripted in this module.
pub const W4_C_BECOME_SCRIPTED: &[&str] = &[
    "Lair of the Hydra",
    "Sage of the Maze",
    "Cacophony Unleashed",
    "Sarkhan the Masterless",
    "Sarkhan, the Dragonspeaker",
    "Sparkshaper Visionary",
    "Weeping Angel",
    "Corrupted Crossroads",
    "Obuun, Mul Daya Ancestor",
    "Sydri, Galvanic Genius",
    "I Am Iron Man",
    "Mind Transfer Protocol",
];
