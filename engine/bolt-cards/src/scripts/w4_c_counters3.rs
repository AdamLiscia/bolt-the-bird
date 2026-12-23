//! Cards push 4, core lane counters3: entering with counters others give, state triggers on counters
//! and "for each kind of counter" (bolt-core game/w4c_counters3.rs). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/w4_c_counters3.rs.

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as CountDo, W3cAEffect as Count, W3cAOn as On, W3cAStat as Stat, W3cATo as To,
    W3cAWhat as What, W3cAWho as W,
};
use bolt_core::{
    LpNEffect, LpOEffect, LpPaEffect, T8Effect, W3cHEffect as Op, W3cHFrom as At, W3cHKinds as Kinds,
    W3cHWhen, W4cCounters2Effect as Do2, W4cCounters3Effect as Do, W4cCounters3When as State,
    W4cCounters3Whom as Whom, W4cTargetsRule, W4cTargetsTotal, W4C_COUNTERS3_NECRODERMIS,
};

const DRAW: Effect = Effect::Draw { who: Who::You, n: 1 };

const fn h(e: Op) -> Effect {
    Effect::LaneW3cH(e)
}

const fn c3(e: Do) -> Effect {
    Effect::LaneW4cCounters3(e)
}

/// Turns the hooks of game/w4c_counters3.rs on.
fn counters3(d: &mut CardDef) {
    d.lp_pb.w4c_counters3.on = true;
}

const NONLAND_PERMANENT: Filter = Filter {
    controller: Controller::Any,
    ..OPP_NONLAND
};

const LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    ..Filter::ANY
};

