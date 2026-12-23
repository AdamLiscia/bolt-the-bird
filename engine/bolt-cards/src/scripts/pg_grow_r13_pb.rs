//! pool-grow round 13 (lane pf, taking over from pb; all of grow_rounds.json[12].out_of_pool):
//! cards grown into the CMD pool past its tokens (assets/CMD_oracle_ext.json). Engine pieces in
//! game/grow13.rs (`G13Effect`, `G13Hook`); tests in tests/pg_grow_r13_pb.rs (2 and 4 seats).
#![allow(unused_imports)]

use super::*;
use bolt_core::{G13Effect, G13Hook, LpPbEffect};

fn g13(e: G13Effect) -> Effect {
    Effect::LaneLpPb(LpPbEffect::G13(e))
}

/// A `When::Never` trigger that game/grow13.rs puts on the stack on `hook`.
fn hooked(
    d: &mut CardDef,
    hook: G13Hook,
    targets: Vec<Filter>,
    effects: Vec<Effect>,
    optional: bool,
) -> usize {
    let n = d.triggers.len();
    let ability = Ability::new(targets, effects);
    d.triggers.push(Trigger {
        when: When::Never,
        ability: if optional { ability.optional() } else { ability },
    });
    d.lp_pb.g13_hook = Some((hook, n));
    n
}

fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

fn token(def: usize) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n: 1,
    }
}

fn plain(scope: Scope, power: i32, toughness: i32, keywords: Keywords) -> Static {
    Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope,
        your_turn_only: false,
        condition: None,
        power,
        toughness,
        keywords,
        set_colors: None,
        becomes_land: false,
    }
}

/// "This creature gets +1/+0 for each other Rat you control." on a Rat: printed power one less,
/// +1/+0 for each Rat you control (itself included).
fn per_other_rat(d: &mut CardDef) {
    d.power -= 1;
    d.statics.push(Static {
        scale: Some(Scale::PerYouControlSubtype("Rat")),
        ..plain(Scope::This, 1, 0, Keywords::NONE)
    });
}

