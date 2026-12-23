//! Cards push 3, Standard lane S3 (handoff/push3/std_s3.json).
use super::*;
use bolt_core::{G13Effect, GrowPcEffect, LpPaEffect, LpPbEffect, LpPdEffect};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};
const YOUR_PERMANENT: Filter = PERMANENT.controlled_by(Controller::You);
const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);
const YOUR_OTHER_CREATURE: Filter = Filter {
    other: true,
    ..YOUR_CREATURE
};

/// Station (CR 702.184), as trc_ta's: an artifact creature at `at` charge counters.
fn station(d: &mut CardDef, at: u8) {
    let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
    d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
    d.activated[n].sorcery = true;
    d.activated[n].amount_from_victim_power = true;
    d.station_creature_at = at;
}

/// "[Basic / Mountain-] landcycling {2}", as Sylvan Reclamation's.
fn landcycling(d: &mut CardDef, what: SearchFor) {
    let n = activated(d, "{2}", false, vec![], vec![search(what, SearchTo::Hand)]);
    d.activated[n].from_hand_discard = true;
}

/// Empower Jace `n`, as Fatehold Charm's.
fn empower_jace(t: &Tokens, n: u8) -> Effect {
    g13(G13Effect::EmpowerJace {
        n,
        def: t.grown("jace_empower"),
    })
}

fn g13(e: G13Effect) -> Effect {
    Effect::LaneLpPb(LpPbEffect::G13(e))
}

/// A prepare card's spell half (its data isn't in `Oracle`), as week_wa's.
fn prepare(d: &mut CardDef, name: &str, cost: &str, instant: bool, spell: Ability) {
    d.prepare.card = true;
    d.omen = Some(bolt_core::Omen {
        name: name.into(),
        cost: ManaCost::parse(cost).expect("cost"),
        instant,
        spell,
    });
}

