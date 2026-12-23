//! Pool-grow round 3 (lane PD): the 51 cards of `grow_rounds.json[2]`. Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/pg_grow_r3_pd.rs. Engine pieces: bolt-core/src/game/gr_pd.rs
//! (each behind the per-game `GrowPdState::on` gate).
#![allow(unused_imports)]

use super::*;
use bolt_core::{GrowPdEffect, LpGuCost, LpPaEffect};

fn gr(e: GrowPdEffect) -> Effect {
    Effect::GrowPd(e)
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

const YOUR_LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    controller: Controller::You,
    ..Filter::ANY
};

const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

/// "This land enters tapped with two charge counters on it." "{T}: Add {c}." "{T}, Remove a charge
/// counter from this land: Add one mana of any color." (the Vivid lands)
fn vivid(d: &mut CardDef, c: Color) {
    d.enters_tapped = true;
    d.zones.enters_with_kind_counters = 2;
    d.mana = Some(ManaSource::of(&Color::ALL));
    d.mana_ext.colored_removes_kind_counter = true;
    d.gr_pd.charge_free_color = Some(c as u8);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Absolute Virtue" => s(
            &["This spell can't be countered.", "You have protection from each of your opponents."],
            |d, _| {
                d.uncounterable = true;
                d.gr_pd.you_protection_from_opponents = true;
            },
        ),
        "Archivist of Oghma" => s(&["Whenever an opponent searches their library, you gain 1 life and draw a card."], |d, _| {
            on(d, When::OpponentSearchesLibrary, vec![], vec![gain(1), draw(1)]);
        }),
        "Armored Scrapgorger" => s(
            &[
                "This creature gets +3/+0 as long as it has three or more oil counters on it.",
                "{T}: Add one mana of any color.",
                "Whenever this creature becomes tapped, exile target card from a graveyard and put an oil counter on this creature.",
            ],
            |d, _| {
                // Oil counters are its kind counters (`Object::kind_counters`).
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 3;
                st.condition = Some(StaticCondition::KindCountersAtLeast(3));
                d.mana = Some(ManaSource::of(&Color::ALL));
                let card = graveyard_cards(false, Controller::Any);
                on(d, When::BecomesTapped, vec![card], vec![Effect::Exile(0), Effect::KindCounterSelf(1)]);
            },
        ),
        "Badgermole Cub" => s(
            &["When this creature enters, earthbend 1.", "Whenever you tap a creature for mana, add an additional {G}."],
            |d, _| {
                // Earthbend (lane PA, as Ba Sing Se): the land's return trigger follows.
                on(d, When::Enters, vec![YOUR_LAND], vec![Effect::LaneLpPa(LpPaEffect::Earthbend { slot: 0, n: 1 })]);
                d.lp_pa.earthbend_return_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![Effect::LaneLpPa(LpPaEffect::ReturnExtraTapped)]);
                d.mana_ext.your_creatures_add = Some(Color::Green);
            },
        ),
        "Captain Sisay" => s(
            &["{T}: Search your library for a legendary card, reveal that card, put it into your hand, then shuffle."],
            |d, _| {
                activated(d, "", true, vec![], vec![search(SearchFor::GrPdLegendary, SearchTo::Hand)]);
            },
        ),
        "Contagion Clasp" => s(
            &["When this artifact enters, put a -1/-1 counter on target creature.", "{4}, {T}: Proliferate."],
            |d, _| {
                on(d, When::Enters, vec![CREATURE], vec![Effect::MinusCounter(0)]);
                activated(d, "{4}", true, vec![], vec![Effect::Proliferate]);
            },
        ),
        "Eidolon of Rhetoric" => s(&["Each player can't cast more than one spell each turn."], |d, _| {
            d.lp_pb.one_spell_each_turn = true;
        }),
        "Elspeth Resplendent" => s(
            &[
                "+1: Choose up to one target creature. Put a +1/+1 counter and a counter from among flying, first strike, lifelink, or vigilance on it.",
                "\u{2212}3: Look at the top seven cards of your library. You may put a permanent card with mana value 3 or less from among them onto the battlefield with a shield counter on it. Put the rest on the bottom of your library in a random order.",
                "\u{2212}7: Create five 3/3 white Angel creature tokens with flying.",
            ],
            |d, t| {
                // The +1's counter is chosen with the ability: one +1 for each keyword (CR 606.3:
                // any of them is the loyalty ability activated this turn).
                for k in [Keywords::FLYING, Keywords::FIRST_STRIKE, Keywords::LIFELINK, Keywords::VIGILANCE] {
                    let effects = vec![Effect::Counters { slot: 0, n: 1 }, Effect::KeywordCounter { slot: 0, keywords: k }];
                    loyalty(d, 1, up_to(vec![CREATURE], effects));
                }
                loyalty(d, -3, Ability::new(vec![], vec![gr(GrowPdEffect::ElspethLook)]));
                let angels = Effect::CreateToken { who: Who::You, def: t.angel_3, n: 5 };
                loyalty(d, -7, Ability::new(vec![], vec![angels]));
            },
        ),
        "Endless One" => s(&["This creature enters with X +1/+1 counters on it."], |d, _| {
            d.enters_with_x_counters = true;
        }),
        "Exponential Growth" => s(&["Until end of turn, double target creature's power X times."], |d, _| {
            spell(d, vec![CREATURE], vec![gr(GrowPdEffect::DoublePowerXTimes(0))]);
        }),
        "Fanning the Flames" => s(&["Buyback {3}", "Fanning the Flames deals X damage to any target."], |d, _| {
            d.kicker = ManaCost::parse("{3}");
            d.zones.buyback_mana = true;
            spell(d, vec![Filter::ANY], vec![Effect::DamageX { to: Recipient::Target(0) }]);
        }),
        "Firemane Commando" => s(
            &[
                "Whenever you attack with two or more creatures, draw a card.",
                "Whenever another player attacks with two or more creatures, they draw a card if none of those creatures attacked you.",
            ],
            |d, _| {
                on(d, When::YouAttackWithAtLeast(2), vec![], vec![draw(1)]);
                d.gr_pd.other_player_attacks_two_trigger = Some(d.triggers.len() as u8);
                on(d, When::Never, vec![], vec![gr(GrowPdEffect::AttackerDrawsIfNoneAttackedYou)]);
            },
        ),
        "Gluntch, the Bestower" => s(
            &["At the beginning of your end step, choose a player. They put two +1/+1 counters on a creature they control. Choose a second player to draw a card. Then choose a third player to create two Treasure tokens."],
            |d, t| {
                let gluntch = gr(GrowPdEffect::Gluntch { treasure: t.treasure });
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![gluntch]);
            },
        ),
        "Grafted Exoskeleton" => s(
            &[
                "Equipped creature gets +2/+2 and has infect.",
                "Whenever this Equipment becomes unattached from a permanent, sacrifice that permanent.",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 2, 2, Keywords::NONE);
                d.lp_q.enchanted_has_infect = true; // any attached permanent's "has infect" (lane Q)
                d.gr_pd.sacrifice_when_unattached = Some(d.triggers.len() as u8);
                on(d, When::Never, vec![], vec![gr(GrowPdEffect::SacrificeUnattached)]);
                equip(d, "{2}");
            },
        ),
        "Grand Arbiter Augustin IV" => s(
            &[
                "White spells you cast cost {1} less to cast.",
                "Blue spells you cast cost {1} less to cast.",
                "Spells your opponents cast cost {1} more to cast.",
            ],
            |d, _| {
                d.gr_pd.color_discounts = [1, 1, 0, 0, 0];
                d.gr_pd.opponents_spells_cost_more = 1;
            },
        ),
        "Grateful Apparition" => s(
            &["Whenever this creature deals combat damage to a player or planeswalker, proliferate."],
            |d, _| {
                // Combat damage to a planeswalker isn't seen (no such trigger event): players only.
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::Proliferate]);
            },
        ),
        "Heartbeat of Spring" => s(
            &["Whenever a player taps a land for mana, that player adds one mana of any type that land produced."],
            |d, _| d.mana_ext.all_lands_add_same = true,
        ),
        "Heartwood Storyteller" => s(
            &["Whenever a player casts a noncreature spell, each of that player's opponents may draw a card."],
            |d, _| {
                // Your spells: your opponents may draw; an opponent's: theirs (you among them).
                on(d, When::YouCastNoncreature, vec![], vec![gr(GrowPdEffect::OpponentsOfCasterMayDraw)]);
                d.gr_pd.noncreature_cast_by_opponent_trigger = Some(d.triggers.len() as u8);
                on(d, When::Never, vec![], vec![gr(GrowPdEffect::OpponentsOfCasterMayDraw)]);
            },
        ),
        "Herald of War" => s(
            &[
                "Whenever this creature attacks, put a +1/+1 counter on it.",
                "Angel spells and Human spells you cast cost {1} less to cast for each +1/+1 counter on this creature.",
            ],
            |d, _| {
                on(d, When::Attacks, vec![], vec![Effect::CountersSelf { n: 1 }]);
                d.gr_pd.subtypes_discount_per_counter = Some(("Angel", "Human"));
            },
        ),
        "Horizon Chimera" => s(&["Whenever you draw a card, you gain 1 life."], |d, _| {
            on(d, When::YouDraw, vec![], vec![gain(1)]);
        }),
        "Hunter's Insight" => s(
            &["Choose target creature you control. Whenever that creature deals combat damage to a player or planeswalker this turn, draw that many cards."],
            |d, _| {
                // Combat damage to a planeswalker isn't seen: players only (`chosen_combat_damage`).
                let watch = gr(GrowPdEffect::SlotCombatDamageTrigger { slot: 0, trigger: 0 });
                on(d, When::Never, vec![], vec![Effect::DrawAmount]);
                spell(d, vec![YOUR_CREATURE], vec![watch]);
            },
        ),
        "Into the Flood Maw" => s(
            &[
                "Gift a tapped Fish",
                "Return target creature an opponent controls to its owner's hand. If the gift was promised, instead return target nonland permanent an opponent controls to its owner's hand.",
            ],
            |d, t| {
                d.kicker = Some(ManaCost::default()); // the gift is promised: cast kicked
                spell(d, vec![OPP_CREATURE], vec![Effect::Bounce(0)]);
                d.kicked_spell = Some(Ability::new(vec![OPP_NONLAND], vec![Effect::GiftTappedToken(t.fish), Effect::Bounce(0)]));
            },
        ),
        "Jaya's Immolating Inferno" => s(
            &["Jaya's Immolating Inferno deals X damage to each of up to three targets."],
            |d, _| {
                // The legendary sorcery's restriction is the engine's (CR 205.4e).
                let damage = (0..3).map(|k| Effect::DamageX { to: Recipient::Target(k) }).collect();
                d.spell = Some(up_to(vec![Filter::ANY; 3], damage));
                d.lp_pb.distinct_player_targets = true; // three different targets (CR 115.3)
            },
        ),
        "Land Tax" => s(
            &["At the beginning of your upkeep, if an opponent controls more lands than you, you may search your library for up to three basic land cards, reveal them, put them into your hand, then shuffle."],
            |d, _| {
                let fetch = Effect::Search { what: SearchFor::BasicLand, to: SearchTo::Hand, n: 3, kicked_n: None };
                let mut a = Ability::new(vec![], vec![fetch]).optional();
                a.condition = Some(Condition::OpponentControlsMoreLands);
                d.triggers.push(Trigger { when: When::Upkeep { your_turn_only: true }, ability: a });
            },
        ),
        "Leafkin Avenger" => s(
            &[
                "{T}: Add {G} for each creature with power 4 or greater you control.",
                "{7}{R}: This creature deals damage equal to its power to target player or planeswalker.",
            ],
            |d, _| {
                // The mana ability uses the stack, as Nykthos's and the Altars' do.
                activated(d, "", true, vec![], vec![gr(GrowPdEffect::AddGreenPerCreaturePowerAtLeast(4))]);
                let player_or_walker = Filter { creatures: false, ..Filter::ANY };
                activated(d, "{7}{R}", false, vec![player_or_walker], vec![Effect::DamageEqualSourcePower(0)]);
            },
        ),
        "Lyra Dawnbringer" => s(&["Other Angels you control get +1/+1 and have lifelink."], |d, _| {
            lord(d, "Angel");
            d.statics.last_mut().expect("just added").keywords = Keywords::LIFELINK;
        }),
        "Master of Ceremonies" => s(
            &["At the beginning of your upkeep, each opponent chooses money, friends, or secrets. For each player who chose money, you and that player each create a Treasure token. For each player who chose friends, you and that player each create a 1/1 green and white Citizen creature token. For each player who chose secrets, you and that player each draw a card."],
            |d, t| {
                let choose = gr(GrowPdEffect::Ceremonies { treasure: t.treasure, citizen: t.citizen });
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![choose]);
            },
        ),
        "Mindbreak Trap" => s(
            &[
                "If an opponent cast three or more spells this turn, you may pay {0} rather than pay this spell's mana cost.",
                "Exile any number of target spells.",
            ],
            |d, _| {
                d.alt_cost = Some((ManaCost::default(), 0));
                d.gr_pd.alt_cost_if_opponent_cast_three = true;
                // "Any number": up to eight, as Semester's End.
                let exile = (0..8).map(|k| gr(GrowPdEffect::ExileSpell(k))).collect();
                d.spell = Some(up_to(vec![SPELL; 8], exile));
            },
        ),
        "Mnemonic Betrayal" => s(
            &[
                "Exile all opponents' graveyards. You may cast spells from among those cards this turn, and mana of any type can be spent to cast them. At the beginning of the next end step, if any of those cards remain exiled, return them to their owners' graveyards.",
                "Exile Mnemonic Betrayal.",
            ],
            |d, _| spell(d, vec![], vec![gr(GrowPdEffect::ExileOpponentsGraveyardsCastThisTurn), Effect::ExileSourceSpell]),
        ),
        "Muddle the Mixture" => s(&["Counter target instant or sorcery spell.", "Transmute {1}{U}{U}"], |d, _| {
            spell(d, vec![Filter { spell_instant_or_sorcery: true, ..SPELL }], vec![Effect::Counter(0)]);
            // Transmute (CR 702.53), as Drift of Phantasms: mana value 2.
            let n = activated(d, "{1}{U}{U}", false, vec![], vec![search(SearchFor::ManaValue(2), SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].sorcery = true;
        }),
        "Opal Palace" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}: Add one mana of any color in your commander's color identity. If you spend this mana to cast your commander, it enters with a number of additional +1/+1 counters on it equal to the number of times it's been cast from the command zone this game.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let one = ManaCost::parse("{1}").expect("a mana cost");
                // The output is narrowed to the commander's identity as it's paid (game/gr_pd.rs).
                d.paid_mana = Some((one, [ManaSource::of(&Color::ALL), ManaSource::default()]));
                d.gr_pd.commander_identity_mana = true;
            },
        ),
        "Peter Parker // Amazing Spider-Man" => s(
            &[
                "When Peter Parker enters, create a 2/1 green Spider creature token with reach.",
                "{1}{G}{W}{U}: Transform Peter Parker. Activate only as a sorcery.",
                "Back: Each legendary spell you cast that's one or more colors has web-slinging {G}{W}{U}.",
            ],
            |d, t| {
                let spider = Effect::CreateToken { who: Who::You, def: t.grown("spider_2_1_green_reach"), n: 1 };
                on(d, When::Enters, vec![], vec![spider]);
                let n = activated(d, "{1}{G}{W}{U}", false, vec![], vec![Effect::TransformSelf]);
                d.activated[n].sorcery = true;
                // Turned over by its ability, never cast: the back's mana value is the front's (CR 712.8e).
                let cost = d.cost;
                let b = d.back.as_mut().expect("Amazing Spider-Man");
                b.cost = cost;
                b.gr_pd.legendary_web_slinging = true; // web-slinging (CR 702.188a; game/gr_pd.rs)
            },
        ),
        "Necrogen Rotpriest" => s(
            &[
                "Toxic 2",
                "Whenever a creature you control with toxic deals combat damage to a player, that player gets an additional poison counter.",
                "{1}{B}{G}: Target creature you control with toxic gains deathtouch until end of turn.",
            ],
            |d, _| {
                d.toxic = 2;
                d.gr_pd.toxic_hit_trigger = Some(d.triggers.len() as u8);
                on(d, When::Never, vec![], vec![gr(GrowPdEffect::PoisonAboutPlayer)]);
                let toxic = Filter { grpd_with_toxic: true, ..YOUR_CREATURE };
                activated(d, "{1}{B}{G}", false, vec![toxic], vec![Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH }]);
            },
        ),
        "Nyx Lotus" => s(
            &[
                "Nyx Lotus enters tapped.",
                "{T}: Choose a color. Add an amount of mana of that color equal to your devotion to that color.",
            ],
            |d, _| {
                d.enters_tapped = true;
                // One ability per color, as Nykthos.
                for c in Color::ALL {
                    activated(d, "", true, vec![], vec![Effect::AddManaDevotion(c)]);
                }
            },
        ),
        "Obscuring Haze" => s(
            &[
                "If you control a commander, you may cast this spell without paying its mana cost.",
                "Prevent all damage that would be dealt this turn by creatures your opponents control.",
            ],
            |d, _| {
                d.alt_cost = Some((ManaCost::default(), 0));
                d.alt_cost_needs_commander = true;
                spell(d, vec![], vec![gr(GrowPdEffect::PreventDamageByOpponentsCreaturesThisTurn)]);
            },
        ),
        "Reject Imperfection" => s(
            &["Counter target spell. If that spell's mana value was 3 or less, proliferate."],
            |d, _| spell(d, vec![SPELL], vec![gr(GrowPdEffect::CounterProliferateIfMvAtMost(0, 3))]),
        ),
        "Resplendent Angel" => s(
            &[
                "At the beginning of each end step, if you gained 5 or more life this turn, create a 4/4 white Angel creature token with flying and vigilance.",
                "{3}{W}{W}{W}: Until end of turn, this creature gets +2/+2 and gains lifelink.",
            ],
            |d, t| {
                let angel = Effect::CreateToken { who: Who::You, def: t.angel_4_vigilance, n: 1 };
                let gained = Condition::LpALifeGainedThisTurnAtLeast(5);
                conditional(d, When::EndStep { your_turn_only: false }, gained, vec![], vec![angel]);
                let pump = vec![Effect::PumpSelf { power: 2, toughness: 2 }, Effect::GrantSelf { keywords: Keywords::LIFELINK }];
                activated(d, "{3}{W}{W}{W}", false, vec![], pump);
            },
        ),
        "Rising of the Day" => s(
            &["Creatures you control have haste.", "Legendary creatures you control get +1/+0."],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::HASTE);
                d.gr_pd.legendary_creatures_power = 1;
            },
        ),
        "Serra Paragon" => s(
            &["Once during each of your turns, you may play a land from your graveyard or cast a permanent spell with mana value 3 or less from your graveyard. If you do, it gains \"When this permanent is put into a graveyard from the battlefield, exile it and you gain 2 life.\""],
            |d, _| {
                // The permission and the granted trigger's watch live in game/gr_pd.rs.
                d.gr_pd.graveyard_play_once = Some(d.triggers.len() as u8);
                on(d, When::Never, vec![], vec![gr(GrowPdEffect::ParagonExileGainTwo)]);
            },
        ),
        "Steal Enchantment" => s(&["Enchant enchantment", "You control enchanted enchantment."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![ENCHANTMENT], vec![]));
            d.controls_enchanted = true; // as Treachery
        }),
        "Stump Stomp // Burnwillow Clearing" => s(
            &[
                "Target creature you control deals damage equal to its power to target creature or planeswalker you don't control.",
                "Back: This land enters tapped.",
                "Back: {T}: Add {R} or {G}.",
            ],
            |d, _| {
                let theirs = Filter { players: false, ..Filter::ANY }.controlled_by(Controller::Opponent);
                spell(d, vec![YOUR_CREATURE, theirs], vec![Effect::Bite { from: 0, to: 1 }]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Burnwillow Clearing");
                b.enters_tapped = true;
                b.mana = Some(ManaSource::of(&[Color::Red, Color::Green]));
            },
        ),
        "Tempting Contract" => s(
            &["At the beginning of your upkeep, each opponent may create a Treasure token. For each opponent who does, you create a Treasure token."],
            |d, t| {
                // A tempting offer: the rest runs once for each opponent who accepts (game/seats.rs).
                let treasure = |who| Effect::CreateToken { who, def: t.treasure, n: 1 };
                let offer = vec![Effect::OpponentMay, treasure(Who::EachOpponent), treasure(Who::You)];
                on(d, When::Upkeep { your_turn_only: true }, vec![], offer);
            },
        ),
        "The Tarrasque" => s(
            &[
                "The Tarrasque has haste and ward {10} as long as it was cast.",
                "Whenever The Tarrasque attacks, it fights target creature defending player controls.",
            ],
            |d, _| {
                d.gr_pd.haste_ward_if_cast = 10;
                let theirs = Filter { mp_that_player: true, ..OPP_CREATURE }; // the defending player's
                on(d, When::Attacks, vec![theirs], vec![Effect::Fight(0)]);
            },
        ),
        "Time Sieve" => s(&["{T}, Sacrifice five artifacts: Take an extra turn after this one."], |d, _| {
            let n = activated(d, "", true, vec![], vec![Effect::ExtraTurn]);
            d.lp_gu.named_cost = Some((n, LpGuCost::SacrificeArtifacts(5)));
        }),
        "Tivit, Seller of Secrets" => s(
            &[
                "Flying, ward {3}",
                "Council's dilemma \u{2014} Whenever Tivit enters or deals combat damage to a player, starting with you, each player votes for evidence or bribery. For each evidence vote, investigate. For each bribery vote, create a Treasure token.",
                "While voting, you may vote an additional time.",
            ],
            |d, t| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                d.ward = ManaCost::parse("{3}");
                let vote = gr(GrowPdEffect::TivitVote { clue: t.clue, treasure: t.treasure });
                on(d, When::Enters, vec![], vec![vote]);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![vote]);
            },
        ),
        "Transmute Artifact" => s(
            &["Sacrifice an artifact. If you do, search your library for an artifact card. If that card's mana value is less than or equal to the sacrificed artifact's mana value, put it onto the battlefield. If it's greater, you may pay {X}, where X is the difference. If you do, put it onto the battlefield. If you don't, put it into its owner's graveyard. Then shuffle."],
            |d, _| spell(d, vec![], vec![gr(GrowPdEffect::TransmuteArtifact)]),
        ),
        "Urban Utopia" => s(
            &["Enchant land", "When this Aura enters, draw a card.", "Enchanted land has \"{T}: Add one mana of any color.\""],
            |d, _| {
                d.aura = true;
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                d.spell = Some(Ability::new(vec![land], vec![]));
                on(d, When::Enters, vec![], vec![draw(1)]);
                d.gr_pd.enchanted_land_any_color = true;
            },
        ),
        "Vexing Bauble" => s(
            &[
                "Whenever a player casts a spell, if no mana was spent to cast it, counter that spell.",
                "{1}, {T}, Sacrifice this artifact: Draw a card.",
            ],
            |d, _| {
                on(d, When::YouCast, vec![], vec![Effect::CounterTriggeringSpellIfNoManaSpent]);
                on(d, When::OpponentCasts, vec![], vec![Effect::CounterTriggeringSpellIfNoManaSpent]);
                let n = activated(d, "{1}", true, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Vivid Creek" => s(
            &[
                "This land enters tapped with two charge counters on it.",
                "{T}: Add {U}.",
                "{T}, Remove a charge counter from this land: Add one mana of any color.",
            ],
            |d, _| vivid(d, Color::Blue),
        ),
        "Vivid Grove" => s(
            &[
                "This land enters tapped with two charge counters on it.",
                "{T}: Add {G}.",
                "{T}, Remove a charge counter from this land: Add one mana of any color.",
            ],
            |d, _| vivid(d, Color::Green),
        ),
        "Wrap in Vigor" => s(&["Regenerate each creature you control."], |d, _| {
            spell(d, vec![], vec![Effect::RegenerateEachCreatureYouControl]);
        }),
        _ => None,
    }
}