const GRAVEYARD_CARD_OPP: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    graveyard: Some(false),
    controller: Controller::Opponent,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Ashcoat of the Shadow Swarm" => s(
            &[
                "Whenever Ashcoat attacks or blocks, other Rats you control get +X/+X until end of turn, where X is the number of Rats you control.",
                "At the beginning of your end step, you may mill four cards. If you do, return up to two Rat creature cards from your graveyard to your hand.",
            ],
            |d, _| {
                for when in [When::Attacks, When::Blocks] {
                    on(d, when, vec![], vec![g13(G13Effect::PumpOthersPerSubtype("Rat"))]);
                }
                let mill = Effect::Mill { who: Who::You, n: 4 };
                let back = g13(G13Effect::ReturnSubtypeCreaturesUpTo("Rat", 2));
                may(d, When::EndStep { your_turn_only: true }, vec![], vec![mill, back]);
            },
        ),
        "Ayula's Influence" => s(&["Discard a land card: Create a 2/2 green Bear creature token."], |d, t| {
            let n = activated(d, "", false, vec![], vec![token(t.bear)]);
            d.activated[n].discard_land_card = true;
        }),
        "Bard the Bowman" => s(
            &["Whenever you draw your second card each turn, put a +1/+1 counter on target creature. It gains lifelink until end of turn."],
            |d, _| {
                let lifelink = Effect::Grant { slot: 0, keywords: Keywords::LIFELINK };
                on(d, When::YouDrawSecond, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, lifelink]);
            },
        ),
        "Bard, Heir of Girion" => s(&["Other creatures you control get +1/+1.", "Whenever you attack, draw a card."], |d, _| {
            d.statics.push(plain(Scope::OtherYourCreatures, 1, 1, Keywords::NONE));
            on(d, When::YouAttack, vec![], vec![draw(1)]);
        }),
        "Big Apple, 3 a.m." => s(
            &[
                "This land enters tapped. As it enters, choose a color.",
                "{T}: Add one mana of the chosen color.",
                "{5}, {T}: Create a 1/1 black Rat creature token for each opponent you have.",
            ],
            |d, t| {
                d.enters_tapped = true;
                d.choose_color = true;
                d.mana_of_chosen_color = true;
                activated(d, "{5}", true, vec![], vec![g13(G13Effect::TokensPerOpponent(t.rat))]);
            },
        ),
        "Blast Zone" => s(
            &[
                "This land enters with a charge counter on it.",
                "{T}: Add {C}.",
                "{X}{X}, {T}: Put X charge counters on this land.",
                "{3}, {T}, Sacrifice this land: Destroy each nonland permanent with mana value equal to the number of charge counters on this land.",
            ],
            |d, _| {
                // Charge counters are its own kind (`kind_counters`).
                d.zones.enters_with_kind_counters = 1;
                colorless(d);
                activated(d, "{X}{X}", true, vec![], vec![g13(G13Effect::KindCountersSelfX)]);
                let n = activated(d, "{3}", true, vec![], vec![g13(G13Effect::DestroyMvEqualCounters)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Bloodbond March" => s(
            &["Whenever a player casts a creature spell, each player returns all cards with the same name as that spell from their graveyard to the battlefield."],
            |d, _| {
                hooked(d, G13Hook::PlayerCastsCreature, vec![], vec![g13(G13Effect::ReturnSpellNameFromGraveyards)], false);
            },
        ),
        "Chronicle of Victory" => s(
            &[
                "As Chronicle of Victory enters, choose a creature type.",
                "Creatures you control of the chosen type get +2/+2 and have first strike and trample.",
                "Whenever you cast a spell of the chosen type, draw a card.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                let k = Keywords::FIRST_STRIKE.with(Keywords::TRAMPLE);
                d.statics.push(plain(Scope::YourCreaturesOfChosenType, 2, 2, k));
                on(d, When::LpVYouCastSpellOfChosenType, vec![], vec![draw(1)]);
            },
        ),
        "Cover of Darkness" => s(
            &[
                "As this enchantment enters, choose a creature type.",
                "Creatures of the chosen type have fear.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                static_on(d, Scope::G5CreaturesOfChosenType, false, Keywords::FEAR);
            },
        ),
        "Dollmaker's Shop // Porcelain Gallery" => s(
            &[
                "Whenever one or more non-Toy creatures you control attack a player, create a 1/1 white Toy artifact creature token.",
                "Split: Creatures you control have base power and toughness each equal to the number of creatures you control.",
            ],
            |d, t| {
                // A Room (CR 709.5): each door's ability works only while that door is unlocked.
                d.zones.room = true;
                hooked(d, G13Hook::NonToyAttackPlayer, vec![], vec![token(t.grown("toy_1_1_white"))], false);
                omen(d, Ability::new(vec![], vec![]));
                d.lp_pb.g13_gallery = true; // `Game::g13_gallery_pt`, right door only
            },
        ),
        "Doran, Besieged by Time" => s(
            &[
                "Each creature spell you cast with toughness greater than its power costs {1} less to cast.",
                "Whenever a creature you control attacks or blocks, it gets +X/+X until end of turn, where X is the difference between its power and toughness.",
            ],
            |d, _| {
                d.lp_pb.g13_doran_discount = true;
                hooked(d, G13Hook::CreatureYouControlAttacksOrBlocks, vec![], vec![g13(G13Effect::PumpDifference)], false);
            },
        ),
        "Doubling Chant" => s(
            &["For each creature you control, you may search your library for a creature card with the same name as that creature. Put those cards onto the battlefield, then shuffle."],
            |d, _| spell(d, vec![], vec![g13(G13Effect::DoublingChant)]),
        ),
        "Drownyard Temple" => s(&["{T}: Add {C}.", "{3}: Return this card from your graveyard to the battlefield tapped."], |d, _| {
            colorless(d);
            let n = activated(d, "{3}", false, vec![], vec![Effect::ReturnSelfTapped]);
            d.activated[n].from_graveyard = true;
        }),
        "Echoing Deeps" => s(
            &[
                "You may have this land enter tapped as a copy of any land card in a graveyard, except it's a Cave in addition to its other types.",
                "{T}: Add {C}.",
            ],
            |d, _| {
                d.zones.enters_as_land_copy_tapped = true;
                d.lp_pb.g13_copy_graveyard_land = true;
                d.zones.copy_adds_subtypes = &["Cave"];
                colorless(d);
            },
        ),
        "Echoing Return" => s(
            &["Return target creature card and all other cards with the same name as that card from your graveyard to your hand."],
            |d, _| spell(d, vec![graveyard_cards(true, Controller::You)], vec![g13(G13Effect::ReturnSameNameToHand(0))]),
        ),
        "Edge of Autumn" => s(
            &[
                "If you control four or fewer lands, search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
                "Cycling—Sacrifice a land.",
            ],
            |d, _| {
                spell(d, vec![], vec![g13(G13Effect::SearchBasicTappedIfLandsAtMost(4))]);
                let n = activated(d, "", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
                d.activated[n].sacrifice_land = true;
            },
        ),
        "Emrakul, the Exigent Doom" => s(
            &[
                "When you cast this spell, untap all lands you control.",
                "Ward—Sacrifice three permanents.",
                "{3}, Exile this card from your hand: Target land gains \"{T}: Add {C}{C}\" until this card is cast from exile. You may cast this card for as long as it remains exiled.",
            ],
            |d, _| {
                on(d, When::CastThisSpell, vec![], vec![Effect::UntapLandsYouControl]);
                d.ward_sacrifice = 3;
                let land = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    lands: true,
                    ..Filter::ANY
                };
                let n = activated(d, "{3}", false, vec![land], vec![g13(G13Effect::EmrakulGrant(0))]);
                d.activated[n].from_hand_exile = true;
            },
        ),
        "Eviscerator's Insight" => s(
            &[
                "As an additional cost to cast this spell, sacrifice an artifact or creature.",
                "Draw two cards.",
                "Flashback {4}{B}",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeArtifactOrCreature);
                spell(d, vec![], vec![draw(2)]);
                d.flashback = ManaCost::parse("{4}{B}");
            },
        ),
        "Excavation" => s(&["{1}, Sacrifice a land: Draw a card. Any player may activate this ability."], |d, _| {
            let n = activated(d, "{1}", false, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_land = true;
            d.lp_pb.g13_any_player_activates = true;
        }),
        "Fatehold Charm" => s(
            &[
                "Choose one —",
                "• Draw a card. Empower Jace 2.",
                "• Return target spell or creature to its owner's hand.",
                "• Creatures you control get +1/+2 until end of turn.",
            ],
            |d, t| {
                let jace = g13(G13Effect::EmpowerJace { n: 2, def: t.grown("jace_empower") });
                let spell_or_creature = Filter {
                    players: false,
                    planeswalkers: false,
                    spells: true,
                    ..Filter::ANY
                };
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![draw(1), jace]),
                        Ability::new(vec![spell_or_creature], vec![Effect::BounceSpellOrPermanent(0)]),
                        Ability::new(vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 2 }]),
                    ],
                );
            },
        ),
        "Fix What's Broken" => s(
            &[
                "As an additional cost to cast this spell, pay X life.",
                "Return each artifact and creature card with mana value X from your graveyard to the battlefield.",
            ],
            |d, _| {
                d.mana_ext.pay_x_life = true;
                spell(d, vec![], vec![g13(G13Effect::ReanimateArtifactsCreaturesMvX)]);
            },
        ),
        "Great Gilded Boat" => s(&["Whenever you attack, recruit.", "Crew 2"], |d, t| {
            on(d, When::YouAttack, vec![], vec![g13(G13Effect::Recruit(t.human_soldier))]);
            let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
            d.activated[n].crew = 2;
        }),
        "Hall of Echoes" => s(
            &[
                "{T}: Add {C}.",
                "{5}: This land becomes a copy of target creature you control until end of turn. The \"legend rule\" doesn't apply to permanents you control this turn.",
            ],
            |d, _| {
                colorless(d);
                let effects = vec![Effect::BecomeCopyOfSlotUntilEot(0), g13(G13Effect::NoLegendRuleThisTurn)];
                activated(d, "{5}", false, vec![YOUR_CREATURE], effects);
            },
        ),
        "Horn of Gondor" => s(
            &[
                "When Horn of Gondor enters, create a 1/1 white Human Soldier creature token.",
                "{3}, {T}: Create X 1/1 white Human Soldier creature tokens, where X is the number of Humans you control.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![token(t.human_soldier)]);
                let x = Effect::CreateTokensPerYouControl { def: t.human_soldier, sub: "Human" };
                activated(d, "{3}", true, vec![], vec![x]);
            },
        ),
        "Ink-Eyes, Servant of Oni" => s(
            &[
                "Ninjutsu {3}{B}{B}",
                "Whenever Ink-Eyes deals combat damage to a player, you may put target creature card from that player's graveyard onto the battlefield under your control.",
                "{1}{B}: Regenerate Ink-Eyes.",
            ],
            |d, _| {
                // Ninjutsu (CR 702.49): from hand, returning an unblocked attacker (game/lp_cl.rs).
                let n = activated(d, "{3}{B}{B}", false, vec![], vec![Effect::LaneLpCl(bolt_core::LpClEffect::Ninjutsu)]);
                d.activated[n].lpcl_ninjutsu = true;
                let theirs = Filter { mp_that_player: true, ..graveyard_cards(true, Controller::Opponent) };
                may(d, When::DealsCombatDamageToPlayer, vec![theirs], vec![Effect::Reanimate(0)]);
                activated(d, "{1}{B}", false, vec![], vec![Effect::RegenerateSelf]);
            },
        ),
        "Jaws of Defeat" => s(
            &["Whenever a creature you control enters, target opponent loses life equal to the difference between that creature's power and its toughness."],
            |d, _| {
                let that = Filter { triggering: true, ..CREATURE };
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                let lose = g13(G13Effect::LoseLifeDifference { creature: 0, player: 1 });
                on(d, When::AnotherCreatureYouControlEnters, vec![that, opp], vec![lose]);
            },
        ),
        "Karumonix, the Rat King" => s(
            &[
                "Toxic 1",
                "Other Rats you control have toxic 1.",
                "When Karumonix enters, look at the top five cards of your library. You may reveal any number of Rat cards from among them and put the revealed cards into your hand. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                d.toxic = 1;
                d.lp_pb.g13_other_rats_toxic = true; // `Game::g13_toxic`
                on(d, When::Enters, vec![], vec![g13(G13Effect::KarumonixLook)]);
            },
        ),
        "Kindred Dominance" => s(
            &["Choose a creature type. Destroy all creatures that aren't of the chosen type."],
            |d, _| spell(d, vec![], vec![g13(G13Effect::KindredDominance)]),
        ),
        "Lord Skitter, Sewer King" => s(
            &[
                "Whenever another Rat you control enters, exile up to one target card from an opponent's graveyard.",
                "At the beginning of combat on your turn, create a 1/1 black Rat creature token with \"This token can't block.\"",
            ],
            |d, t| {
                d.triggers.push(Trigger {
                    when: When::AnotherYouControlEntersWithSubtype("Rat"),
                    ability: up_to(vec![GRAVEYARD_CARD_OPP], vec![Effect::Exile(0)]),
                });
                on(d, When::BeginCombatYourTurn, vec![], vec![token(t.rat_cant_block)]);
            },
        ),
        "Lush Oasis" => s(
            &[
                "This land enters tapped.",
                "When this land enters, it deals 1 damage to target opponent.",
                "{T}: Add {G} or {U}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                on(d, When::Enters, vec![opp], vec![damage(1, Recipient::Target(0))]);
                d.mana = Some(ManaSource::of(&[Color::Green, Color::Blue]));
            },
        ),
        "Marrow-Gnawer" => s(
            &[
                "All Rats have fear.",
                "{T}, Sacrifice a Rat: Create X 1/1 black Rat creature tokens, where X is the number of Rats you control.",
            ],
            |d, t| {
                static_on(d, Scope::LpJSubtypeCreatures("Rat"), false, Keywords::FEAR);
                let x = Effect::CreateTokensPerYouControl { def: t.rat, sub: "Rat" };
                let n = activated(d, "", true, vec![], vec![x]);
                d.activated[n].sacrifice_subtype = Some("Rat");
            },
        ),
        "Minn, Wily Illusionist" => s(
            &[
                "Whenever you draw your second card each turn, create a 1/1 blue Illusion creature token with \"This token gets +1/+0 for each other Illusion you control.\"",
                "Whenever an Illusion you control dies, you may put a permanent card with mana value less than or equal to that creature's power from your hand onto the battlefield.",
            ],
            |d, t| {
                on(d, When::YouDrawSecond, vec![], vec![token(t.grown("illusion_minn"))]);
                let put = g13(G13Effect::PermanentFromHandMvAtMostAmount);
                on(d, When::ThisOrAnotherYouControlDiesWithSubtype("Illusion"), vec![], vec![put]);
                d.lp_pb.g13_minn = true; // the power as it last existed (`Game::g13_minn_died`)
            },
        ),
        "Mirror Box" => s(
            &[
                "The \"legend rule\" doesn't apply to permanents you control.",
                "Each legendary creature you control gets +1/+1.",
                "Each nontoken creature you control gets +1/+1 for each other creature you control with the same name as that creature.",
            ],
            |d, _| {
                d.no_legend_rule = true;
                d.lp_pb.g13_mirror_box = true; // `Game::g13_pt_bonus`
            },
        ),
        "Mudflat Village" => s(
            &[
                "{T}: Add {C}.",
                "{T}: Add {B}. Spend this mana only to cast a creature spell.",
                "{1}{B}, {T}, Sacrifice this land: Return target Bat, Lizard, Rat, or Squirrel card from your graveyard to your hand.",
            ],
            |d, _| {
                colorless(d);
                // A mana ability adding restricted mana (game/restricted_mana.rs).
                activated(d, "", true, vec![], vec![g13(G13Effect::AddBlackForCreatures)]);
                let card = Filter {
                    subtypes_any: &["Bat", "Lizard", "Rat", "Squirrel"],
                    ..graveyard_cards(false, Controller::You)
                };
                let n = activated(d, "{1}{B}", true, vec![card], vec![Effect::Bounce(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Oboro, Palace in the Clouds" => s(&["{T}: Add {U}.", "{1}: Return Oboro to its owner's hand."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Blue]));
            activated(d, "{1}", false, vec![], vec![Effect::BounceSelf]);
        }),
        "Pack Rat" => s(
            &[
                "Pack Rat's power and toughness are each equal to the number of Rats you control.",
                "{2}{B}, Discard a card: Create a token that's a copy of this creature.",
            ],
            |d, _| {
                // A characteristic-defining ability (CR 604.3): 0/0, +1/+1 for each Rat you control.
                d.power = 0;
                d.toughness = 0;
                d.statics.push(Static {
                    scale: Some(Scale::PerYouControlSubtype("Rat")),
                    ..plain(Scope::This, 1, 1, Keywords::NONE)
                });
                let copy = Effect::CopyToken { slot: None, haste_and_sacrifice: false, extra_subtype: None };
                let n = activated(d, "{2}{B}", false, vec![], vec![copy]);
                d.activated[n].discard_any_card = true;
            },
        ),
        "Pair o' Dice Lost" => s(
            &["Roll two six-sided dice. Return any number of cards with total mana value X or less from your graveyard to your hand, where X is the total of those results. Exile Pair o' Dice Lost."],
            |d, _| spell(d, vec![], vec![g13(G13Effect::PairODice)]),
        ),
        "Persistent Marshstalker" => s(
            &[
                "This creature gets +1/+0 for each other Rat you control.",
                "Threshold — Whenever you attack with one or more Rats, if there are seven or more cards in your graveyard, you may pay {2}{B}. If you do, return this card from your graveyard to the battlefield tapped and attacking.",
            ],
            |d, _| {
                per_other_rat(d);
                let pay = Effect::MayPay(ManaCost::parse("{2}{B}").expect("cost"));
                let n = hooked(d, G13Hook::RatsAttackFromGraveyard, vec![], vec![pay, g13(G13Effect::ReturnSelfAttacking)], false);
                d.triggers[n].ability.condition = Some(Condition::Threshold);
            },
        ),
        "Piper of the Swarm" => s(
            &[
                "Rats you control have menace.",
                "{1}{B}, {T}: Create a 1/1 black Rat creature token.",
                "{2}{B}{B}, {T}, Sacrifice three Rats: Gain control of target creature.",
            ],
            |d, t| {
                static_on(d, Scope::OtherYourSubtype("Rat"), false, Keywords::MENACE);
                activated(d, "{1}{B}", true, vec![], vec![token(t.rat)]);
                let n = activated(d, "{2}{B}{B}", true, vec![CREATURE], vec![Effect::LaneLpPa(bolt_core::LpPaEffect::GainControl(0))]);
                d.activated[n].sacrifice_subtype = Some("Rat");
                d.activated[n].sacrifice_subtype_count = 3;
            },
        ),
        "Plague of Vermin" => s(
            &["Starting with you, each player may pay any amount of life. Repeat this process until no one pays life. Each player creates a 1/1 black Rat creature token for each 1 life they paid this way."],
            |d, t| spell(d, vec![], vec![g13(G13Effect::PlagueOfVermin(t.rat))]),
        ),
        "Primal Rage" => s(&["Creatures you control have trample."], |d, _| {
            static_on(d, Scope::YourCreatures, false, Keywords::TRAMPLE)
        }),
        "Rat Colony" => s(
            &[
                "This creature gets +1/+0 for each other Rat you control.",
                "A deck can have any number of cards named Rat Colony.",
            ],
            |d, _| per_other_rat(d), // the deck rule is deckbuilding only (CR 100.2a)
        ),
        "Rat King, Pale Piper" => s(
            &[
                "Whenever Rat King or another nontoken creature you control leaves the battlefield, create a 1/1 black Rat creature token.",
                "{2}, Sacrifice a token: Draw a card.",
            ],
            |d, t| {
                // The "another" trigger doesn't see Rat King himself; his own leaving is `LeavesBattlefield`.
                for when in [When::CreatureYouControlLeavesBattlefield, When::LeavesBattlefield] {
                    on(d, when, vec![], vec![token(t.rat)]);
                }
                d.lp_pb.g13_leaves_nontoken_only = true; // `Game::g13_leave_filter`
                let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_token = true;
            },
        ),
        "Rat King, Verminister" => s(
            &[
                "Disappear — At the beginning of your end step, if a permanent left the battlefield under your control this turn, create a 1/1 black Rat creature token and put a +1/+1 counter on Rat King.",
                "{T}, Sacrifice three Rats: Return target creature card and all other cards with the same name as that card from your graveyard to the battlefield tapped.",
            ],
            |d, t| {
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![g13(G13Effect::Disappear(t.rat))]);
                d.lp_pb.g13_disappear = true;
                let card = graveyard_cards(true, Controller::You);
                let n = activated(d, "", true, vec![card], vec![g13(G13Effect::ReturnSameNameTapped(0))]);
                d.activated[n].sacrifice_subtype = Some("Rat");
                d.activated[n].sacrifice_subtype_count = 3;
            },
        ),
        "Ratcatcher" => s(
            &["At the beginning of your upkeep, you may search your library for a Rat card, reveal it, put it into your hand, then shuffle."],
            |d, _| {
                // Searching may find nothing, which covers "you may".
                let rat = search(SearchFor::Subtype("Rat"), SearchTo::Hand);
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![rat]);
            },
        ),
        "Realmwalker" => s(
            &[
                "Changeling",
                "As this creature enters, choose a creature type.",
                "You may look at the top card of your library any time.",
                "You may cast creature spells of the chosen type from the top of your library.",
            ],
            |d, _| {
                d.changeling = true;
                d.choose_creature_type = true;
                d.lp_pb.g13_top_chosen_type = true; // looking at the top card is information only
            },
        ),
        "Remembrance" => s(
            &["Whenever a nontoken creature you control dies, you may search your library for a card with the same name as that creature, reveal it, put it into your hand, then shuffle."],
            |d, _| {
                // The source is an enchantment, so "another" nontoken creature is every one.
                let that = Filter { triggering: true, ..graveyard_cards(true, Controller::You) };
                let find = g13(G13Effect::SearchSameNameAsExtra);
                on(d, When::AnotherNontokenCreatureYouControlDies, vec![that], vec![find]);
            },
        ),
        "Shadowy Backstreet" => s(
            &["This land enters tapped.", "When this land enters, surveil 1."],
            |d, _| {
                d.enters_tapped = true;
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 1 }]);
            },
        ),
        "Shorikai, Genesis Engine" => s(
            &[
                "{1}, {T}: Draw two cards, then discard a card. Create a 1/1 colorless Pilot creature token with \"This token crews Vehicles as though its power were 2 greater.\"",
                "Crew 8",
            ],
            |d, t| {
                // The engine's Pilot also saddles Mounts as though its power were 2 greater
                // (Defend the Rider's); only a Mount tells them apart (CR 702.171a).
                activated(d, "{1}", true, vec![], vec![draw(2), discard(1), token(t.pilot)]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 8;
            },
        ),
        "Slogurk, the Overslime" => s(
            &[
                "Whenever a land card is put into your graveyard from anywhere, put a +1/+1 counter on Slogurk.",
                "Remove three +1/+1 counters from Slogurk: Return it to its owner's hand.",
                "When Slogurk leaves the battlefield, return up to three target land cards from your graveyard to your hand.",
            ],
            |d, _| {
                on(d, When::LandCardsToYourGraveyard, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let n = activated(d, "", false, vec![], vec![Effect::BounceSelf]);
                d.activated[n].remove_plus_counters = 3;
                let land = Filter { land_cards: true, ..graveyard_cards(false, Controller::You) };
                let back = vec![Effect::Bounce(0), Effect::Bounce(1), Effect::Bounce(2)];
                d.triggers.push(Trigger {
                    when: When::LeavesBattlefield,
                    ability: up_to(vec![land, land, land], back),
                });
            },
        ),
        "Spelunking" => s(
            &[
                "When this enchantment enters, draw a card, then you may put a land card from your hand onto the battlefield. If you put a Cave onto the battlefield this way, you gain 4 life.",
                "Lands you control enter untapped.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1), g13(G13Effect::SpelunkingLand)]);
                d.mana_ext.your_lands_enter_untapped = true;
            },
        ),
        "Talon Gates of Madara" => s(
            &[
                "When this land enters, up to one target creature phases out.",
                "{T}: Add {C}.",
                "{1}, {T}: Add one mana of any color.",
                "{4}: Put this card from your hand onto the battlefield.",
            ],
            |d, _| {
                d.triggers.push(Trigger {
                    when: When::Enters,
                    ability: up_to(vec![CREATURE], vec![Effect::PhaseOutSlot(0)]),
                });
                colorless(d);
                // A paid mana ability making one mana, as Planar Nexus's.
                let any = ManaSource::of(&Color::ALL);
                d.paid_mana = Some((ManaCost::parse("{1}").expect("a mana cost"), [any, ManaSource::default()]));
                let n = activated(d, "{4}", false, vec![], vec![g13(G13Effect::PutSelfFromHand)]);
                d.lp_pb.g13_from_hand = Some(n);
            },
        ),
        "The Arkenstone // Seek the Heart" => s(
            &[
                "Creatures you control get +1/+1.",
                "At the beginning of your end step, draw a card.",
                "Omen: Search your library for a legendary creature card, reveal it, put it into your hand, then shuffle.",
            ],
            |d, _| {
                d.statics.push(plain(Scope::YourCreatures, 1, 1, Keywords::NONE));
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![draw(1)]);
                omen(d, Ability::new(vec![], vec![search(SearchFor::LpPdLegendaryCreature, SearchTo::Hand)]));
                d.adventure = true;
            },
        ),
        "The Theorist, Jace Beleren" => s(
            &[
                "At the beginning of each opponent's draw step, you draw a card.",
                "+1: Create a 1/1 blue Illusion creature token.",
                "\u{2212}2: For each opponent, return up to one target artifact or creature that player controls to its owner's hand.",
                "\u{2212}6: Draw three cards. Then put X +1/+1 counters on each creature you control, where X is the number of cards in your hand.",
            ],
            |d, t| {
                let mut a = Ability::new(vec![], vec![draw(1)]);
                a.condition = Some(Condition::NotYourTurn);
                d.triggers.push(Trigger { when: When::EachDrawStep, ability: a });
                loyalty(d, 1, Ability::new(vec![], vec![token(t.grown("illusion_1_1_blue"))]));
                let theirs = Filter {
                    players: false,
                    planeswalkers: false,
                    artifacts: true,
                    controller: Controller::Opponent,
                    ..Filter::ANY
                };
                let slots = per_player(theirs, bolt_core::LpPdSlot::EachUpTo);
                loyalty(d, -2, up_to(slots, per_slot(theirs, Effect::Bounce)));
                loyalty(d, -6, Ability::new(vec![], vec![draw(3), g13(G13Effect::CountersPerCardInHand)]));
            },
        ),
        _ => None,
    }
}