fn token(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

fn pump(slot: u8, power: i32, toughness: i32) -> Effect {
    Effect::Pump {
        slot,
        power,
        toughness,
    }
}

fn grant(slot: u8, keywords: Keywords) -> Effect {
    Effect::Grant { slot, keywords }
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn mine(what: Filter) -> Filter {
    what.controlled_by(Controller::You)
}

/// "Up to ..." triggered ability.
fn on_up_to(d: &mut CardDef, when: When, targets: Vec<Filter>, effects: Vec<Effect>) {
    d.triggers.push(Trigger {
        when,
        ability: up_to(targets, effects),
    });
}

const BASIC_LANDCYCLING: &str = "Basic landcycling {2}";

/// Recruit, as Patient Instructor's: the white Human Soldier.
fn recruit(t: &Tokens) -> Effect {
    Effect::GrowPd(bolt_core::GrowPdEffect::Recruit {
        def: t.grown("human_soldier_1_1_white"),
    })
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- trk ----
        "U.S.S. Enterprise-A, Free Spirit" => s(
            &[
                "Ward {2}",
                "When U.S.S. Enterprise-A enters, create three 1/1 red Officer creature tokens.",
                "Station",
                "6+ | Flying, lifelink",
            ],
            |d, t| {
                d.ward = ManaCost::parse("{2}");
                on(d, When::Enters, vec![], vec![token(t.grown("officer_1_1_red"), 3)]);
                station(d, 6);
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::LIFELINK);
            },
        ),
        "Armus, Skin of Evil" => s(
            &[
                "At the beginning of your end step, target opponent discards two cards.",
                "{2}{B}, Discard this card: Target creature gets -4/-4 until end of turn.",
            ],
            |d, _| {
                let lose = Effect::Discard { who: Who::TargetPlayer(0), n: 2 };
                on(d, When::EndStep { your_turn_only: true }, vec![OPPONENT], vec![lose]);
                let n = activated(d, "{2}{B}", false, vec![CREATURE], vec![pump(0, -4, -4)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Q Continuum" => s(
            &[
                "This land enters tapped unless you control two or more other lands.",
                "When this land enters untapped, choose one —",
                "• Target creature gets +1/+1 and gains vigilance until end of turn.",
                "• Surveil 1.",
                "{T}: Add {G}.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Green]));
                d.mana_ext.enters_tapped_unless_other_lands = 2;
                let grow = vec![pump(0, 1, 1), grant(0, Keywords::VIGILANCE)];
                on_modal(
                    d,
                    When::EntersUntapped,
                    None,
                    vec![
                        Ability::new(vec![CREATURE], grow),
                        Ability::new(vec![], vec![Effect::Surveil { n: 1 }]),
                    ],
                );
            },
        ),
        "Ghost of Illyria" => s(
            &["When this creature enters, exile up to one other target nonland permanent you control. Return that card to the battlefield under its owner's control at the beginning of the next end step."],
            |d, _| {
                let other = Filter { other: true, ..mine(OPP_NONLAND) };
                on_up_to(d, When::Enters, vec![other], vec![Effect::Flicker(0)]);
            },
        ),
        "Enterprise NX-01" => s(
            &[
                "When Enterprise NX-01 enters, tap target creature an opponent controls and put a stun counter on it.",
                "Station",
                "6+ | Flying, vigilance",
            ],
            |d, _| {
                on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::TapAndStun(0)]);
                station(d, 6);
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::VIGILANCE);
            },
        ),
        "Test of Loyalty" => s(
            &[
                "Choose one —",
                "• Plain, Simple Garak — Exile target card from a graveyard. Draw a card.",
                "• Of the Obsidian Order — Return target creature card from your graveyard to your hand.",
            ],
            |d, _| {
                let any = graveyard_cards(false, Controller::Any);
                let yours = graveyard_cards(true, Controller::You);
                modes(
                    d,
                    vec![
                        Ability::new(vec![any], vec![Effect::Exile(0), draw(1)]),
                        Ability::new(vec![yours], vec![Effect::Bounce(0)]),
                    ],
                );
            },
        ),
        "Khan, Despot by Design" => s(
            &["When Khan enters, he deals 1 damage to each opponent and each creature your opponents control."],
            |d, _| {
                let ping = Effect::DamageEachOpponentAndTheirs { amount: 1, player: true, planeswalkers: false };
                on(d, When::Enters, vec![], vec![ping]);
            },
        ),
        "Test of Identity" => s(
            &[
                "Choose one —",
                "• I Am Klingon — Target Klingon gets +1/+1 and gains double strike until end of turn.",
                "• I Am Starfleet — Discard a card. If you do, draw two cards.",
            ],
            |d, _| {
                let klingon = Filter { subtypes_any: &["Klingon"], ..PERMANENT };
                let grow = vec![pump(0, 1, 1), grant(0, Keywords::DOUBLE_STRIKE)];
                modes(
                    d,
                    vec![
                        Ability::new(vec![klingon], grow),
                        Ability::new(vec![], vec![Effect::DiscardThenDraw(2)]),
                    ],
                );
            },
        ),
        "U.S.S. Cerritos, Following Up" => s(
            &[
                "When U.S.S. Cerritos enters, create two 1/1 red Officer creature tokens.",
                "Station",
                "6+ | Flying",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![token(t.grown("officer_1_1_red"), 2)]);
                station(d, 6);
                d.keywords = d.keywords.with(Keywords::FLYING);
            },
        ),
        "DOT-7 Repair Squad" => s(
            &["{1}{W}: Untap target creature. Activate only as a sorcery and only once each turn."],
            |d, _| {
                let n = activated(d, "{1}{W}", false, vec![CREATURE], vec![Effect::UntapTarget(0)]);
                d.activated[n].sorcery = true;
                d.activated[n].once_each_turn = true;
            },
        ),
        "Federation Probe" => s(
            &[
                "When this creature enters, choose one —",
                "• Target creature gets +1/+1 until end of turn.",
                "• Surveil 1.",
            ],
            |d, _| {
                on_modal(
                    d,
                    When::Enters,
                    None,
                    vec![
                        Ability::new(vec![CREATURE], vec![pump(0, 1, 1)]),
                        Ability::new(vec![], vec![Effect::Surveil { n: 1 }]),
                    ],
                );
            },
        ),
        "A Good Day to Die" => s(
            &["Target creature gets +2/+0 until end of turn. When that creature dies this turn, you draw a card."],
            |d, _| {
                let trigger = d.triggers.len();
                let watch = Effect::DelayedWhenSlotDiesThisTurn { slot: 0, trigger };
                spell(d, vec![CREATURE], vec![pump(0, 2, 0), watch]);
                on(d, When::Never, vec![], vec![draw(1)]);
            },
        ),
        "Tenacious Drone" => s(
            &["When this creature dies, create a 1/1 colorless Borg artifact creature token."],
            |d, t| on(d, When::Dies, vec![], vec![token(t.grown("borg_1_1_artifact"), 1)]),
        ),
        // The opponent's creature is slot 0, so that "one or two" (CR 115.1) is the optional tail.
        "Common Goal" => s(
            &["One or two target creatures you control each deal damage equal to their power to target creature an opponent controls."],
            |d, _| {
                d.mana_ext.w4c_bugs4.damage_at_once = true;
                let bites = vec![Effect::Bite { from: 1, to: 0 }, Effect::Bite { from: 2, to: 0 }];
                let mut a = Ability::new(vec![OPP_CREATURE, YOUR_CREATURE, YOUR_CREATURE], bites);
                a.min_targets = Some(2);
                d.spell = Some(a);
            },
        ),
        "Photosynthetic Physician" => s(
            &["{G}, Exile this card from your graveyard: Create a 1/1 red Officer creature token. Activate only as a sorcery."],
            |d, t| renew(d, "{G}", vec![], vec![token(t.grown("officer_1_1_red"), 1)]),
        ),
        "Tricorder" => s(
            &[
                "Equipped creature gets +1/+1.",
                "Whenever equipped creature attacks, surveil 1.",
                "Equip {1}",
            ],
            |d, _| {
                attached(d, false, 1, 1, Keywords::NONE);
                on(d, When::EquippedAttacks, vec![], vec![Effect::Surveil { n: 1 }]);
                equip(d, "{1}");
            },
        ),
        "Romulus" => s(
            &[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {U} or {B}."],
            |d, _| gain_land(d, Color::Blue, Color::Black),
        ),
        // ---- fra ----
        "Stingcaster Mage" => s(
            &["When this creature enters, target instant or sorcery card in your graveyard gains flashback until end of turn. The flashback cost is equal to its mana cost."],
            |d, _| {
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::GrantFlashback(0)]);
            },
        ),
        "Flickering Hound" => s(
            &["Whenever you cast a creature spell, exile up to one other target creature you control, then return that card to the battlefield under its owner's control."],
            |d, _| {
                on_up_to(d, When::YouCastCreature, vec![YOUR_OTHER_CREATURE], vec![Effect::BlinkSlotToOwner(0)]);
            },
        ),
        "Frostbite Pyromental" => s(
            &[
                "Whenever this creature deals combat damage to a player, draw two cards.",
                "At the beginning of the end step, sacrifice this creature.",
            ],
            |d, _| {
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(2)]);
                on(d, When::EndStep { your_turn_only: false }, vec![], vec![Effect::SacrificeSource]);
            },
        ),
        "Restore with Empathy" => s(
            &["Return target permanent card from your graveyard to your hand. You gain 4 life."],
            |d, _| {
                let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
                spell(d, vec![card], vec![Effect::Bounce(0), gain(4)]);
            },
        ),
        "Vigorbloom Charm" => s(
            &[
                "Choose one —",
                "• Target permanent you control gains hexproof and indestructible until end of turn.",
                "• You draw a card and gain 3 life.",
                "• Put a +1/+1 counter on target creature you control. Then it fights target creature an opponent controls.",
            ],
            |d, _| {
                let both = Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE);
                let fight = vec![Effect::Counters { slot: 0, n: 1 }, Effect::FightBetween { a: 0, b: 1 }];
                modes(
                    d,
                    vec![
                        Ability::new(vec![YOUR_PERMANENT], vec![grant(0, both)]),
                        Ability::new(vec![], vec![draw(1), gain(3)]),
                        Ability::new(vec![YOUR_CREATURE, OPP_CREATURE], fight),
                    ],
                );
            },
        ),
        "Way of the Mentor" => s(
            &[
                "When Way of the Mentor enters, empower Jace 5.",
                "Whenever you gain life, put a loyalty counter on each planeswalker you control.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![empower_jace(t, 5)]);
                let each = Effect::GrowPc(GrowPcEffect::LoyaltyEachPlaneswalkerYouControl);
                on(d, When::YouGainLife, vec![], vec![each]);
            },
        ),
        "Divining Duelist" => s(
            &[
                "When this creature enters, choose one —",
                "• Tap target creature.",
                "• Untap target creature.",
                "• Draw a card, then discard a card.",
            ],
            |d, _| {
                on_modal(
                    d,
                    When::Enters,
                    None,
                    vec![
                        Ability::new(vec![CREATURE], vec![Effect::Tap(0)]),
                        Ability::new(vec![CREATURE], vec![Effect::UntapTarget(0)]),
                        Ability::new(vec![], vec![draw(1), discard(1)]),
                    ],
                );
            },
        ),
        "Undulating Witness" => s(
            &["{2}: This creature gets +1/-1 until end of turn.", BASIC_LANDCYCLING],
            |d, _| {
                activated(d, "{2}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: -1 }]);
                landcycling(d, SearchFor::BasicLand);
            },
        ),
        "Screeching Soulbreaker" => s(
            &["Whenever this creature attacks, it deals 1 damage to each opponent and you gain 1 life."],
            |d, _| on(d, When::Attacks, vec![], vec![damage(1, Recipient::EachOpponent), gain(1)]),
        ),
        "Chandra's Emberling" => s(
            &["Whenever you cast a noncreature spell, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::YouCastNoncreature, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Arcane Amphisbaena" => s(
            &["When this creature enters, empower Jace 2."],
            |d, t| on(d, When::Enters, vec![], vec![empower_jace(t, 2)]),
        ),
        "Vinelasher Adept" => s(
            &["When this creature enters, put three +1/+1 counters on target creature.", BASIC_LANDCYCLING],
            |d, _| {
                on(d, When::Enters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 3 }]);
                landcycling(d, SearchFor::BasicLand);
            },
        ),
        "Tam's Resistance" => s(
            &[
                "Put a +1/+1 counter on up to one target creature. It gains vigilance until end of turn.",
                "Empower Jace 4.",
            ],
            |d, t| {
                let counter = Effect::Counters { slot: 0, n: 1 };
                let effects = vec![counter, grant(0, Keywords::VIGILANCE), empower_jace(t, 4)];
                d.spell = Some(up_to(vec![CREATURE], effects));
            },
        ),
        "Murmuring Volume" => s(
            &["{T}: Add one mana of any color.", "{2}, {T}, Discard a card: Draw a card."],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                let n = activated(d, "{2}", true, vec![], vec![draw(1)]);
                d.activated[n].discard_any_card = true;
            },
        ),
        // ---- hob ----
        "Roll-Roll-Roll-Roll" => s(
            &["I, II, III, IV — Exile up to one target creature or land you control. If you do, return it to the battlefield under its owner's control at the beginning of the next end step."],
            |d, _| {
                let yours = Filter { planeswalkers: false, lands: true, ..mine(CREATURE) };
                for n in 1..=4 {
                    chapter(d, n, up_to(vec![yours], vec![Effect::Flicker(0)]));
                }
            },
        ),
        "Stone by Sunlight" => s(
            &[
                "Choose one —",
                "• Destroy target creature with power 4 or greater.",
                "• Until end of turn, target creature becomes an artifact in addition to its other types and gains indestructible.",
            ],
            |d, _| {
                let big = Filter { creature_min_power: Some(4), ..CREATURE };
                let artifact = Effect::LaneLpPa(LpPaEffect::SlotBecomesArtifactEot(0));
                modes(
                    d,
                    vec![
                        Ability::new(vec![big], vec![Effect::Destroy(0)]),
                        Ability::new(vec![CREATURE], vec![artifact, grant(0, Keywords::INDESTRUCTIBLE)]),
                    ],
                );
            },
        ),
        "Old Fat Spider" => s(
            &[
                "This creature can't be blocked by creatures with power 2 or less.",
                "Whenever this creature becomes the target of a spell or ability an opponent controls, draw a card.",
            ],
            |d, _| {
                d.not_blocked_by_power_at_most = Some(2);
                on(d, When::LpWBecomesTargetOfOpponent, vec![], vec![draw(1)]);
            },
        ),
        "Bilbo Baggins, Burglar // Take a Glance" => s(
            &["When Bilbo Baggins enters, draw a card.", "Omen: Scry 2."],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                omen(d, Ability::new(vec![], vec![Effect::Scry { n: 2 }]));
                d.adventure = true;
            },
        ),
        "Gundabad Opportunist" => s(
            &["When this creature enters, exile the top card of your library. Until the end of your next turn, you may play that card."],
            |d, _| on(d, When::Enters, vec![], vec![Effect::LaneLpPb(LpPbEffect::ExileTopPlayableUntilYourNextTurn { creature_subtype: None })]),
        ),
        "Attercop" => s(
            &["Landfall — Whenever a land you control enters, this creature gets +1/+1 until end of turn."],
            |d, _| {
                on(d, When::LandYouControlEnters, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            },
        ),
        "Goblin-town" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {B} or {R}.",
                "{2}{B}{R}, {T}, Sacrifice this land: Put two +1/+1 counters on target Goblin or Orc you control. Activate only as a sorcery.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Black, Color::Red]));
                let kin = Filter { subtypes_any: &["Goblin", "Orc"], ..YOUR_PERMANENT };
                let n = activated(d, "{2}{B}{R}", true, vec![kin], vec![Effect::Counters { slot: 0, n: 2 }]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        // ---- msh ----
        "S.H.I.E.L.D. Flying Car" => s(
            &[
                "When this Vehicle enters, exile up to one target creature you control. Return that card to the battlefield under its owner's control at the beginning of the next end step.",
                "Crew 1",
            ],
            |d, _| {
                on_up_to(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Flicker(0)]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 1;
            },
        ),
        "Avengers Disassembled" => s(
            &[
                "Choose one or both —",
                "• Avengers Disassembled deals 3 damage to each creature.",
                "• Destroy target land. Its controller may search their library for a basic land card, put it onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                let land = Filter { any_permanent: false, lands: true, ..PERMANENT };
                let sweep = || damage(3, Recipient::EachCreature { without_flying: false });
                let raze = || Effect::DestroyControllerMayFetchBasicTapped(0);
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![sweep()]),
                        Ability::new(vec![land], vec![raze()]),
                        Ability::new(vec![land], vec![sweep(), raze()]),
                    ],
                );
            },
        ),
        "Political Triumph" => s(
            &[
                "Whenever a creature you control enters, scry 1 and put a plan counter on this enchantment.",
                "When the fourth plan counter is put on this enchantment, sacrifice it, draw a card, and put a +1/+1 counter on each creature you control.",
            ],
            |d, _| {
                let plan = vec![Effect::Scry { n: 1 }, Effect::KindCounterSelf(1)];
                on(d, When::AnotherCreatureYouControlEnters, vec![], plan);
                let all = Effect::CountersAll { who: Who::You, n: 1 };
                on(d, When::KindCountersReachOnThis(4), vec![], vec![Effect::SacrificeSource, draw(1), all]);
            },
        ),
        "Falcon's Wing Harness" => s(
            &[
                "When this Equipment enters, attach it to target creature you control.",
                "Equipped creature gets +1/+1 and has flying and ward {1}.",
                "Equip {2}{U}",
            ],
            |d, _| {
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }]);
                attached(d, false, 1, 1, Keywords::FLYING);
                d.enchanted_ward = ManaCost::parse("{1}");
                equip(d, "{2}{U}");
            },
        ),
        "The Masters of Evil" => s(
            &[
                "Other Villains you control get +2/+1.",
                "{1}{B}, Discard this card: Search your library for a Plan card, reveal it, put it into your hand, then shuffle.",
            ],
            |d, _| {
                lord(d, "Villain");
                d.statics.last_mut().expect("just added").power = 2;
                let plan = search(SearchFor::Subtype("Plan"), SearchTo::Hand);
                let n = activated(d, "{1}{B}", false, vec![], vec![plan]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Training Regimen" => s(
            &[
                "Creatures you control with +1/+1 counters on them have trample.",
                "At the beginning of combat on your turn, put a +1/+1 counter on target creature you control.",
            ],
            |d, _| {
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::TRAMPLE);
                let counter = Effect::Counters { slot: 0, n: 1 };
                on(d, When::BeginCombatYourTurn, vec![YOUR_CREATURE], vec![counter]);
            },
        ),
        "Ghost, Spectral Saboteur" => s(
            &["Intangibility — Ghost can't be blocked."],
            |d, _| static_on(d, Scope::This, false, Keywords::UNBLOCKABLE),
        ),
        "Super Suit" => s(
            &[
                "When this Equipment enters, attach it to target creature you control. Untap that creature.",
                "Equipped creature gets +1/+2.",
                "Equip {2}",
            ],
            |d, _| {
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }, Effect::UntapTarget(0)]);
                attached(d, false, 1, 2, Keywords::NONE);
                equip(d, "{2}");
            },
        ),
        "Visions of Villainy" => s(
            &["This spell costs {1} less to cast if you control a Villain.", "You draw two cards and lose 2 life."],
            |d, _| {
                d.reduction = Some(Reduction::IfYouControl("Villain".into(), 1));
                spell(d, vec![], vec![draw(2), Effect::LoseLife { who: Who::You, n: 2 }]);
            },
        ),
        "Kree Sentinel" | "Savage Land Dinosaur" => {
            s(&[BASIC_LANDCYCLING], |d, _| landcycling(d, SearchFor::BasicLand))
        }
        // "Choose up to two": every set of at most two modes is one mode (as Rankle's), the empty set
        // last. Each mode has its own "target", so one card can be chosen for two of them.
        "Call Damage Control" => s(
            &[
                "Choose up to two. Return those cards from your graveyard to your hand.",
                "• Target artifact card.",
                "• Target creature card.",
                "• Target enchantment card.",
                "• Target land card.",
            ],
            |d, _| {
                let any = graveyard_cards(false, Controller::You);
                let kinds = [
                    Filter { artifact_cards: true, ..any },
                    graveyard_cards(true, Controller::You),
                    Filter { enchantment_cards: true, ..any },
                    Filter { land_cards: true, ..any },
                ];
                let mut sets: Vec<Ability> = kinds.iter().map(|&k| Ability::new(vec![k], vec![Effect::Bounce(0)])).collect();
                for i in 0..4 {
                    for j in i + 1..4 {
                        let both = vec![Effect::Bounce(0), Effect::Bounce(1)];
                        sets.push(Ability::new(vec![kinds[i], kinds[j]], both));
                    }
                }
                sets.push(Ability::new(vec![], vec![]));
                modes(d, sets);
            },
        ),
        // ---- sos ----
        "Quandrix, the Proof" => s(
            &["Cascade", "Instant and sorcery spells you cast from your hand have cascade."],
            |d, _| {
                on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
                on(d, When::YouCastInstantOrSorceryFromHand, vec![], vec![Effect::Cascade]);
            },
        ),
        "Harmonized Trio // Brainstorm" => s(
            &["{T}, Tap two untapped creatures you control: This creature becomes prepared."],
            |d, _| {
                let storm = vec![Effect::DrawThenPutBack { draw: 3, back: 2 }];
                prepare(d, "Brainstorm", "{U}", true, Ability::new(vec![], storm));
                let n = activated(d, "", true, vec![], vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].tap_named_count = 2;
            },
        ),
        "Comforting Counsel" => s(
            &[
                "Whenever you gain life, put a growth counter on this enchantment.",
                "As long as there are five or more growth counters on this enchantment, creatures you control get +3/+3.",
            ],
            |d, _| {
                on(d, When::YouGainLife, vec![], vec![Effect::KindCounterSelf(1)]);
                static_on(d, Scope::YourCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness) = (3, 3);
                st.condition = Some(StaticCondition::KindCountersAtLeast(5));
            },
        ),
        "Traumatic Critique" => s(
            &["Traumatic Critique deals X damage to any target. Draw two cards, then discard a card."],
            |d, _| {
                let burn = Effect::DamageX { to: Recipient::Target(0) };
                spell(d, vec![Filter::ANY], vec![burn, draw(2), discard(1)]);
            },
        ),
        "Stand Up for Yourself" => s(
            &["Destroy target creature with power 3 or greater."],
            |d, _| {
                let big = Filter { creature_min_power: Some(3), ..CREATURE };
                spell(d, vec![big], vec![Effect::Destroy(0)]);
            },
        ),
        // Two separate "up to one target creature"s: each choice of which to use is one mode, so either
        // can be skipped. They may be the same creature (CR 115.3), so the second filter is spelled
        // differently (`creature_min_power` that every creature meets).
        "Dissection Practice" => s(
            &[
                "Target opponent loses 1 life and you gain 1 life.",
                "Up to one target creature gets +1/+1 until end of turn.",
                "Up to one target creature gets -1/-1 until end of turn.",
            ],
            |d, _| {
                let second = Filter { creature_min_power: Some(i32::MIN), ..CREATURE };
                let part = |targets: Vec<Filter>, pumps: Vec<Effect>| {
                    let mut effects = vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 }, gain(1)];
                    effects.extend(pumps);
                    let mut all = vec![OPPONENT];
                    all.extend(targets);
                    Ability::new(all, effects)
                };
                modes(
                    d,
                    vec![
                        part(vec![], vec![]),
                        part(vec![CREATURE], vec![pump(1, 1, 1)]),
                        part(vec![second], vec![pump(1, -1, -1)]),
                        part(vec![CREATURE, second], vec![pump(1, 1, 1), pump(2, -1, -1)]),
                    ],
                );
            },
        ),
        "Scathing Shadelock // Venomous Words" => s(
            &["At the beginning of your first main phase, this creature becomes prepared."],
            |d, _| {
                let words = vec![pump(0, 2, 0), grant(0, Keywords::DEATHTOUCH)];
                prepare(d, "Venomous Words", "{B}", false, Ability::new(vec![YOUR_CREATURE], words));
                let ready = Effect::LaneLpPa(LpPaEffect::BecomePrepared);
                on(d, When::FirstMainPhaseYourTurn, vec![], vec![ready]);
            },
        ),
        "Environmental Scientist" => s(
            &["When this creature enters, you may search your library for a basic land card, reveal it, put it into your hand, then shuffle."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]),
        ),
        "Rapturous Moment" => s(
            &["Draw three cards, then discard two cards. Add {U}{U}{R}{R}{R}."],
            |d, _| {
                let blue = Effect::AddMana { color: Color::Blue, n: 2 };
                let red = Effect::AddMana { color: Color::Red, n: 3 };
                spell(d, vec![], vec![draw(3), discard(2), blue, red]);
            },
        ),
        "Startled Relic Sloth" => s(
            &["At the beginning of combat on your turn, exile up to one target card from a graveyard."],
            |d, _| {
                let card = graveyard_cards(false, Controller::Any);
                on_up_to(d, When::BeginCombatYourTurn, vec![card], vec![Effect::Exile(0)]);
            },
        ),
        "Owlin Historian" => s(
            &[
                "When this creature enters, surveil 1.",
                "Whenever one or more cards leave your graveyard, this creature gets +1/+1 until end of turn.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 1 }]);
                on(d, When::CardsLeaveYourGraveyard, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            },
        ),
        "Burrog Banemaker" => s(
            &["{1}{B}: This creature gets +1/+1 until end of turn."],
            |d, _| {
                activated(d, "{1}{B}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            },
        ),
        "Hungry Graffalon" => s(
            &["Increment"],
            |d, _| on(d, When::YouCast, vec![], vec![Effect::IncrementSelf]),
        ),
        "Embrace the Paradox" => s(
            &["Draw three cards. You may put a land card from your hand onto the battlefield tapped."],
            |d, _| spell(d, vec![], vec![draw(3), Effect::MayPutLandFromHandTapped]),
        ),
        "Render Speechless" => s(
            &[
                "Target opponent reveals their hand. You choose a nonland card from it. That player discards that card.",
                "Put two +1/+1 counters on up to one target creature.",
            ],
            |d, _| {
                let effects = vec![Effect::ChooseDiscard { slot: 0 }, Effect::Counters { slot: 1, n: 2 }];
                let mut a = Ability::new(vec![OPPONENT, CREATURE], effects);
                a.min_targets = Some(1);
                d.spell = Some(a);
            },
        ),
        "Potioner's Trove" => s(
            &[
                "{T}: Add one mana of any color.",
                "{T}: You gain 2 life. Activate only if you've cast an instant or sorcery spell this turn.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                let n = activated(d, "", true, vec![], vec![gain(2)]);
                d.activated[n].min_instants_sorceries_this_turn = 1;
            },
        ),
        // ---- tmt ----
        "Leonardo's Technique" => s(
            &[
                "Sneak {1}{W}",
                "Return one or two target creature cards each with mana value 3 or less from your graveyard to the battlefield.",
            ],
            |d, _| {
                d.lp_pb.sneak = ManaCost::parse("{1}{W}");
                let card = Filter { max_mana_value: Some(3), ..graveyard_cards(true, Controller::You) };
                let mut a = Ability::new(vec![card; 2], vec![Effect::Reanimate(0), Effect::Reanimate(1)]);
                a.min_targets = Some(1);
                d.spell = Some(a);
            },
        ),
        "Kitsune, Dragon's Daughter" => s(
            &["Whenever Kitsune enters or deals combat damage to a player, you may exchange control of two other target creatures controlled by different players."],
            |d, _| {
                let first = Filter { other: true, lp_pd_pair: 0x13, ..CREATURE };
                let second = Filter { other: true, lp_pd_pair: 0x03, ..CREATURE };
                for when in [When::Enters, When::DealsCombatDamageToPlayer] {
                    let swap = Effect::LaneLpPd(LpPdEffect::Exchange { a: 0, b: 1 });
                    may(d, when, vec![first, second], vec![swap]);
                }
            },
        ),
        "Mighty Mutanimals" => s(
            &[
                "When this creature enters, create a 2/2 red Mutant creature token.",
                "Alliance — Whenever another creature you control enters, put a +1/+1 counter on target creature you control.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![token(t.grown("mutant"), 1)]);
                let counter = Effect::Counters { slot: 0, n: 1 };
                on(d, When::AnotherCreatureYouControlEnters, vec![YOUR_CREATURE], vec![counter]);
            },
        ),
        "Spicy Oatmeal Pizza" => s(
            &[
                "When this artifact enters, it deals 4 damage to any target and 3 damage to you.",
                "{2}, {T}, Sacrifice this artifact: You gain 3 life.",
            ],
            |d, _| {
                d.mana_ext.w4c_bugs4.damage_at_once = true;
                let burn = vec![damage(4, Recipient::Target(0)), damage(3, Recipient::You)];
                on(d, When::Enters, vec![Filter::ANY], burn);
                let n = activated(d, "{2}", true, vec![], vec![gain(3)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Hamato Guardian Stance" => s(
            &["Target creature gets +1/+3 and gains flying until end of turn. Scry 1."],
            |d, _| {
                let effects = vec![pump(0, 1, 3), grant(0, Keywords::FLYING), Effect::Scry { n: 1 }];
                spell(d, vec![CREATURE], effects);
            },
        ),
        "Zog, Triceraton Castaway" => s(
            &["When Zog enters, target creature can't block this turn.", "Mountaincycling {2}"],
            |d, _| {
                on(d, When::Enters, vec![CREATURE], vec![grant(0, Keywords::CANT_BLOCK)]);
                landcycling(d, SearchFor::Subtype("Mountain"));
            },
        ),
        "Tenderize" => s(
            &["Target creature you control deals damage equal to its power to target creature an opponent controls."],
            |d, _| spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::Bite { from: 0, to: 1 }]),
        ),
        "Nobody" => s(
            &["When this creature enters, return up to one other target artifact you control to its owner's hand. Scry 1."],
            |d, _| {
                let other = Filter { other: true, ..mine(ARTIFACT) };
                on_up_to(d, When::Enters, vec![other], vec![Effect::Bounce(0), Effect::Scry { n: 1 }]);
            },
        ),
        // ---- Token sweep Y3 ----
        // Its power as Adeline's.
        "Esgaroth Garrison" => s(
            &[
                "Esgaroth Garrison's power is equal to the number of creatures you control.",
                "When this creature enters, recruit.",
            ],
            |d, t| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.scale) = (1, Some(Scale::PerCreatureYouControl));
                on(d, When::Enters, vec![], vec![recruit(t)]);
            },
        ),
        "Ooze Spill" => s(&["Counter target spell. Create a Mutagen token."], |d, t| {
            spell(d, vec![SPELL], vec![Effect::Counter(0), token(t.grown("mutagen"), 1)]);
        }),
        "Baxter Stockman" => s(
            &[
                "When Baxter Stockman enters, create a 1/1 colorless Robot artifact creature token.",
                "At the beginning of combat on your turn, target artifact creature you control gets +3/+0 and gains first strike and vigilance until end of turn.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![token(t.grown("robot_1_1_artifact"), 1)]);
                let artifact_creature = Filter { artifact_cards: true, ..YOUR_CREATURE };
                let both = Keywords::FIRST_STRIKE.with(Keywords::VIGILANCE);
                on(d, When::BeginCombatYourTurn, vec![artifact_creature], vec![pump(0, 3, 0), grant(0, both)]);
            },
        ),
        "Kwia Vigorbloom" => s(
&["Flying, vigilance, lifelink, ward {2}", "Whenever you gain life, create a colorless artifact token named Lotus with \"{T}, Sacrifice this token: Add three mana of any one color.\" This ability triggers only once each turn."],
|d, t| {
let three = Keywords::FLYING.with(Keywords::VIGILANCE).with(Keywords::LIFELINK);
d.keywords = d.keywords.with(three);
d.ward = ManaCost::parse("{2}");
on(d, When::YouGainLife, vec![], vec![Effect::OnlyOnceEachTurn, token(t.grown("lotus"), 1)]);
},
),
        "Ka-Zar of the Savage Land" => s(
&["You may look at the top card of your library any time.", "You may play lands from the top of your library.", "When Ka-Zar enters, create Zabu, a legendary 2/2 green Cat creature token with \"Landfall — Whenever a land you control enters, put a +1/+1 counter on Zabu.\""],
|d, t| {
d.lands_from_top = true; // looking at the top card is information only
on(d, When::Enters, vec![], vec![token(t.grown("zabu"), 1)]);
},
),
        "Borough Backup" => s(&["Create two 3/2 white Hero creature tokens with vigilance.", BASIC_LANDCYCLING], |d, t| {
spell(d, vec![], vec![token(t.grown("hero_3_2_white_vigilance"), 2)]);
landcycling(d, SearchFor::BasicLand);
}),
        _ => None,
    }
}

