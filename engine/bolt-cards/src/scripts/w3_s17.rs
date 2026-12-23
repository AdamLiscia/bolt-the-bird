//! Cards push 3, Standard lane S17: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s17.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{GrowPcEffect, LpPaEffect, LpPcEffect};

const NOTHING: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    ..Filter::ANY
};
const YOUR_LAND: Filter = Filter {
    lands: true,
    controller: Controller::You,
    ..NOTHING
};

/// A prepare card's spell half (`enters`: "This creature enters prepared."), as Studious First-Year.
fn prepare(d: &mut CardDef, enters: bool, name: &str, cost: &str, instant: bool, spell: Ability) {
    d.prepare.card = true;
    d.prepare.enters_prepared = enters;
    d.omen = Some(bolt_core::Omen {
        name: name.into(),
        cost: ManaCost::parse(cost).expect("cost"),
        instant,
        spell,
    });
}

/// "Earthbend N" on the land in `slot`. The card also needs `earthbend_return`.
fn earthbend(slot: u8, n: u8) -> Effect {
    Effect::LaneLpPa(LpPaEffect::Earthbend { slot, n })
}

/// Earthbend's "When it dies or is exiled, return it to the battlefield tapped" (as Badgermole Cub).
fn earthbend_return(d: &mut CardDef) {
    d.lp_pa.earthbend_return_trigger = Some(d.triggers.len());
    on(
        d,
        When::Never,
        vec![],
        vec![Effect::LaneLpPa(LpPaEffect::ReturnExtraTapped)],
    );
}

/// "{cost}, {T}, Sacrifice this land: Draw a card." on a tapped land of two colors.
fn draw_land(d: &mut CardDef, a: Color, b: Color) {
    d.enters_tapped = true;
    d.mana = Some(ManaSource::of(&[a, b]));
    let n = activated(d, "{4}", true, vec![], vec![draw(1)]);
    d.activated[n].sacrifice_self = true;
}