/// The cards scripted here.
pub const PG_GROW_R13_PB_SCRIPTED: &[&str] = &[
    "Ashcoat of the Shadow Swarm",
    "Ayula's Influence",
    "Bard the Bowman",
    "Bard, Heir of Girion",
    "Big Apple, 3 a.m.",
    "Blast Zone",
    "Bloodbond March",
    "Chronicle of Victory",
    "Cover of Darkness",
    "Dollmaker's Shop // Porcelain Gallery",
    "Doran, Besieged by Time",
    "Doubling Chant",
    "Drownyard Temple",
    "Echoing Deeps",
    "Echoing Return",
    "Edge of Autumn",
    "Emrakul, the Exigent Doom",
    "Eviscerator's Insight",
    "Excavation",
    "Fatehold Charm",
    "Fix What's Broken",
    "Great Gilded Boat",
    "Hall of Echoes",
    "Horn of Gondor",
    "Ink-Eyes, Servant of Oni",
    "Jaws of Defeat",
    "Karumonix, the Rat King",
    "Kindred Dominance",
    "Lord Skitter, Sewer King",
    "Lush Oasis",
    "Marrow-Gnawer",
    "Minn, Wily Illusionist",
    "Mirror Box",
    "Mudflat Village",
    "Oboro, Palace in the Clouds",
    "Pack Rat",
    "Pair o' Dice Lost",
    "Persistent Marshstalker",
    "Piper of the Swarm",
    "Plague of Vermin",
    "Primal Rage",
    "Rat Colony",
    "Rat King, Pale Piper",
    "Rat King, Verminister",
    "Ratcatcher",
    "Realmwalker",
    "Remembrance",
    "Shadowy Backstreet",
    "Shorikai, Genesis Engine",
    "Slogurk, the Overslime",
    "Spelunking",
    "Talon Gates of Madara",
    "The Arkenstone // Seek the Heart",
    "The Theorist, Jace Beleren",
];