pub const PG_GROW_R3_PD_SCRIPTED: &[&str] = &[
    "Absolute Virtue",
    "Archivist of Oghma",
    "Armored Scrapgorger",
    "Badgermole Cub",
    "Captain Sisay",
    "Contagion Clasp",
    "Eidolon of Rhetoric",
    "Elspeth Resplendent",
    "Endless One",
    "Exponential Growth",
    "Fanning the Flames",
    "Firemane Commando",
    "Gluntch, the Bestower",
    "Grafted Exoskeleton",
    "Grand Arbiter Augustin IV",
    "Grateful Apparition",
    "Heartbeat of Spring",
    "Heartwood Storyteller",
    "Herald of War",
    "Horizon Chimera",
    "Hunter's Insight",
    "Into the Flood Maw",
    "Jaya's Immolating Inferno",
    "Land Tax",
    "Leafkin Avenger",
    "Lyra Dawnbringer",
    "Master of Ceremonies",
    "Mindbreak Trap",
    "Mnemonic Betrayal",
    "Muddle the Mixture",
    "Necrogen Rotpriest",
    "Opal Palace",
    "Peter Parker // Amazing Spider-Man",
    "Nyx Lotus",
    "Obscuring Haze",
    "Reject Imperfection",
    "Resplendent Angel",
    "Rising of the Day",
    "Serra Paragon",
    "Steal Enchantment",
    "Stump Stomp // Burnwillow Clearing",
    "Tempting Contract",
    "The Tarrasque",
    "Time Sieve",
    "Transmute Artifact",
    "Tivit, Seller of Secrets",
    "Urban Utopia",
    "Vexing Bauble",
    "Vivid Creek",
    "Vivid Grove",
    "Wrap in Vigor",
];