fn token(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Los Diablos Missile Base" => s(&["This land enters tapped.", "When this land enters, you gain 1 life.", "{T}: Add {R} or {G}."], |d, _| {
            gain_land(d, Color::Red, Color::Green);
        }),
        "Quill-Blade Laureate // Twofold Intent" => s(&["This creature enters prepared."], |d, _| {
            let pump = Effect::Pump { slot: 0, power: 1, toughness: 0 };
            let grant = Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE };
            prepare(d, true, "Twofold Intent", "{1}{W}", false, Ability::new(vec![CREATURE], vec![pump, grant]));
        }),
        "Encouraging Aviator // Jump" => s(&["Whenever this creature attacks, it becomes prepared."], |d, _| {
            let grant = Effect::Grant { slot: 0, keywords: Keywords::FLYING };
            prepare(d, false, "Jump", "{U}", true, Ability::new(vec![CREATURE], vec![grant]));
            on(d, When::Attacks, vec![], vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)]);
        }),
        "Duel Tactics" => s(&["Duel Tactics deals 1 damage to target creature. It can't block this turn.", "Flashback {1}{R}"], |d, _| {
            d.flashback = ManaCost::parse("{1}{R}");
            let stop = Effect::Grant { slot: 0, keywords: Keywords::CANT_BLOCK };
            spell(d, vec![CREATURE], vec![damage(1, Recipient::Target(0)), stop]);
        }),
        "Elite Interceptor // Rejoinder" => s(&["This creature enters prepared."], |d, _| {
            d.gr_pc.round11 = true; // turns on the hook that answers the question
            let tap = Effect::GrowPc(GrowPcEffect::MayTapOrUntap(0));
            prepare(d, true, "Rejoinder", "{1}{W}", false, Ability::new(vec![CREATURE], vec![tap, draw(1)]));
        }),
        "Banishing Betrayal" => s(&["Return target nonland permanent to its owner's hand. Surveil 1."], |d, _| {
            let nonland = Filter { nonland_permanents: true, ..NOTHING };
            spell(d, vec![nonland], vec![Effect::Bounce(0), Effect::Surveil { n: 1 }]);
        }),
        "Spellbook Seeker // Careful Study" => s(&["This creature enters prepared."], |d, _| {
            prepare(d, true, "Careful Study", "{U}", false, Ability::new(vec![], vec![draw(2), discard(2)]));
        }),
        "Pull from the Grave" => s(&["Return up to two target creature cards from your graveyard to your hand. You gain 2 life."], |d, _| {
            let card = graveyard_cards(true, Controller::You);
            d.spell = Some(up_to(vec![card; 2], vec![Effect::Bounce(0), Effect::Bounce(1), gain(2)]));
        }),
        // Its keywords come from the card data.
        "Rearing Embermare" => s(&[], |_, _| {}),
        "Efflorescence" => s(
            &[
                "Put two +1/+1 counters on target creature.",
                "Infusion — If you gained life this turn, that creature also gains trample and indestructible until end of turn.",
            ],
            |d, _| {
                let keywords = Keywords::TRAMPLE.with(Keywords::INDESTRUCTIBLE);
                let effects = vec![
                    Effect::Counters { slot: 0, n: 2 },
                    Effect::StopUnlessCondition,
                    Effect::Grant { slot: 0, keywords },
                ];
                let mut a = Ability::new(vec![CREATURE], effects);
                a.condition = Some(Condition::YouGainedLifeThisTurn);
                d.spell = Some(a);
            },
        ),
        "Pest Mascot" => s(&["Whenever you gain life, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::YouGainLife, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        "Krang, Utrom Warlord" => s(&["Other artifact creatures you control have flying, trample, indestructible, and haste."], |d, _| {
            let k = Keywords::FLYING
                .with(Keywords::TRAMPLE)
                .with(Keywords::INDESTRUCTIBLE)
                .with(Keywords::HASTE);
            static_on(d, Scope::OtherYourArtifactCreatures, false, k);
        }),
        // An enchantment, not a Turtle: "other" excludes nothing. As every lord, it misses changelings.
        "Turtle Power!" => s(&["Turtles you control get +2/+2."], |d, _| {
            lord(d, "Turtle");
            let st = d.statics.last_mut().expect("the Turtle static");
            st.power = 2;
            st.toughness = 2;
        }),
        "Paramecia Coloniex" => s(
            &[
                "When this creature enters, mill three cards.",
                "When this creature dies, you may exile it. When you do, put target creature card from your graveyard on top of your library.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
                may(d, When::Dies, vec![], vec![Effect::ExileSourceFromGraveyardOrStop, Effect::Reflexive(2)]);
                on(d, When::Never, vec![graveyard_cards(true, Controller::You)], vec![Effect::ToLibrary(0, true)]);
            },
        ),
        "Saved by the Shell" => s(
            &[
                "This spell costs {1} less to cast if you control a Turtle.",
                "Put a +1/+1 counter on target creature you control. It gains trample, hexproof, and indestructible until end of turn.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::IfYouControl("Turtle".into(), 1));
                let keywords = Keywords::TRAMPLE
                    .with(Keywords::HEXPROOF)
                    .with(Keywords::INDESTRUCTIBLE);
                let effects = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Grant { slot: 0, keywords }];
                spell(d, vec![YOUR_CREATURE], effects);
            },
        ),
        "Buzz Bots" => s(&["When this creature dies, draw a card."], |d, _| {
            on(d, When::Dies, vec![], vec![draw(1)]);
        }),
        "Anchovy & Banana Pizza" => s(&["When this artifact enters, destroy target creature.", "{2}, {T}, Sacrifice this artifact: You gain 3 life."], |d, _| {
            on(d, When::Enters, vec![CREATURE], vec![Effect::Destroy(0)]);
            let n = activated(d, "{2}", true, vec![], vec![gain(3)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Primordial Pachyderm" => s(&["When this creature enters, you gain 2 life."], |d, _| {
            on(d, When::Enters, vec![], vec![gain(2)]);
        }),
        "Dimension X" => s(&["This land enters tapped.", "When this land enters, you gain 1 life.", "{T}: Add {R} or {W}."], |d, _| {
            gain_land(d, Color::Red, Color::White);
        }),
        "Flock Impostor" => s(&["Changeling", "When this creature enters, return up to one other target creature you control to its owner's hand."], |d, _| {
            d.changeling = true;
            let other = Filter { other: true, ..YOUR_CREATURE };
            let ability = up_to(vec![other], vec![Effect::Bounce(0)]);
            d.triggers.push(Trigger { when: When::Enters, ability });
        }),
        "Tanufel Rimespeaker" => s(&["Whenever you cast a spell with mana value 4 or greater, draw a card."], |d, _| {
            on(d, When::LpPbYouCastMvAtLeast(4), vec![], vec![draw(1)]);
        }),
        // Behold as Caustic Exhale: the player chooses to behold or pay, not which Goblin is shown.
        "Mudbutton Cursetosser" => s(
            &[
                "As an additional cost to cast this spell, behold a Goblin or pay {2}.",
                "This creature can't block.",
                "When this creature dies, destroy target creature an opponent controls with power 2 or less.",
            ],
            |d, _| {
                d.behold = Behold::OrPay(ManaCost::parse("{2}").expect("cost"));
                d.mana_ext.behold_subtype = Some("Goblin");
                d.cant_block = true;
                let small = Filter { creature_max_power: Some(2), ..OPP_CREATURE };
                on(d, When::Dies, vec![small], vec![Effect::Destroy(0)]);
            },
        ),
        "Sting-Slinger" => s(&["{1}{R}, {T}, Blight 1: This creature deals 2 damage to each opponent."], |d, _| {
            let n = activated(d, "{1}{R}", true, vec![], vec![damage(2, Recipient::EachOpponent)]);
            d.activated[n].blight = 1;
        }),
        "Noggle Robber" => s(&["When this creature enters or dies, create a Treasure token."], |d, t| {
            on(d, When::Enters, vec![], vec![token(t.treasure, 1)]);
            on(d, When::Dies, vec![], vec![token(t.treasure, 1)]);
        }),
        "Goldmeadow Nomad" => s(&["{W}, Exile this card from your graveyard: Create a 1/1 green and white Kithkin creature token. Activate only as a sorcery."], |d, t| {
            renew(d, "{W}", vec![], vec![token(t.kithkin, 1)]);
        }),
        "Wanderbrine Preacher" => s(&["Whenever this creature becomes tapped, you gain 2 life."], |d, _| {
            on(d, When::BecomesTapped, vec![], vec![gain(2)]);
        }),
        // As Karumonix's Rats: a Goblin itself, so +2/+0 for each Goblin you control with 2 less base power.
        "Boneclub Berserker" => s(&["This creature gets +2/+0 for each other Goblin you control."], |d, _| {
            d.power -= 2;
            static_on(d, Scope::This, false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            st.power = 2;
            st.scale = Some(Scale::PerYouControlSubtype("Goblin"));
        }),
        "Gristle Glutton" => s(&["{T}, Blight 1: Discard a card. If you do, draw a card."], |d, _| {
            let n = activated(d, "", true, vec![], vec![Effect::DiscardThenDraw(1)]);
            d.activated[n].blight = 1;
        }),
        "Safewright Cavalry" => s(&["This creature can't be blocked by more than one creature.", "{5}: Target Elf you control gets +2/+2 until end of turn."], |d, _| {
            d.zones.lph_max_one_blocker = true;
            let elf = Filter { any_permanent: true, subtype: Some("Elf"), controller: Controller::You, ..NOTHING };
            activated(d, "{5}", false, vec![elf], vec![Effect::Pump { slot: 0, power: 2, toughness: 2 }]);
        }),
        "The Mechanist, Aerial Artisan" => s(
            &[
                "Whenever you cast a noncreature spell, create a Clue token.",
                "{T}: Until end of turn, target artifact token you control becomes a 3/1 Construct artifact creature with flying.",
            ],
            |d, t| {
                on(d, When::YouCastNoncreature, vec![], vec![token(t.clue, 1)]);
                let artifact = Filter { tokens_only: true, controller: Controller::You, ..ARTIFACT };
                let animate = Effect::SlotBecomesCreatureUntilEot {
                    slot: 0,
                    power: 3,
                    toughness: 1,
                    subtype: "Construct",
                    keywords: Keywords::FLYING,
                };
                activated(d, "", true, vec![artifact], vec![animate]);
            },
        ),
        "The Fire Nation Drill" => s(
            &[
                "When The Fire Nation Drill enters, you may tap it. When you do, destroy target creature with power 4 or less.",
                "{1}: Permanents your opponents control lose hexproof and indestructible until end of turn.",
                "Crew 2",
            ],
            |d, _| {
                // The condition: a tapped permanent can't be tapped, so no "when you do".
                let mut tap = Ability::new(vec![], vec![Effect::TapSelf, Effect::Reflexive(1)]).optional();
                tap.condition = Some(Condition::SourceUntapped);
                d.triggers.push(Trigger { when: When::Enters, ability: tap });
                let small = Filter { creature_max_power: Some(4), ..CREATURE };
                on(d, When::Never, vec![small], vec![Effect::Destroy(0)]);
                activated(d, "{1}", false, vec![], vec![Effect::OpponentsPermanentsLoseHexproofIndestructibleEot]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        "Gather the White Lotus" => s(&["Create a 1/1 white Ally creature token for each Plains you control. Scry 2."], |d, t| {
            let allies = Effect::CreateTokensPerYouControl { def: t.grown("ally_1_1_white"), sub: "Plains" };
            spell(d, vec![], vec![allies, Effect::Scry { n: 2 }]);
        }),
        "Knowledge Seeker" => s(&["Whenever you draw your second card each turn, put a +1/+1 counter on this creature.", "When this creature dies, create a Clue token."], |d, t| {
            on(d, When::YouDrawSecond, vec![], vec![Effect::CountersSelf { n: 1 }]);
            on(d, When::Dies, vec![], vec![token(t.clue, 1)]);
        }),
        "The Cave of Two Lovers" => s(
            &[
                "I — Create two 1/1 white Ally creature tokens.",
                "II — Search your library for a Mountain or Cave card, reveal it, put it into your hand, then shuffle.",
                "III — Earthbend 3.",
            ],
            |d, t| {
                chapter(d, 1, Ability::new(vec![], vec![token(t.grown("ally_1_1_white"), 2)]));
                let find = search(SearchFor::AnySubtype(&["Mountain", "Cave"]), SearchTo::Hand);
                chapter(d, 2, Ability::new(vec![], vec![find]));
                chapter(d, 3, Ability::new(vec![YOUR_LAND], vec![earthbend(0, 3)]));
                earthbend_return(d);
            },
        ),
        "Jet's Brainwashing" => s(
            &[
                "Kicker {3}",
                "Target creature can't block this turn. If this spell was kicked, gain control of that creature until end of turn, untap it, and it gains haste until end of turn.",
                "Create a Clue token.",
            ],
            |d, t| {
                d.kicker = ManaCost::parse("{3}");
                let grant = |keywords| Effect::Grant { slot: 0, keywords };
                let stop = grant(Keywords::CANT_BLOCK);
                let clue = token(t.clue, 1);
                spell(d, vec![CREATURE], vec![stop, clue]);
                let steal = vec![
                    stop,
                    Effect::GainControlUntilEot(0),
                    Effect::UntapTarget(0),
                    grant(Keywords::HASTE),
                    clue,
                ];
                d.kicked_spell = Some(Ability::new(vec![CREATURE], steal));
            },
        ),
        "Allies at Last" => s(&["Affinity for Allies", "Up to two target creatures you control each deal damage equal to their power to target creature an opponent controls."], |d, _| {
            d.reduction = Some(Reduction::PerYouControl("Ally"));
            // The opponent's creature is the required target, so it's slot 0.
            let bite = |from| Effect::Bite { from, to: 0 };
            let mut a = Ability::new(vec![OPP_CREATURE, YOUR_CREATURE, YOUR_CREATURE], vec![bite(1), bite(2)]);
            a.min_targets = Some(1);
            d.spell = Some(a);
        }),
        "Air Nomad Legacy" => s(&["When this enchantment enters, create a Clue token.", "Creatures you control with flying get +1/+1."], |d, t| {
            on(d, When::Enters, vec![], vec![token(t.clue, 1)]);
            static_on(d, Scope::OtherYourFliers, false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            st.power = 1;
            st.toughness = 1;
        }),
        "Tolls of War" => s(
            &[
                "When this enchantment enters, create a Clue token.",
                "Whenever you sacrifice a permanent during your turn, create a 1/1 white Ally creature token. This ability triggers only once each turn.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![token(t.clue, 1)]);
                let ally = vec![Effect::OnlyOnceEachTurn, token(t.grown("ally_1_1_white"), 1)];
                conditional(d, When::YouSacrifice, Condition::YourTurn, vec![], ally);
            },
        ),
        "Airbending Lesson" => s(&["Airbend target nonland permanent.", "Draw a card."], |d, _| {
            let nonland = Filter { nonland_permanents: true, ..NOTHING };
            spell(d, vec![nonland], vec![Effect::LaneLpPc(LpPcEffect::AirbendSlot(0)), draw(1)]);
        }),
        "Rabaroo Troop" => s(&["Landfall — Whenever a land you control enters, this creature gains flying until end of turn and you gain 1 life.", "Plainscycling {2}"], |d, _| {
            on(d, When::LandYouControlEnters, vec![], vec![Effect::GrantSelf { keywords: Keywords::FLYING }, gain(1)]);
            let plains = SearchFor::LandTypes { types: land_types(&["Plains"]), basic: false };
            let n = activated(d, "{2}", false, vec![], vec![search(plains, SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
        }),
        "Rebellious Captives" => s(&["Exhaust — {6}: Put two +1/+1 counters on this creature, then earthbend 2."], |d, _| {
            let n = activated(d, "{6}", false, vec![YOUR_LAND], vec![Effect::CountersSelf { n: 2 }, earthbend(0, 2)]);
            d.activated[n].exhaust = true;
            earthbend_return(d);
        }),
        "Earth Village Ruffians" => s(&["When this creature dies, earthbend 2."], |d, _| {
            on(d, When::Dies, vec![YOUR_LAND], vec![earthbend(0, 2)]);
            earthbend_return(d);
        }),
        "Airship Engine Room" => s(&["This land enters tapped.", "{T}: Add {U} or {R}.", "{4}, {T}, Sacrifice this land: Draw a card."], |d, _| {
            draw_land(d, Color::Blue, Color::Red);
        }),
        "Serpent's Pass" => s(&["This land enters tapped.", "{T}: Add {U} or {B}.", "{4}, {T}, Sacrifice this land: Draw a card."], |d, _| {
            draw_land(d, Color::Blue, Color::Black);
        }),
        "Web-Shooters" => s(
            &[
                "Equipped creature gets +1/+1 and has reach and \"Whenever this creature attacks, tap target creature an opponent controls.\"",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 1, 1, Keywords::REACH);
                on(d, When::EquippedAttacks, vec![OPP_CREATURE], vec![Effect::Tap(0)]);
                equip(d, "{2}");
            },
        ),
        _ => None,
    }
}

/// Every card scripted here, for the test.
pub const W3_S17_SCRIPTED: &[&str] = &[
    "Los Diablos Missile Base",
    "Quill-Blade Laureate // Twofold Intent",
    "Encouraging Aviator // Jump",
    "Duel Tactics",
    "Elite Interceptor // Rejoinder",
    "Banishing Betrayal",
    "Spellbook Seeker // Careful Study",
    "Pull from the Grave",
    "Rearing Embermare",
    "Efflorescence",
    "Pest Mascot",
    "Krang, Utrom Warlord",
    "Turtle Power!",
    "Paramecia Coloniex",
    "Saved by the Shell",
    "Buzz Bots",
    "Anchovy & Banana Pizza",
    "Primordial Pachyderm",
    "Dimension X",
    "Flock Impostor",
    "Tanufel Rimespeaker",
    "Mudbutton Cursetosser",
    "Sting-Slinger",
    "Noggle Robber",
    "Goldmeadow Nomad",
    "Wanderbrine Preacher",
    "Boneclub Berserker",
    "Gristle Glutton",
    "Safewright Cavalry",
    "The Mechanist, Aerial Artisan",
    "The Fire Nation Drill",
    "Gather the White Lotus",
    "Knowledge Seeker",
    "The Cave of Two Lovers",
    "Jet's Brainwashing",
    "Allies at Last",
    "Air Nomad Legacy",
    "Tolls of War",
    "Airbending Lesson",
    "Rabaroo Troop",
    "Rebellious Captives",
    "Earth Village Ruffians",
    "Airship Engine Room",
    "Serpent's Pass",
    "Web-Shooters",
];
