//! Pool-grow round 11 (lane PC, scripted by lane PE): the 52 cards of `grow_rounds.json[10]`.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/pg_grow_r11_pc.rs. Engine pieces:
//! bolt-core/src/game/gr_pc11.rs (each hook behind the per-game `GrowPcState::on` gate).
#![allow(unused_imports)]

use super::*;
use bolt_core::{GrowPcEffect, LpPbEffect, LpPdEffect};

fn lane(e: LpPbEffect) -> Effect {
    Effect::LaneLpPb(e)
}

fn gr(e: GrowPcEffect) -> Effect {
    Effect::GrowPc(e)
}

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

const NONLAND_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    nonland_permanents: true,
    ..Filter::ANY
};

const YOUR_ARTIFACT_OR_CREATURE: Filter = Filter {
    players: false,
    planeswalkers: false,
    artifacts: true,
    ..Filter::ANY
}
.controlled_by(Controller::You);

const NONCREATURE_SPELL: Filter = Filter {
    spell_creature: Some(false),
    ..SPELL
};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

const INSTANT_OR_SORCERY_SPELL: Filter = Filter {
    spell_instant_or_sorcery: true,
    ..SPELL
};

/// "Cycling {cost}": "{cost}, Discard this card: Draw a card." from your hand.
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
    d.activated[n].cycling = true;
}

/// "{T}, Tap an untapped `what` you control: Add `effect`'s mana."
fn tap_another_for_mana(d: &mut CardDef, what: Filter, effect: Effect) {
    let n = activated(d, "", true, vec![], vec![effect]);
    d.activated[n].tap_named_permanent = Some(what);
}

/// "Take an extra turn after this one. At the beginning of that turn's end step, you lose the
/// game." (Final Fortune, Last Chance, Warrior's Oath): the loss is its trigger 0, a delayed
/// trigger (CR 603.7) put on the stack by game/gr_pc11.rs.
fn doomed_extra_turn(d: &mut CardDef) {
    spell(
        d,
        vec![],
        vec![gr(GrowPcEffect::ExtraTurnThenLose { trigger: 0 })],
    );
    on(
        d,
        When::Never,
        vec![],
        vec![Effect::LaneLpPd(LpPdEffect::YouLoseTheGame)],
    );
}