pub const W3_S3_SCRIPTED: &[&str] = &[
    "U.S.S. Enterprise-A, Free Spirit",
    "Armus, Skin of Evil",
    "Q Continuum",
    "Ghost of Illyria",
    "Enterprise NX-01",
    "Test of Loyalty",
    "Khan, Despot by Design",
    "Test of Identity",
    "U.S.S. Cerritos, Following Up",
    "DOT-7 Repair Squad",
    "Federation Probe",
    "A Good Day to Die",
    "Tenacious Drone",
    "Common Goal",
    "Photosynthetic Physician",
    "Tricorder",
    "Romulus",
    "Stingcaster Mage",
    "Flickering Hound",
    "Frostbite Pyromental",
    "Restore with Empathy",
    "Vigorbloom Charm",
    "Way of the Mentor",
    "Divining Duelist",
    "Undulating Witness",
    "Screeching Soulbreaker",
    "Chandra's Emberling",
    "Arcane Amphisbaena",
    "Vinelasher Adept",
    "Tam's Resistance",
    "Murmuring Volume",
    "Roll-Roll-Roll-Roll",
    "Stone by Sunlight",
    "Old Fat Spider",
    "Bilbo Baggins, Burglar // Take a Glance",
    "Gundabad Opportunist",
    "Attercop",
    "Goblin-town",
    "S.H.I.E.L.D. Flying Car",
    "Avengers Disassembled",
    "Political Triumph",
    "Falcon's Wing Harness",
    "The Masters of Evil",
    "Training Regimen",
    "Ghost, Spectral Saboteur",
    "Super Suit",
    "Visions of Villainy",
    "Kree Sentinel",
    "Savage Land Dinosaur",
    "Call Damage Control",
    "Quandrix, the Proof",
    "Harmonized Trio // Brainstorm",
    "Comforting Counsel",
    "Traumatic Critique",
    "Stand Up for Yourself",
    "Dissection Practice",
    "Scathing Shadelock // Venomous Words",
    "Environmental Scientist",
    "Rapturous Moment",
    "Startled Relic Sloth",
    "Owlin Historian",
    "Burrog Banemaker",
    "Hungry Graffalon",
    "Embrace the Paradox",
    "Render Speechless",
    "Potioner's Trove",
    "Leonardo's Technique",
    "Kitsune, Dragon's Daughter",
    "Mighty Mutanimals",
    "Spicy Oatmeal Pizza",
    "Hamato Guardian Stance",
    "Zog, Triceraton Castaway",
    "Tenderize",
    "Nobody",
    "Esgaroth Garrison",
    "Ooze Spill",
    "Baxter Stockman",
    "Kwia Vigorbloom",
    "Ka-Zar of the Savage Land",
    "Borough Backup",
];