/// "Target permanent or player".
const PERMANENT_OR_PLAYER: Filter = Filter {
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Dark Depths" => s(
            &[
                "Dark Depths enters with ten ice counters on it.",
                "{3}: Remove an ice counter from Dark Depths.",
                "When Dark Depths has no ice counters on it, sacrifice it. If you do, create Marit Lage, a legendary 20/20 black Avatar creature token with flying and indestructible.",
            ],
            |d, t| {
                d.lp_pb.w3c_h.on = true;
                d.lp_pb.w3c_h.enters_with = Some((Kinds::OWN, 10));
                let melt = Op::Remove { from: At::Source, kinds: Kinds::OWN, n: 1, up_to: false };
                activated(d, "{3}", false, vec![], vec![h(melt)]);
                let wake = Do::SacrificeSourceThenToken { def: t.grown("marit_lage") };
                on(d, When::W4cCounters3(State::HasNoOwnCounters), vec![], vec![c3(wake)]);
            },
        ),
        "Investigator's Journal" => s(
            &[
                "This artifact enters with a number of suspect counters on it equal to the greatest number of creatures a player controls.",
                "{2}, {T}, Remove a suspect counter from this artifact: Draw a card.",
                "{2}, Sacrifice this artifact: Draw a card.",
            ],
            |d, _| {
                counters3(d);
                d.lp_pb.w3c_h.on = true;
                d.lp_pb.w4c_counters3.enters_with_greatest_creatures = true;
                let n = activated(d, "{2}", true, vec![], vec![DRAW]);
                d.activated[n].w3c_h.remove = Some((Kinds::OWN, 1));
                let n = activated(d, "{2}", false, vec![], vec![DRAW]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Strong, the Brutish Thespian" => s(
            &[
                "Ward {2}",
                "Enrage — Whenever Strong is dealt damage, you get three rad counters and put three +1/+1 counters on Strong.",
                "You gain life rather than lose life from radiation.",
            ],
            |d, _| {
                counters3(d);
                d.ward = ManaCost::parse("{2}");
                d.lp_pb.w4c_counters3.radiation_heals = true;
                // Trigger 1 is the rad trigger, as Screeching Scorchbeast's.
                let rad = LpNEffect::GetRad { who: Who::You, each_player: false, n: 3, trigger: 1 };
                let grow = h(Op::Put { on: At::Source, kind: Kinds::PLUS, n: 3 });
                on(d, When::DealtDamage, vec![], vec![Effect::LaneLpN(rad), grow]);
                on(d, When::Never, vec![], vec![Effect::LaneT8(T8Effect::RadMill)]);
            },
        ),
        "Bloatfly Swarm" => s(
            &[
                "This creature enters with five +1/+1 counters on it.",
                "If damage would be dealt to this creature while it has a +1/+1 counter on it, prevent that damage, remove that many +1/+1 counters from it, then give each player a rad counter for each +1/+1 counter removed this way.",
            ],
            |d, _| {
                counters3(d);
                d.enters_counters = Some((5, Condition::Always));
                d.lp_pb.w4c_counters3.damage_becomes_rad = true;
                // The rad trigger each player with rad counters gets (this card is its source).
                on(d, When::Never, vec![], vec![Effect::LaneT8(T8Effect::RadMill)]);
            },
        ),
        "Curator Beastie" => s(
            &[
                "Colorless creatures you control enter with two additional +1/+1 counters on them.",
                "Whenever this creature enters or attacks, manifest dread.",
            ],
            |d, _| {
                counters3(d);
                d.lp_pb.w4c_counters3.colorless_enter_plus = 2;
                on(d, When::Enters, vec![], vec![c3(Do::ManifestDread)]);
                on(d, When::Attacks, vec![], vec![c3(Do::ManifestDread)]);
            },
        ),
        "Dearly Departed" => s(
            &[
                "As long as this creature is in your graveyard, each Human creature you control enters with an additional +1/+1 counter on it.",
            ],
            |d, _| {
                counters3(d);
                d.lp_pb.w4c_counters3.graveyard_enter_plus = Some("Human");
            },
        ),
        "Skyship Plunderer" => s(
            &[
                "Whenever this creature deals combat damage to a player, for each kind of counter on target permanent or player, give that permanent or player another counter of that kind.",
            ],
            |d, _| {
                let another = c3(Do::AnotherOfEachKind { slot: 0 });
                on(d, When::DealsCombatDamageToPlayer, vec![PERMANENT_OR_PLAYER], vec![another]);
            },
        ),
        "Exotic Pets" => s(
            &["Create two 1/1 blue Fish creature tokens with \"This token can't be blocked.\" Then for each kind of counter among creatures you control, put a counter of that kind on either of those tokens."],
            |d, t| {
                let def = t.grown("fish_1_1_blue_unblockable");
                spell(d, vec![], vec![c3(Do::TwoTokensShareKinds { def })]);
            },
        ),
        "Assemble the Entmoot" => s(
            &[
                "Creatures you control have reach.",
                "Sacrifice this enchantment: Create three tapped X/X green Treefolk creature tokens, where X is the amount of life you gained this turn. Put a reach counter on each of them.",
            ],
            |d, t| {
                static_on(d, Scope::YourCreatures, false, Keywords::REACH);
                let def = t.grown("treefolk_x_green");
                let trees = Do::ThreeTappedLifeGainedTokens { def, counter: Keywords::REACH };
                let n = activated(d, "", false, vec![], vec![c3(trees)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Veiled Ascension" => s(
            &[
                "When this enchantment enters, put a flying counter on each face-down creature you control.",
                "Face-down creatures you control enter with a flying counter on them.",
                "At the beginning of your upkeep, you may cloak the top card of your library.",
            ],
            |d, _| {
                counters3(d);
                on(d, When::Enters, vec![], vec![c3(Do::PutOnEachFaceDown(Keywords::FLYING))]);
                d.lp_pb.w4c_counters3.others_enter_with = Some((Whom::FaceDownCreatures, Keywords::FLYING));
                let cloak = Effect::LaneLpO(LpOEffect::CloakTop);
                may(d, When::Upkeep { your_turn_only: true }, vec![], vec![cloak]);
            },
        ),
        // A Room (CR 709.5), as Bottomless Pool // Locker Room.
        "Experimental Lab // Staff Room" => s(
            &[
                "When you unlock this door, manifest dread, then put two +1/+1 counters and a trample counter on that creature.",
                "Split: Whenever a creature you control deals combat damage to a player, turn that creature face up or put a +1/+1 counter on it.",
            ],
            |d, _| {
                counters3(d);
                d.zones.room = true;
                omen(d, Ability::new(vec![], vec![]));
                let grow = c3(Do::PutOnManifested { plus: 2, keyword: Keywords::TRAMPLE });
                on(d, When::UnlockThisDoor(0), vec![], vec![c3(Do::ManifestDread), grow]);
                conditional(
                    d,
                    When::W3cH(W3cHWhen::YourCreatureHitsPlayer),
                    Condition::LpBDoorUnlocked(1),
                    vec![],
                    vec![c3(Do::TurnFaceUpOrPlus)],
                );
            },
        ),
        "Slippery Bogbonder" => s(
            &["When this creature enters, put a hexproof counter on target creature. Then move any number of counters from among creatures you control onto that creature."],
            |d, _| {
                let hexproof = h(Op::Put { on: At::Slot(0), kind: Kinds::Keyword(Keywords::HEXPROOF), n: 1 });
                on(d, When::Enters, vec![CREATURE], vec![hexproof, c3(Do::MoveAnyOnto { slot: 0 })]);
            },
        ),
        "Storm of Forms" => s(
            &[
                "When you cast this spell, copy it for each kind of counter among permanents you control. You may choose new targets for the copies.",
                "Return target nonland permanent to its owner's hand.",
            ],
            |d, _| {
                on(d, When::YouCastThis, vec![], vec![c3(Do::CopySpellForEachKind)]);
                spell(d, vec![NONLAND_PERMANENT], vec![Effect::Bounce(0)]);
            },
        ),
        "Blitzball Stadium" => s(
            &[
                "When this artifact enters, support X.",
                "Go for the Goal! — {3}, {T}: Until end of turn, target creature gains \"Whenever this creature deals combat damage to a player, draw a card for each kind of counter on it\" and it can't be blocked this turn.",
            ],
            |d, _| {
                counters3(d);
                d.lp_pb.w4c_counters3.triggers_know_x = true;
                // The granted trigger is counters2's; what's on a creature that left is lane H's.
                d.lp_pb.w4c_counters2.on = true;
                d.lp_pb.w3c_h.on = true;
                // Support X (CR 701.41): "up to X other target creatures", twelve slots as Run the Play.
                const UP_TO: u8 = 12;
                let any = Filter { up_to_x: true, other: true, ..CREATURE };
                let plus = (0..UP_TO).map(|slot| Effect::Counters { slot, n: 1 }).collect();
                let support = up_to(vec![any; UP_TO as usize], plus);
                d.triggers.push(Trigger { when: When::Enters, ability: support });
                on(d, When::Never, vec![], vec![c3(Do::DrawForEachKindOnEventObject)]);
                let goal = Effect::LaneW4cCounters2(Do2::GrantHitTrigger { slot: 0, trigger: 1 });
                let past = Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE };
                activated(d, "{3}", true, vec![CREATURE], vec![goal, past]);
            },
        ),
        "Zack Fair" => s(
            &[
                "Zack Fair enters with a +1/+1 counter on it.",
                "{1}, Sacrifice Zack Fair: Target creature you control gains indestructible until end of turn. Put Zack Fair's counters on that creature and attach an Equipment that was attached to Zack Fair to that creature.",
            ],
            |d, _| {
                counters3(d);
                d.lp_pb.w3c_h.on = true; // keeps which counters he had
                d.lp_pb.w4c_counters3.remembers_equipment = true;
                d.enters_counters = Some((1, Condition::Always));
                let safe = Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE };
                let effects = vec![safe, c3(Do::HandOverTo { slot: 0 })];
                let n = activated(d, "{1}", false, vec![YOUR_CREATURE], effects);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Tayam, Luminous Enigma" => s(
            &[
                "Each other creature you control enters with an additional vigilance counter on it.",
                "{3}, Remove three counters from among creatures you control: Mill three cards, then return a permanent card with mana value 3 or less from your graveyard to the battlefield.",
            ],
            |d, _| {
                counters3(d);
                d.lp_pb.w3c_h.on = true;
                d.lp_pb.w4c_counters3.others_enter_with = Some((Whom::Creatures, Keywords::VIGILANCE));
                let back = c3(Do::MillThenReturnPermanent { mill: 3, mv: 3 });
                let n = activated(d, "{3}", false, vec![], vec![back]);
                d.activated[n].w3c_h.among_creatures = 3;
            },
        ),
        "Denry Klin, Editor in Chief" => s(
            &[
                "Denry Klin enters with your choice of a +1/+1, first strike, or vigilance counter on it.",
                "Whenever a nontoken creature you control enters, if Denry Klin has counters on it, put the same number of each kind of counter on that creature.",
            ],
            |d, _| {
                counters3(d);
                d.lp_pb.w3c_h.on = true;
                d.lp_pb.w4c_counters3.enters_with_choice = &[
                    Kinds::PLUS,
                    Kinds::Keyword(Keywords::FIRST_STRIKE),
                    Kinds::Keyword(Keywords::VIGILANCE),
                ];
                let when = When::W4cCounters3(State::NontokenCreatureEntersWhileCountered);
                on(d, when, vec![], vec![c3(Do::PutSameOnEntered)]);
            },
        ),
        "Winding Constrictor" => s(
            &[
                "If one or more counters would be put on an artifact or creature you control, that many plus one of each of those kinds of counters are put on that permanent instead.",
                "If you would get one or more counters, you get that many plus one of each of those kinds of counters instead.",
            ],
            |d, _| {
                counters3(d);
                d.lp_pb.w4c_counters3.your_counters_plus_one = true;
            },
        ),
        "Moira Brown, Guide Author" => s(
            &[
                "When Moira Brown enters, create a colorless Book Equipment artifact token named Wasteland Survival Guide with \"Equipped creature gets +1/+1 for each quest counter among permanents you control\" and equip {1}.",
                "Whenever you attack, put a quest counter on target nonland permanent you control.",
            ],
            |d, t| {
                let guide = Effect::CreateToken { who: Who::You, def: t.grown("wasteland_survival_guide"), n: 1 };
                on(d, When::Enters, vec![], vec![guide]);
                let yours = Filter { controller: Controller::You, ..NONLAND_PERMANENT };
                let quest = h(Op::Put { on: At::Slot(0), kind: Kinds::QUEST, n: 1 });
                on(d, When::YouAttack, vec![yours], vec![quest]);
            },
        ),
        "Garruk Relentless" => s(
            &[
                "When Garruk has two or fewer loyalty counters on him, transform him.",
                "0: Garruk deals 3 damage to target creature. That creature deals damage equal to its power to him.",
                "0: Create a 2/2 green Wolf creature token.",
                "Back: +1: Create a 1/1 black Wolf creature token with deathtouch.",
                "Back: −1: Sacrifice a creature. If you do, search your library for a creature card, reveal it, put it into your hand, then shuffle.",
                "Back: −3: Creatures you control gain trample and get +X/+X until end of turn, where X is the number of creature cards in your graveyard.",
            ],
            |d, t| {
                on(d, When::W4cCounters3(State::LoyaltyAtMost(2)), vec![], vec![c3(Do::TransformSource)]);
                let bite = Effect::Damage { amount: 3, kicked: None, to: Recipient::Target(0) };
                // Its power as it is after his damage; he may be gone by then.
                let him = CountDo::DamageBy(On::Slot(0), To::Objects(On::Source));
                let back = Count::Run(N::It(Stat::Power), him).effect();
                loyalty(d, 0, Ability::new(vec![CREATURE], vec![bite, back]));
                loyalty(d, 0, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.wolf_green, n: 1 }]));
                let b = d.back.as_mut().expect("Garruk, the Veil-Cursed");
                let wolf = Effect::CreateToken { who: Who::You, def: t.grown("wolf_1_1_black_deathtouch"), n: 1 };
                loyalty(b, 1, Ability::new(vec![], vec![wolf]));
                // Without a creature to sacrifice the search is skipped.
                let feed = Effect::LaneLpPa(LpPaEffect::SacrificeCreatureIfYouDo);
                loyalty(b, -1, Ability::new(vec![], vec![feed, search(SearchFor::CreatureMvAtLeast(0), SearchTo::Hand)]));
                let yours = On::Each(W::You, What::CREATURE);
                let trample = Count::Grant(yours, Keywords::TRAMPLE).effect();
                let grow = CountDo::Pump { on: yours, power: 1, toughness: 1 };
                let grow = Count::Run(N::Cards(W::You, What::CREATURE), grow).effect();
                loyalty(b, -3, Ability::new(vec![], vec![trample, grow]));
            },
        ),
        "Myriad Construct" => s(
            &[
                "Kicker {3}",
                "If this creature was kicked, it enters with a +1/+1 counter on it for each nonbasic land your opponents control.",
                "When this creature becomes the target of a spell, sacrifice it and create a number of 1/1 colorless Construct artifact creature tokens equal to its power.",
            ],
            |d, t| {
                counters3(d);
                d.kicker = ManaCost::parse("{3}");
                d.lp_pb.w4c_counters3.kicked_plus_per_nonbasic = true;
                let def = t.grown("construct_1_1_artifact");
                let shatter = c3(Do::SacrificeSourceThenPowerTokens { def });
                on(d, When::BecomesTargetOfSpell, vec![], vec![shatter]);
            },
        ),
        "Omarthis, Ghostfire Initiate" => s(
            &[
                "Omarthis enters with X +1/+1 counters on it.",
                "Whenever you put one or more +1/+1 counters on another colorless creature, you may put a +1/+1 counter on Omarthis.",
                "When Omarthis dies, manifest a number of cards from the top of your library equal to the number of counters on it.",
            ],
            |d, _| {
                counters3(d);
                d.lp_pb.w3c_h.on = true; // keeps how many counters it had
                d.enters_with_x_counters = true;
                let grow = h(Op::Put { on: At::Source, kind: Kinds::PLUS, n: 1 });
                may(d, When::W4cCounters3(State::YouPutPlusOnOtherColorless), vec![], vec![grow]);
                on(d, When::Dies, vec![], vec![c3(Do::ManifestPerCounter)]);
            },
        ),
        "Wakanda Forever!" => s(
            &["Reveal the top six cards of your library. You may put a permanent card from among them onto the battlefield with an indestructible counter on it. You may put a permanent card from among them into your hand. Put the rest into your graveyard."],
            |d, _| {
                let both = Do::RevealTopFieldAndHand { n: 6, keyword: Keywords::INDESTRUCTIBLE };
                spell(d, vec![], vec![c3(both)]);
            },
        ),
        "Mari, the Killing Quill" => s(
            &[
                "Whenever a creature an opponent controls dies, exile it with a hit counter on it.",
                "Assassins, Mercenaries, and Rogues you control have deathtouch and \"Whenever this creature deals combat damage to a player, you may remove a hit counter from a card that player owns in exile. If you do, draw a card and create two Treasure tokens.\"",
            ],
            |d, t| {
                const KILLERS: &[&str] = &["Assassin", "Mercenary", "Rogue"];
                counters3(d);
                on(d, When::LpVOpponentCreatureDiesIt, vec![], vec![c3(Do::ExileWithHitCounter)]);
                static_on(d, Scope::W4cCounters3YoursOfTypes(KILLERS), false, Keywords::DEATHTOUCH);
                let treasures = Effect::CreateToken { who: Who::You, def: t.treasure, n: 2 };
                let effects = vec![c3(Do::MayTakeHitCounter), DRAW, treasures];
                on(d, When::W4cCounters3(State::YourTypeHitsPlayer(KILLERS)), vec![], effects);
            },
        ),
        "Sin, Unending Cataclysm" => s(
            &[
                "As Sin enters, remove all counters from any number of artifacts, creatures, and enchantments. Sin enters with X +1/+1 counters on it, where X is twice the number of counters removed this way.",
                "When Sin dies, put its counters on target creature you control, then shuffle this card into its owner's library.",
            ],
            |d, _| {
                counters3(d);
                d.lp_pb.w3c_h.on = true; // keeps which counters it had
                d.lp_pb.w4c_counters3.enters_taking_counters_twice = true;
                let hand_over = c3(Do::HandOverTo { slot: 0 });
                let back = Effect::ShuffleSourceFromGraveyardIntoLibrary;
                on(d, When::Dies, vec![YOUR_CREATURE], vec![hand_over, back]);
            },
        ),
        "The Flood of Mars" => s(
            &[
                "Water Always Wins — Whenever this creature attacks, put a flood counter on another target creature or land. If it's a creature, it becomes a copy of this creature. If it's a land, it becomes an Island in addition to its other types.",
            ],
            |d, _| {
                counters3(d);
                d.lp_pb.w4c_counters2.on = true; // the flood counter is one of its named kinds
                let other = Filter { creatures: true, other: true, ..LAND };
                on(d, When::Attacks, vec![other], vec![c3(Do::Flood { slot: 0 })]);
            },
        ),
        "The War in Heaven" => s(
            &[
                "I — You draw three cards and you lose 3 life.",
                "II — Mill three cards.",
                "III — Choose up to three target creature cards with total mana value 8 or less in your graveyard. Return each of them to the battlefield with a necrodermis counter on it. They're artifacts in addition to their other types.",
            ],
            |d, _| {
                counters3(d);
                d.lp_pb.w4c_counters2.on = true; // the necrodermis counter is one of its named kinds
                let lose = Effect::LoseLife { who: Who::You, n: 3 };
                chapter(d, 1, Ability::new(vec![], vec![draw(3), lose]));
                chapter(d, 2, Ability::new(vec![], vec![Effect::Mill { who: Who::You, n: 3 }]));
                let total = W4cTargetsTotal::ManaValueAtMost(8);
                let w4c = W4cTargetsRule { total, ..W4cTargetsRule::NONE };
                let card = Filter { w4c, ..graveyard_cards(true, Controller::You) };
                let back = Do::ReturnTargetsAsArtifacts { counter: W4C_COUNTERS3_NECRODERMIS };
                chapter(d, 3, up_to(vec![card; 3], vec![c3(back)]));
            },
        ),
        _ => None,
    }
}

pub const W4_C_COUNTERS3_SCRIPTED: &[&str] = &[
    "Dark Depths",
    "Investigator's Journal",
    "Strong, the Brutish Thespian",
    "Bloatfly Swarm",
    "Curator Beastie",
    "Dearly Departed",
    "Skyship Plunderer",
    "Exotic Pets",
    "Assemble the Entmoot",
    "Veiled Ascension",
    "Experimental Lab // Staff Room",
    "Slippery Bogbonder",
    "Storm of Forms",
    "Blitzball Stadium",
    "Zack Fair",
    "Tayam, Luminous Enigma",
    "Denry Klin, Editor in Chief",
    "Winding Constrictor",
    "Moira Brown, Guide Author",
    "Garruk Relentless",
    "Myriad Construct",
    "Omarthis, Ghostfire Initiate",
    "Wakanda Forever!",
    "Mari, the Killing Quill",
    "Sin, Unending Cataclysm",
    "The Flood of Mars",
    "The War in Heaven",
];