/// "Partner with `other`": "When this creature enters, target player may put `other` into their
/// hand from their library, then shuffle" (you, as for Pippin and Ukkima).
fn partner_with(d: &mut CardDef, other: &'static [&'static str]) {
    may(
        d,
        When::Enters,
        vec![],
        vec![search(SearchFor::Named(other), SearchTo::Hand)],
    );
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Apple of Eden, Isu Relic" => s(
            &["{T}, Pay 4 life, Sacrifice Apple of Eden: Look at target opponent's hand and exile those cards face down. You may play those cards this turn, and mana of any type can be spent to cast them. Until end of turn, whenever you play a land or cast a spell this way, its owner draws a card. At the beginning of the next end step, return the exiled cards to their owner's hand. Activate only as a sorcery."],
            |d, _| {
                let n = activated(d, "", true, vec![OPPONENT], vec![gr(GrowPcEffect::AppleExileHand(0))]);
                d.activated[n].life = 4;
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
                // Its delayed triggers (game/gr_pc11.rs): 0 "its owner draws a card", 1 the return.
                on(d, When::Never, vec![], vec![gr(GrowPcEffect::AppleOwnerDraws)]);
                on(d, When::Never, vec![], vec![gr(GrowPcEffect::AppleReturn)]);
                d.gr_pc.round11 = true;
            },
        ),
        "Bender's Waterskin" => s(
            &["Untap this artifact during each other player's untap step.", "{T}: Add one mana of any color."],
            |d, _| {
                d.gr_pc.untaps_self_on_others_untap = true;
                d.mana = Some(ManaSource::of(&Color::ALL));
            },
        ),
        "Breakthrough" => s(&["Draw four cards, then choose X cards in your hand and discard the rest."], |d, _| {
            spell(d, vec![], vec![gr(GrowPcEffect::DrawFourKeepX)]);
            d.gr_pc.round11 = true;
        }),
        "Captain Howler, Sea Scourge" => s(
            &[
                "Ward—{2}, Pay 2 life.",
                "Whenever you discard one or more cards, target creature gets +2/+0 until end of turn for each card discarded this way. Whenever that creature deals combat damage to a player this turn, you draw a card.",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                d.gr_pc.ward_also_life = 2; // Gisa's mana-and-life ward
                let pump = gr(GrowPcEffect::PumpPerDiscardDrawOnHit { slot: 0, trigger: 1 });
                on(d, When::YouDiscardOneOrMore, vec![CREATURE], vec![pump]);
                on(d, When::Never, vec![], vec![draw(1)]);
            },
        ),
        "Commandeer" => s(
            &[
                "You may exile two blue cards from your hand rather than pay this spell's mana cost.",
                "Gain control of target noncreature spell. You may choose new targets for it.",
            ],
            |d, _| {
                d.gr_pc.pitch_blue = 2;
                spell(d, vec![NONCREATURE_SPELL], vec![gr(GrowPcEffect::GainControlOfSpell(0))]);
            },
        ),
        "Copy Artifact" => s(
            &["You may have this enchantment enter as a copy of any artifact on the battlefield, except it's an enchantment in addition to its other types."],
            |d, _| {
                d.enter_as_copy = true;
                d.zones.copy_artifact_only = true;
                d.gr_pc.copy_artifact_also_enchantment = true;
            },
        ),
        "Copy Enchantment" => s(&["You may have this enchantment enter as a copy of any enchantment on the battlefield."], |d, _| {
            d.enter_as_copy = true;
            d.gr_pc.copy_enchantment_only = true;
        }),
        "Defense Grid" => s(&["Each spell costs {3} more to cast except during its controller's turn."], |d, _| {
            d.gr_pc.defense_grid = true
        }),
        "Demonic Counsel" => s(
            &[
                "Search your library for a Demon card, reveal it, put it into your hand, then shuffle.",
                "Delirium — If there are four or more card types among cards in your graveyard, instead search your library for any card, put it into your hand, then shuffle.",
            ],
            |d, _| {
                spell(d, vec![], vec![gr(GrowPcEffect::DemonOrDeliriumAny)]);
                d.gr_pc.round11 = true;
            },
        ),
        "Disrupting Shoal" => s(
            &[
                "You may exile a blue card with mana value X from your hand rather than pay this spell's mana cost.",
                "Counter target spell if its mana value is X.",
            ],
            |d, _| {
                // The pitched card's mana value is X (read as it resolves, game/gr_pc11.rs).
                d.mana_ext.pitch_with_life = Some((1, 0));
                spell(d, vec![SPELL], vec![gr(GrowPcEffect::CounterIfManaValueX(0))]);
                d.gr_pc.pitch_mv_is_x = true;
            },
        ),
        "Final Fortune" | "Last Chance" | "Warrior's Oath" => s(
            &["Take an extra turn after this one. At the beginning of that turn's end step, you lose the game."],
            |d, _| {
                doomed_extra_turn(d);
                d.gr_pc.round11 = true;
            },
        ),
        "Firestorm" => s(
            &["As an additional cost to cast this spell, discard X cards.", "Firestorm deals X damage to each of X targets."],
            |d, _| {
                // X is chosen as it's cast (one `CastX` per X up to the other cards in hand); "each
                // of X targets": a slot per possible target, exactly X of them filled.
                d.gr_pc.x_is_discard_count = true;
                d.lp_pb.distinct_player_targets = true; // one "target" word (CR 115.3)
                let mut a = Ability::new(
                    vec![Filter::ANY; 12],
                    (0..12).map(|i| Effect::DamageX { to: Recipient::Target(i) }).collect(),
                );
                a.min_targets = Some(0);
                a.targets_exactly_x = true;
                d.spell = Some(a);
            },
        ),
        "Flash Photography" => s(
            &[
                "You may cast this spell as though it had flash if it targets a permanent you control.",
                "Create a token that's a copy of target permanent.",
                "Flashback {4}{U}{U}",
            ],
            |d, _| {
                d.gr_pc.flash_if_targets_yours = true;
                let copy = Effect::TokenCopyOfSlot { slot: 0, subtype: None, nonlegendary: false };
                spell(d, vec![PERMANENT], vec![copy]);
                d.flashback = ManaCost::parse("{4}{U}{U}");
            },
        ),
        "Flesh Duplicate" => s(
            &["You may have this creature enter as a copy of any creature on the battlefield, except it has vanishing 3 if that creature doesn't have vanishing."],
            |d, _| {
                d.enter_as_copy = true;
                d.gr_pc.copy_vanishing = 3; // CR 702.63a, kept by game/gr_pc11.rs
            },
        ),
        "Glint-Horn Buccaneer" => s(
            &[
                "Whenever you discard a card, this creature deals 1 damage to each opponent.",
                "{1}{R}, Discard a card: Draw a card. Activate only if this creature is attacking.",
            ],
            |d, _| {
                on(d, When::YouDiscard, vec![], vec![damage(1, Recipient::EachOpponent)]);
                let n = activated(d, "{1}{R}", false, vec![], vec![draw(1)]);
                d.activated[n].discard_cost = true;
                d.gr_pc.activate_only_attacking = Some(n as u8);
            },
        ),
        "Hidden Strings" => s(
            &["You may tap or untap target permanent, then you may tap or untap another target permanent.", "Cipher"],
            |d, _| {
                let effects = vec![
                    gr(GrowPcEffect::MayTapOrUntap(0)),
                    gr(GrowPcEffect::MayTapOrUntap(1)),
                    lane(LpPbEffect::Cipher),
                ];
                spell(d, vec![PERMANENT, PERMANENT], effects);
                // CR 702.99a: the encoded creature's "may cast a copy" ability, fired by game/lp_pb.rs.
                on(d, When::LpPbEncodedCreatureHit, vec![], vec![lane(LpPbEffect::CastCipherCopy)]);
                d.gr_pc.round11 = true;
            },
        ),
        "Imposter Mech" => s(
            &[
                "You may have this Vehicle enter as a copy of a creature an opponent controls, except it's a Vehicle artifact with crew 3 and it loses all other card types.",
                "Crew 3",
            ],
            |d, _| {
                d.enter_as_copy = true;
                d.gr_pc.copy_as_vehicle_crew = 3;
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 3;
                // The copy's crew 3: lent by this card (`Activated::copy_only`).
                d.copy_keeps_abilities = true;
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 3;
                d.activated[n].copy_only = true;
            },
        ),
        "Inti, Seneschal of the Sun" => s(
            &[
                "Whenever you attack, you may discard a card. When you do, put a +1/+1 counter on target attacking creature. It gains trample until end of turn.",
                "Whenever you discard one or more cards, exile the top card of your library. You may play that card until your next end step.",
            ],
            |d, _| {
                on(d, When::YouAttack, vec![], vec![gr(GrowPcEffect::MayDiscardReflexive { trigger: 1 })]);
                // Its reflexive trigger (CR 603.12).
                let attacking = Filter { attacking: true, ..CREATURE };
                let grow = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }];
                on(d, When::Never, vec![attacking], grow);
                on(d, When::YouDiscardOneOrMore, vec![], vec![gr(GrowPcEffect::ExileTopPlayableUntilNextEndStep)]);
            },
        ),
        "Mind into Matter" => s(
            &["Draw X cards. Then you may put a permanent card with mana value X or less from your hand onto the battlefield tapped."],
            |d, _| {
                spell(d, vec![], vec![gr(GrowPcEffect::DrawXPutPermanentTapped)]);
                d.gr_pc.round11 = true;
            },
        ),
        "Necrodominance" => s(
            &[
                "Skip your draw step.",
                "At the beginning of your end step, you may pay any amount of life. If you do, draw that many cards.",
                "Your maximum hand size is five.",
                "If a card or token would be put into your graveyard from anywhere, exile it instead.",
            ],
            |d, _| {
                d.skip_draw_step = true;
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![gr(GrowPcEffect::PayAnyLifeDraw)]);
                d.gr_pc.max_hand_size = 5;
                d.gr_pc.own_graveyard_exiled = true;
            },
        ),
        "Paradise Mantle" => s(&["Equipped creature has \"{T}: Add one mana of any color.\"", "Equip {1}"], |d, _| {
            d.gr_pc.equipped_taps_any_color = true;
            equip(d, "{1}");
        }),
        "Praetor's Grasp" => s(
            &["Search target opponent's library for a card and exile it face down. Then that player shuffles. You may play that card for as long as it remains exiled."],
            |d, _| {
                spell(d, vec![OPPONENT], vec![gr(GrowPcEffect::PraetorsGrasp(0))]);
                d.gr_pc.round11 = true;
            },
        ),
        "Redirect Lightning" => s(
            &[
                "As an additional cost to cast this spell, pay 5 life or pay {2}.",
                "Change the target of target spell or ability with a single target.",
            ],
            |d, _| {
                d.gr_pc.life_or_generic = Some((5, 2));
                let one = Filter { single_target: true, abilities: true, ..SPELL };
                spell(d, vec![one], vec![Effect::ChangeTheTarget(0)]);
            },
        ),
        "Remand" => s(
            &[
                "Counter target spell. If that spell is countered this way, put it into its owner's hand instead of into that player's graveyard.",
                "Draw a card.",
            ],
            |d, _| {
                spell(d, vec![SPELL], vec![gr(GrowPcEffect::CounterToHand(0)), draw(1)]);
                d.gr_pc.round11 = true;
            },
        ),
        "Rielle, the Everwise" => s(
            &[
                "Rielle gets +1/+0 for each instant and sorcery card in your graveyard.",
                "Whenever you discard one or more cards for the first time each turn, draw that many cards.",
            ],
            |d, _| {
                d.gr_pc.power_per_instant_sorcery = true;
                // Its trigger 0, batched by game/gr_pc11.rs on the turn's first discard.
                on(d, When::Never, vec![], vec![Effect::DrawAmount]);
                d.gr_pc.first_discard_each_turn = Some(0);
            },
        ),
        "Spider-Punk" => s(
            &["Riot", "Other Spiders you control have riot.", "Spells and abilities can't be countered.", "Damage can't be prevented."],
            |d, _| {
                d.gr_pc.riot = true;
                d.gr_pc.other_spiders_riot = true;
                d.gr_pc.nothing_countered = true;
                d.gr_pc.damage_cant_be_prevented = true;
            },
        ),
        "Subtlety" => s(
            &[
                "When this creature enters, choose up to one target creature spell or planeswalker spell. Its owner puts it on their choice of the top or bottom of their library.",
                "Evoke—Exile a blue card from your hand.",
            ],
            |d, _| {
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![SPELL], vec![gr(GrowPcEffect::TuckSpell(0))]) });
                d.gr_pc.target_creature_or_planeswalker_spell = true;
                d.mana_ext.pitch_with_life = Some((1, 0)); // a blue card, no life
                d.mana_ext.evoke = true;
                d.mana_ext.evoke_by_pitch = true;
                on(d, When::Enters, vec![], vec![Effect::SacrificeIfEvoked]);
            },
        ),
        "Sudden Substitution" => s(
            &[
                "Split second",
                "Exchange control of target noncreature spell and target creature. Then the spell's controller may choose new targets for it.",
            ],
            |d, _| {
                d.split_second = true;
                spell(d, vec![NONCREATURE_SPELL, CREATURE], vec![gr(GrowPcEffect::ExchangeSpellAndCreature)]);
                d.gr_pc.round11 = true;
            },
        ),
        "Tarnished Citadel" => s(
            &["{T}: Add {C}.", "{T}: Add one mana of any color. This land deals 3 damage to you."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::of(&Color::ALL) });
                d.pain_colored = true;
                d.gr_pc.pain_damage = 3;
            },
        ),
        "Tishana's Tidebinder" => s(
            &["When this creature enters, counter up to one target activated or triggered ability. If an ability of an artifact, creature, or planeswalker is countered this way, that permanent loses all abilities for as long as this creature remains on the battlefield."],
            |d, _| {
                let ability = Filter { abilities: true, spells: false, ..SPELL };
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![ability], vec![gr(GrowPcEffect::TidebinderCounter(0))]) });
                d.gr_pc.round11 = true;
            },
        ),
        "Volatile Stormdrake" => s(
            &[
                "Flying, hexproof from activated and triggered abilities",
                "When this creature enters, exchange control of this creature and target creature an opponent controls. If you do, you get {E}{E}{E}{E}, then sacrifice that creature unless you pay an amount of {E} equal to its mana value.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                d.gr_pc.hexproof_from_abilities = true;
                on(d, When::Enters, vec![OPP_CREATURE], vec![gr(GrowPcEffect::StormdrakeExchange(0))]);
            },
        ),
        "Brallin, Skyshark Rider" => s(
            &[
                "Partner with Shabraz, the Skyshark",
                "Whenever you discard a card, put a +1/+1 counter on Brallin and it deals 1 damage to each opponent.",
                "{R}: Target Shark gains trample until end of turn.",
            ],
            |d, _| {
                partner_with(d, &["Shabraz, the Skyshark"]);
                on(d, When::YouDiscard, vec![], vec![Effect::CountersSelf { n: 1 }, damage(1, Recipient::EachOpponent)]);
                let shark = Filter { subtype: Some("Shark"), ..CREATURE };
                activated(d, "{R}", false, vec![shark], vec![Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }]);
            },
        ),
        "Careful Study" => s(&["Draw two cards, then discard two cards."], |d, _| {
            spell(d, vec![], vec![draw(2), discard(2)])
        }),
        "Citanul Stalwart" => s(
            &["{T}, Tap an untapped artifact or creature you control: Add one mana of any color."],
            |d, _| tap_another_for_mana(d, YOUR_ARTIFACT_OR_CREATURE, Effect::AddManaAnyColor),
        ),
        "Dizzy Spell" => s(&["Target creature gets -3/-0 until end of turn.", "Transmute {1}{U}{U}"], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -3, toughness: 0 }]);
            // Transmute (CR 702.53): discard it from your hand, as a sorcery.
            let n = activated(d, "{1}{U}{U}", false, vec![], vec![search(SearchFor::ManaValue(1), SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].sorcery = true;
        }),
        "Flare of Duplication" => s(
            &[
                "You may sacrifice a nontoken red creature rather than pay this spell's mana cost.",
                "Copy target instant or sorcery spell. You may choose new targets for the copy.",
            ],
            |d, _| {
                d.mana_ext.alt_sacrifice_nontoken_color = Some(3);
                spell(d, vec![INSTANT_OR_SORCERY_SPELL], vec![Effect::CopyTargetSpell(0)]);
            },
        ),
        "Frilled Mystic" => s(&["When this creature enters, you may counter target spell."], |d, _| {
            may(d, When::Enters, vec![SPELL], vec![Effect::Counter(0)]);
        }),
        "Gene Pollinator" => s(
            &["{T}, Tap an untapped permanent you control: Add one mana of any color."],
            |d, _| tap_another_for_mana(d, PERMANENT.controlled_by(Controller::You), Effect::AddManaAnyColor),
        ),
        "Ishai, Ojutai Dragonspeaker" => s(
            &["Whenever an opponent casts a spell, put a +1/+1 counter on Ishai.", "Partner"],
            // "Partner" is deck building only (CR 702.124).
            |d, _| on(d, When::OpponentCasts, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Jaspera Sentinel" => s(
            &["{T}, Tap an untapped creature you control: Add one mana of any color."],
            |d, _| tap_another_for_mana(d, YOUR_CREATURE, Effect::AddManaAnyColor),
        ),
        "Loan Shark" => s(
            &["When this creature enters, if you've cast two or more spells this turn, draw a card.", "Plot {3}{U}"],
            |d, _| {
                conditional(d, When::Enters, Condition::CastTwoSpellsThisTurn, vec![], vec![draw(1)]);
                let n = activated(d, "{3}{U}", false, vec![], vec![]);
                d.activated[n].plot = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Magmakin Artillerist" => s(
            &[
                "Whenever you discard one or more cards, this creature deals that much damage to each opponent.",
                "Cycling {1}{R}",
                "When you cycle this card, it deals 1 damage to each opponent.",
            ],
            |d, _| {
                on(d, When::YouDiscardOneOrMore, vec![], vec![Effect::DamageEachOpponentAmount]);
                cycling(d, "{1}{R}");
                on(d, When::YouCycleThis, vec![], vec![damage(1, Recipient::EachOpponent)]);
            },
        ),
        "Marauding Mako" => s(
            &["Whenever you discard one or more cards, put that many +1/+1 counters on this creature.", "Cycling {2}"],
            |d, _| {
                on(d, When::YouDiscardOneOrMore, vec![], vec![Effect::CountersSelfAmount]);
                cycling(d, "{2}");
            },
        ),
        "Miscalculation" => s(&["Counter target spell unless its controller pays {2}.", "Cycling {2}"], |d, _| {
            spell(d, vec![SPELL], vec![Effect::CounterUnlessPays(0, 2, 2)]);
            cycling(d, "{2}");
        }),
        "Moonsnare Prototype" => s(
            &[
                "{T}, Tap an untapped artifact or creature you control: Add {C}.",
                "Channel — {4}{U}, Discard this card: The owner of target nonland permanent puts it on their choice of the top or bottom of their library.",
            ],
            |d, _| {
                tap_another_for_mana(d, YOUR_ARTIFACT_OR_CREATURE, Effect::AddColorless(1));
                // Channel (an activated ability from your hand, discarding it as a cost).
                let n = activated(d, "{4}{U}", false, vec![NONLAND_PERMANENT], vec![Effect::Tuck(0)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Multiversal Passage" => s(
            &[
                "As this land enters, choose a basic land type. Then you may pay 2 life. If you don't, it enters tapped.",
                "This land is the chosen type.",
            ],
            |d, _| {
                // It has no other land type, so "is the chosen type" is Thran Portal's "in addition".
                d.mana_ext.choose_basic_land_type = true;
                d.shock_land = true;
            },
        ),
        "Shabraz, the Skyshark" => s(
            &[
                "Partner with Brallin, Skyshark Rider",
                "Whenever you draw a card, put a +1/+1 counter on Shabraz and you gain 1 life.",
                "{W/U}: Target Human gains flying until end of turn.",
            ],
            |d, _| {
                partner_with(d, &["Brallin, Skyshark Rider"]);
                on(d, When::YouDraw, vec![], vec![Effect::CountersSelf { n: 1 }, Effect::GainLife { who: Who::You, n: 1 }]);
                let human = Filter { subtype: Some("Human"), ..CREATURE };
                activated(d, "{W/U}", false, vec![human], vec![Effect::Grant { slot: 0, keywords: Keywords::FLYING }]);
            },
        ),
        "Silas Renn, Seeker Adept" => s(
            &[
                "Whenever Silas Renn deals combat damage to a player, choose target artifact card in your graveyard. You may cast that card this turn.",
                "Partner",
            ],
            |d, _| {
                let card = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::DealsCombatDamageToPlayer, vec![card], vec![Effect::PlayableThisTurn(0)]);
            },
        ),
        "Thorn Mammoth" => s(
            &["Whenever this creature or another creature you control enters, this creature fights up to one target creature you don't control."],
            |d, _| {
                for when in [When::Enters, When::AnotherCreatureYouControlEnters] {
                    d.triggers.push(Trigger { when, ability: up_to(vec![OPP_CREATURE], vec![Effect::Fight(0)]) });
                }
            },
        ),
        "Twincast" => s(
            &["Copy target instant or sorcery spell. You may choose new targets for the copy."],
            |d, _| spell(d, vec![INSTANT_OR_SORCERY_SPELL], vec![Effect::CopyTargetSpell(0)]),
        ),
        _ => None,
    }
}

pub const PG_GROW_R11_PC_SCRIPTED: &[&str] = &[
    "Apple of Eden, Isu Relic",
    "Bender's Waterskin",
    "Brallin, Skyshark Rider",
    "Breakthrough",
    "Captain Howler, Sea Scourge",
    "Careful Study",
    "Citanul Stalwart",
    "Commandeer",
    "Copy Artifact",
    "Copy Enchantment",
    "Defense Grid",
    "Demonic Counsel",
    "Disrupting Shoal",
    "Dizzy Spell",
    "Final Fortune",
    "Firestorm",
    "Flare of Duplication",
    "Flash Photography",
    "Flesh Duplicate",
    "Frilled Mystic",
    "Gene Pollinator",
    "Glint-Horn Buccaneer",
    "Hidden Strings",
    "Imposter Mech",
    "Inti, Seneschal of the Sun",
    "Ishai, Ojutai Dragonspeaker",
    "Jaspera Sentinel",
    "Last Chance",
    "Loan Shark",
    "Magmakin Artillerist",
    "Marauding Mako",
    "Mind into Matter",
    "Miscalculation",
    "Moonsnare Prototype",
    "Multiversal Passage",
    "Necrodominance",
    "Paradise Mantle",
    "Praetor's Grasp",
    "Redirect Lightning",
    "Remand",
    "Rielle, the Everwise",
    "Shabraz, the Skyshark",
    "Silas Renn, Seeker Adept",
    "Spider-Punk",
    "Subtlety",
    "Sudden Substitution",
    "Tarnished Citadel",
    "Thorn Mammoth",
    "Tishana's Tidebinder",
    "Twincast",
    "Volatile Stormdrake",
    "Warrior's Oath",
];
