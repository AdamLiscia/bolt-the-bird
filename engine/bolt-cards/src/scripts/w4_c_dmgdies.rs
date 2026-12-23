//! Cards push 4, core lane dmgdies: triggers on dying, sacrifices, cards going to and leaving
//! graveyards, and what players do (bolt-core game/w4c_dmgdies.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_dmgdies.rs.

use super::*;
use bolt_core::game::w3c_a::{W3cACount as N, W3cAWhat as What, W3cAWho as W};
use bolt_core::game::w3c_g::W3cGEffect;
use bolt_core::{GrowPcEffect, GrowPdEffect, LpBEffect, LpNEffect, MpPcRole, T8Effect, W3cFEffect};
use bolt_core::{W3cEAfter, W3cECards, W3cEEffect, W3cEMv, W3cEPool, W3cEThen};
use bolt_core::{W3cHCount as Count, W3cHEffect as Op, W3cHSet};
use bolt_core::{
    W4cDdEffect as Do, W4cDdStatic, W4cDdWas as Was, W4cDdWhen, W4cDdWho as Of, W4cDdWhose as Whose,
};

const THAT_CREATURE: Filter = Filter {
    triggering: true,
    ..CREATURE
};
const OTHER_CREATURE: Filter = Filter {
    other: true,
    ..CREATURE
};
const YOUR_TOKENS: Filter = Filter {
    tokens_only: true,
    ..YOUR_CREATURE
};
const OTHER_ARTIFACT_CREATURE: Filter = Filter {
    other: true,
    artifact_cards: true,
    ..YOUR_CREATURE
};
const YOUR_PHOENIX: Filter = Filter {
    subtype: Some("Phoenix"),
    any_permanent: true,
    controller: Controller::You,
    ..CREATURE
};
const YOUR_DESERTS: Filter = Filter {
    subtype: Some("Desert"),
    any_permanent: true,
    controller: Controller::You,
    ..CREATURE
};
const GROW: Effect = Effect::CountersSelf { n: 1 };
const EXPERIENCE: Effect = Effect::GrowPd(GrowPdEffect::ExperienceCounter);

const fn dd(e: Do) -> Effect {
    Effect::LaneW4cDd(e)
}

const fn h(e: Op) -> Effect {
    Effect::LaneW3cH(e)
}

const fn w(when: W4cDdWhen) -> When {
    When::LaneW4cDd(when)
}

const fn dies(who: Of, whose: Whose, was: &'static [Was]) -> When {
    w(W4cDdWhen::Dies { who, whose, was })
}

/// "Whenever you sacrifice another ...".
const fn sacrifice(was: &'static [Was]) -> When {
    w(W4cDdWhen::YouSacrificeAnother {
        was,
        your_turn: false,
    })
}

fn token(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

fn cost(s: &str) -> ManaCost {
    ManaCost::parse(s).expect("cost")
}

/// "Blitz {cost}" (CR 702.152), as Jaxis's (pg_c).
fn blitz(d: &mut CardDef, mana: &str) {
    let dies_draw = d.triggers.len(); // the "when this creature dies, draw a card" it gains
    on(d, When::Never, vec![], vec![draw(1)]);
    d.alt_cost = Some((cost(mana), 0));
    d.blitz = Some(dies_draw);
}

/// "{5}{B}: Return this card from your graveyard to the battlefield tapped."
fn returns_tapped(d: &mut CardDef, mana: &str) {
    let n = activated(d, mana, false, vec![], vec![Effect::ReturnSelfTapped]);
    d.activated[n].from_graveyard = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- a permanent dies, as it last was ----
        "Gunner Conscript" => s(
            &[
                "This creature gets +1/+1 for each Aura and Equipment attached to it.",
                "When this creature dies, if it was enchanted, create a Junk token.",
                "When this creature dies, if it was equipped, create a Junk token.",
            ],
            |d, t| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let own = d.statics.last_mut().expect("just added");
                let worn = N::AttachedToSource(What::sub(&["Aura", "Equipment"]));
                (own.power, own.toughness, own.scale) = (1, 1, Some(worn.scale()));
                let junk = t.grown("junk");
                on(d, dies(Of::This, Whose::Anyone, &[Was::Enchanted]), vec![], vec![token(junk, 1)]);
                on(d, dies(Of::This, Whose::Anyone, &[Was::Equipped]), vec![], vec![token(junk, 1)]);
            },
        ),
        "Thijarian Witness" => s(
            &["Bear Witness — Whenever another creature dies, if it was attacking or blocking alone, exile it and investigate."],
            |d, t| {
                let alone = dies(Of::Another, Whose::Anyone, &[Was::Creature, Was::CombatAlone]);
                on(d, alone, vec![], vec![dd(Do::ExileIt), Effect::Investigate { def: t.clue, n: 1 }]);
            },
        ),
        "Massacre Girl, Known Killer" => s(
            &[
                "Creatures you control have wither.",
                "Whenever a creature an opponent controls dies, if its toughness was less than 1, draw a card.",
            ],
            |d, _| {
                d.lp_pb.w4c_dd = Some(W4cDdStatic::YourCreaturesHaveWither);
                let shrunk = &[Was::Creature, Was::ToughnessLessThan(1)];
                on(d, dies(Of::Any, Whose::Opponent, shrunk), vec![], vec![draw(1)]);
            },
        ),
        "Azlask, the Swelling Scourge" => s(
            &[
                "Whenever Azlask or another colorless creature you control dies, you get an experience counter.",
                "{W}{U}{B}{R}{G}: Creatures you control get +X/+X until end of turn, where X is the number of experience counters you have. Scions and Spawns you control gain indestructible and annihilator 1 until end of turn.",
            ],
            |d, _| {
                d.mp_pc.role = MpPcRole::ThatPlayer; // annihilator's defending player
                let colorless = &[Was::Creature, Was::Colorless];
                on(d, dies(Of::ThisOrAnother, Whose::You, colorless), vec![], vec![EXPERIENCE]);
                // Annihilator 1, for the creatures below.
                on(d, When::Never, vec![], vec![Effect::SacrificePermanents { who: Who::EachOpponent, n: 1 }]);
                const PUMP: Effect = h(Op::PumpEach {
                    set: W3cHSet::Filter(&YOUR_CREATURE),
                    power: 1,
                    toughness: 1,
                    keywords: Keywords::NONE,
                });
                let pump = h(Op::With { count: Count::Experience, e: &PUMP });
                let gain = dd(Do::SubtypesGain {
                    subtypes: &["Scion", "Spawn"],
                    keywords: Keywords::INDESTRUCTIBLE,
                    attack: 1,
                });
                activated(d, "{W}{U}{B}{R}{G}", false, vec![], vec![pump, gain]);
            },
        ),
        "Kothophed, Soul Hoarder" => s(
            &["Whenever a permanent owned by another player is put into a graveyard from the battlefield, you draw a card and you lose 1 life."],
            |d, _| {
                let theirs = dies(Of::Any, Whose::Anyone, &[Was::OwnedByAnotherPlayer]);
                on(d, theirs, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
            },
        ),
        "Caldaia Guardian" => s(
            &[
                "Whenever this creature or another creature you control with mana value 4 or greater dies, create two 1/1 green and white Citizen creature tokens.",
                "Blitz {2}{G}",
            ],
            |d, t| {
                let big = &[Was::Creature, Was::ManaValueAtLeast(4)];
                on(d, dies(Of::ThisOrAnother, Whose::You, big), vec![], vec![token(t.citizen, 2)]);
                blitz(d, "{2}{G}");
            },
        ),
        "Cryptic Pursuit" => s(
            &[
                "Whenever you cast an instant or sorcery spell from your hand, manifest the top card of your library.",
                "Whenever a face-down creature you control dies, exile it if it's an instant or sorcery card. You may cast that card until the end of your next turn.",
            ],
            |d, _| {
                on(d, When::YouCastInstantOrSorceryFromHand, vec![], vec![dd(Do::ManifestTop)]);
                let hidden = dies(Of::Any, Whose::You, &[Was::Creature, Was::FaceDown]);
                on(d, hidden, vec![], vec![dd(Do::ExileItIfInstantOrSorceryMayCast)]);
            },
        ),
        "Wave of Rats" => s(
            &[
                "When this creature dies, if it dealt combat damage to a player this turn, return it to the battlefield under its owner's control.",
                "Blitz {4}{B}",
            ],
            |d, _| {
                let hit = dies(Of::This, Whose::Anyone, &[Was::HitAPlayerThisTurn]);
                on(d, hit, vec![], vec![dd(Do::ReturnSource)]);
                blitz(d, "{4}{B}");
            },
        ),
        "Death Tyrant" => s(
            &[
                "Negative Energy Cone — Whenever an attacking creature you control or a blocking creature an opponent controls dies, create a 2/2 black Zombie creature token.",
                "{5}{B}: Return this card from your graveyard to the battlefield tapped.",
            ],
            |d, t| {
                let fighter = &[Was::Creature, Was::YourAttackerOrTheirBlocker];
                on(d, dies(Of::Any, Whose::Anyone, fighter), vec![], vec![token(t.zombie, 1)]);
                returns_tapped(d, "{5}{B}");
            },
        ),
        // ---- cards put into a graveyard ----
        "Welcome the Dead" => s(
            &[
                "Draw two cards, then discard a card and you lose 2 life. Create X tapped 2/2 black Zombie Druid creature tokens, where X is the number of cards that were put into your graveyard from your hand or library this turn.",
                "Flashback {5}{B}",
            ],
            |d, t| {
                let druids = dd(Do::TappedTokensPerCardFromHandOrLibrary(t.zombie_druid));
                let lose = Effect::LoseLife { who: Who::You, n: 2 };
                spell(d, vec![], vec![draw(2), discard(1), lose, druids]);
                d.flashback = ManaCost::parse("{5}{B}");
            },
        ),
        "Fraying Sanity" => s(
            &[
                "Enchant player",
                "At the beginning of each end step, enchanted player mills X cards, where X is the number of cards put into their graveyard from anywhere this turn.",
            ],
            |d, _| {
                d.aura = true;
                spell(d, vec![Filter::PLAYER], vec![]);
                let mill = dd(Do::ThatPlayerMillsPerGraveyardCard);
                on(d, w(W4cDdWhen::EachEndStepEnchantedPlayer), vec![], vec![mill]);
            },
        ),
        "Infesting Radroach" => s(
            &[
                "This creature can't block.",
                "Whenever this creature deals combat damage to a player, they get that many rad counters.",
                "Whenever an opponent mills a nonland card, if this creature is in your graveyard, you may return it to your hand.",
            ],
            |d, _| {
                d.cant_block = true;
                // Trigger 0, the rad counters' own (as Vexing Radgull's, w3_c_h).
                on(d, When::Never, vec![], vec![Effect::LaneT8(T8Effect::RadMill)]);
                const RAD: Effect = Effect::LaneLpN(LpNEffect::GetRad {
                    who: Who::DefendingPlayer,
                    each_player: false,
                    n: 1,
                    trigger: 0,
                });
                let that_many = h(Op::With { count: Count::EventAmount, e: &RAD });
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![that_many]);
                let milled = w(W4cDdWhen::InGraveyardOpponentMillsNonland);
                may(d, milled, vec![], vec![dd(Do::SourceToHand)]);
            },
        ),
        "Centaur Vinecrasher" => s(
            &[
                "This creature enters with a number of +1/+1 counters on it equal to the number of land cards in all graveyards.",
                "Whenever a land card is put into a graveyard from anywhere, you may pay {G}{G}. If you do, return this card from your graveyard to your hand.",
            ],
            |d, _| {
                d.subsystems.w3c_a.enters_counters = Some(N::Cards(W::Everyone, What::LAND));
                let land = w(W4cDdWhen::InGraveyardLandCardToAGraveyard);
                on(d, land, vec![], vec![Effect::MayPay(cost("{G}{G}")), dd(Do::SourceToHand)]);
            },
        ),
        "Polluted Cistern // Dim Oubliette" => s(
            &[
                "Whenever one or more cards are put into your graveyard from your library, each opponent loses 1 life for each card type among those cards.",
                "Split: When you unlock this door, mill three cards, then return a creature card from your graveyard to the battlefield.",
            ],
            |d, _| {
                // A Room (CR 709.5): the lane's triggers are the left door's.
                d.zones.room = true;
                omen(d, Ability::new(vec![], vec![]));
                let milled = w(W4cDdWhen::CardsMilledToYourGraveyard);
                on(d, milled, vec![], vec![dd(Do::EachOpponentLosesAmount)]);
                let back = Effect::LaneW3cF(W3cFEffect::ReturnACreatureCard);
                let mill = Effect::Mill { who: Who::You, n: 3 };
                on(d, When::UnlockThisDoor(1), vec![], vec![mill, back]);
            },
        ),
        "Undead Alchemist" => s(
            &[
                "If a Zombie you control would deal combat damage to a player, instead that player mills that many cards.",
                "Whenever a creature card is put into an opponent's graveyard from their library, exile that card and create a 2/2 black Zombie creature token.",
            ],
            |d, t| {
                d.lp_pb.w4c_dd = Some(W4cDdStatic::YourZombiesMillInstead);
                let milled = w(W4cDdWhen::CreatureCardToOpponentsGraveyard { from_library: true });
                on(d, milled, vec![], vec![dd(Do::ExileIt), token(t.zombie, 1)]);
            },
        ),
        "Lorcan, Warlock Collector" => s(
            &[
                "Whenever a creature card is put into an opponent's graveyard from anywhere, you may pay life equal to its mana value. If you do, put it onto the battlefield under your control. It's a Warlock in addition to its other types.",
                "If a Warlock you control would die, exile it instead.",
            ],
            |d, _| {
                d.lp_pb.w4c_dd = Some(W4cDdStatic::YourWarlocksExiledInstead);
                let any = w(W4cDdWhen::CreatureCardToOpponentsGraveyard { from_library: false });
                on(d, any, vec![], vec![dd(Do::MayPayLifePutIt(&["Warlock"]))]);
            },
        ),
        // ---- what players do ----
        "Astrologian's Planisphere" => s(
            &[
                "Job select",
                "Equipped creature is a Wizard in addition to its other types and has \"Whenever you cast a noncreature spell and whenever you draw your third card each turn, put a +1/+1 counter on this creature.\"",
                "Diana — Equip {2}",
            ],
            |d, t| {
                // Job select, as Black Mage's Rod's (pg_lp_b).
                on(d, When::Enters, vec![], vec![Effect::LaneLpB(LpBEffect::CreateTokenAttachSource(t.hero))]);
                d.lp_b.equipped_subtype = Some("Wizard");
                for when in [W4cDdWhen::EquippedYouCastNoncreature, W4cDdWhen::EquippedYouDrawThird] {
                    on(d, w(when), vec![], vec![dd(Do::CounterOnSource)]);
                }
                equip(d, "{2}");
            },
        ),
        "Akim, the Soaring Wind" => s(
            &[
                "Whenever you create one or more tokens for the first time each turn, create a 1/1 white Bird creature token with flying.",
                "{3}{U}{R}{W}: Creature tokens you control gain double strike until end of turn.",
            ],
            |d, t| {
                on(d, w(W4cDdWhen::FirstTokensEachTurn), vec![], vec![token(t.bird, 1)]);
                let strike = h(Op::PumpEach {
                    set: W3cHSet::Filter(&YOUR_TOKENS),
                    power: 0,
                    toughness: 0,
                    keywords: Keywords::DOUBLE_STRIKE,
                });
                activated(d, "{3}{U}{R}{W}", false, vec![], vec![strike]);
            },
        ),
        "Avalanche of Sector 7" => s(
            &[
                "Avalanche of Sector 7's power is equal to the number of artifacts your opponents control.",
                "Whenever an opponent activates an ability of an artifact they control, Avalanche of Sector 7 deals 1 damage to that player.",
            ],
            |d, _| {
                d.subsystems.w3c_a.cda = Some((Some(N::Permanents(W::Opponents, What::ARTIFACT)), None));
                on(d, w(W4cDdWhen::OpponentActivatesArtifact), vec![], vec![dd(Do::DamageThatPlayer(1))]);
            },
        ),
        "Mila, Crafty Companion" => s(
            &[
                "Whenever an opponent attacks one or more planeswalkers you control, put a loyalty counter on each planeswalker you control.",
                "Whenever a permanent you control becomes the target of a spell or ability an opponent controls, you may draw a card.",
                "Back: +1: You may discard a card. If you do, draw a card. If a creature card was discarded this way, draw two cards instead.",
                "Back: −2: Return target creature card from your graveyard to the battlefield. It gains haste. Exile it at the beginning of your next upkeep.",
                "Back: −7: You get an emblem with \"Whenever a creature you control enters, it deals damage equal to its power to any target.\"",
            ],
            |d, _| {
                d.modal_back = true;
                let loyal = Effect::GrowPc(GrowPcEffect::LoyaltyEachPlaneswalkerYouControl);
                on(d, w(W4cDdWhen::OpponentAttacksYourPlaneswalkers), vec![], vec![loyal]);
                may(d, w(W4cDdWhen::YourPermanentTargetedByOpponent), vec![], vec![draw(1)]);
                // Trigger 2, the emblem's: on the front face, where it's found whichever face is up.
                let shot = Effect::DamageEqualSlotPower { from: 0, to: 1 };
                on(d, When::Never, vec![THAT_CREATURE, Filter::ANY], vec![shot]);
                let b = d.back.as_mut().expect("Lukka, Wayward Bonder");
                loyalty(b, 1, Ability::new(vec![], vec![dd(Do::MayDiscardDrawTwoIfCreature)]));
                let back = dd(Do::ReanimateHasteExileAtYourNextUpkeep(0));
                loyalty(b, -2, Ability::new(vec![graveyard_cards(true, Controller::You)], vec![back]));
                let emblem = EmblemKind::Triggered { when: When::AnotherCreatureYouControlEnters, trigger: 2 };
                loyalty(b, -7, Ability::new(vec![], vec![Effect::Emblem(emblem)]));
            },
        ),
        // ---- whenever you sacrifice another ----
        "Prowling Geistcatcher" => s(
            &[
                "Whenever you sacrifice another creature, exile it. If that creature was a token, put a +1/+1 counter on this creature.",
                "When this creature leaves the battlefield, return each card exiled with it to the battlefield under your control.",
            ],
            |d, _| {
                let effects = vec![dd(Do::ExileItWithSource), dd(Do::CounterOnSourceIfItWasAToken)];
                on(d, sacrifice(&[Was::Creature]), vec![], effects);
                on(d, w(W4cDdWhen::ThisLeaves), vec![], vec![dd(Do::ReturnExiledWithSource)]);
            },
        ),
        "Szarel, Genesis Shepherd" => s(
            &[
                "You may play lands from your graveyard.",
                "Whenever you sacrifice another nontoken permanent during your turn, put a number of +1/+1 counters equal to Szarel's power on up to one other target creature.",
            ],
            |d, _| {
                d.lands_from_graveyard = true;
                let when = w(W4cDdWhen::YouSacrificeAnother { was: &[Was::Nontoken], your_turn: true });
                let ability = up_to(vec![OTHER_CREATURE], vec![dd(Do::CountersEqualToSourcePower(0))]);
                d.triggers.push(Trigger { when, ability });
            },
        ),
        "Desert Warfare" => s(
            &[
                "Whenever you sacrifice a Desert and whenever a Desert card is put into your graveyard from your hand or library, put that card onto the battlefield under your control at the beginning of your next end step.",
                "At the beginning of combat on your turn, if you control five or more Deserts, create that many 1/1 red, green, and white Sand Warrior creature tokens. They gain haste.",
            ],
            |d, t| {
                let later = || vec![dd(Do::PutItAtYourNextEndStep)];
                on(d, sacrifice(&[Was::Subtype("Desert")]), vec![], later());
                let card = w(W4cDdWhen::SubtypeCardToYourGraveyardFromHandOrLibrary("Desert"));
                on(d, card, vec![], later());
                let five = Condition::W3cHAtLeast(Count::Size(W3cHSet::Filter(&YOUR_DESERTS)), 5);
                let warriors = dd(Do::TokensPerSubtypeHaste {
                    subtype: "Desert",
                    at_least: 5,
                    def: t.grown("sand_warrior_1_1_red_green_white"),
                });
                conditional(d, When::BeginCombatYourTurn, five, vec![], vec![warriors]);
            },
        ),
        "Bag of Devouring" => s(
            &[
                "Whenever you sacrifice another nontoken artifact or creature, exile it.",
                "{2}, {T}, Sacrifice another artifact or creature: Draw a card.",
                "{3}, {T}, Sacrifice this artifact: Roll a d10. Return up to X cards from among cards exiled with this artifact to their owners' hands, where X is the result.",
            ],
            |d, _| {
                let food = sacrifice(&[Was::Nontoken, Was::ArtifactOrCreature]);
                on(d, food, vec![], vec![dd(Do::ExileItWithSource)]);
                let n = activated(d, "{2}", true, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_artifact_or_creature = true;
                d.activated[n].sacrifice_another = true;
                const BACK: &[Effect] = &[dd(Do::ReturnUpToAmountExiledWithSource)];
                let roll = Effect::LaneW3cG(W3cGEffect::Roll { n: 1, sides: 10, then: BACK });
                let n = activated(d, "{3}", true, vec![], vec![roll]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // ---- one or more cards leave your graveyard ----
        "Cyan, Vengeful Samurai" => s(
            &[
                "This spell costs {1} less to cast for each creature card in your graveyard.",
                "Whenever one or more creature cards leave your graveyard, put a +1/+1 counter on Cyan.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::PerCreatureCardInYourGraveyard);
                on(d, w(W4cDdWhen::CreatureCardsLeaveYourGraveyard), vec![], vec![GROW]);
            },
        ),
        "Imotekh the Stormlord" => s(
            &[
                "Phaeron — Whenever one or more artifact cards leave your graveyard, create two 2/2 black Necron Warrior artifact creature tokens.",
                "Grand Strategist — At the beginning of combat on your turn, another target artifact creature you control gets +2/+2 and gains menace until end of turn.",
            ],
            |d, t| {
                let left = w(W4cDdWhen::ArtifactCardsLeaveYourGraveyard);
                on(d, left, vec![], vec![token(t.necron_warrior, 2)]);
                let effects = vec![
                    Effect::Pump { slot: 0, power: 2, toughness: 2 },
                    Effect::Grant { slot: 0, keywords: Keywords::MENACE },
                ];
                on(d, When::BeginCombatYourTurn, vec![OTHER_ARTIFACT_CREATURE], effects);
            },
        ),
        "Syrix, Carrier of the Flame" => s(
            &[
                "At the beginning of each end step, if a creature card left your graveyard this turn, target Phoenix you control deals damage equal to its power to any target.",
                "Whenever another Phoenix you control dies, you may cast this card from your graveyard.",
            ],
            |d, _| {
                let left = w(W4cDdWhen::EachEndStepIfCreatureCardLeftYourGraveyard);
                let shot = Effect::DamageEqualSlotPower { from: 0, to: 1 };
                on(d, left, vec![YOUR_PHOENIX, Filter::ANY], vec![shot]);
                let cast = Effect::LaneW3cE(W3cEEffect::CastNow {
                    pool: W3cEPool::Source,
                    cards: W3cECards::Any,
                    mv: W3cEMv::Any,
                    one: true,
                    free: false,
                    any_type: false,
                    after: W3cEAfter::default(),
                    rest_to_bottom: false,
                    then: W3cEThen::default(),
                });
                on(d, w(W4cDdWhen::InGraveyardYourSubtypeDies("Phoenix")), vec![], vec![cast]);
            },
        ),
        // ---- lane last7 (tests/w4_c_last7.rs) ----
        "Skeleton Crew" => s(
            &[
                "Each other creature you control that's a Skeleton or Pirate gets +1/+1.",
                "Whenever one or more creature cards leave your graveyard, create a 2/2 black Skeleton Pirate creature token.",
                "{5}{B}: Return this card from your graveyard to the battlefield tapped.",
            ],
            |d, t| {
                static_on(d, Scope::W4cLast7OtherYourSubtypesAny(&["Skeleton", "Pirate"]), false, Keywords::NONE);
                let lord = d.statics.last_mut().expect("just added");
                (lord.power, lord.toughness) = (1, 1);
                let pirate = Effect::CreateToken { who: Who::You, def: t.grown("skeleton_pirate_2_2_black"), n: 1 };
                on(d, w(W4cDdWhen::CreatureCardsLeaveYourGraveyard), vec![], vec![pirate]);
                let n = activated(d, "{5}{B}", false, vec![], vec![Effect::ReturnSelfTapped]);
                d.activated[n].from_graveyard = true;
            },
        ),
        _ => None,
    }
}

pub const W4_C_DMGDIES_SCRIPTED: &[&str] = &[
    "Gunner Conscript",
    "Thijarian Witness",
    "Massacre Girl, Known Killer",
    "Azlask, the Swelling Scourge",
    "Kothophed, Soul Hoarder",
    "Caldaia Guardian",
    "Cryptic Pursuit",
    "Wave of Rats",
    "Death Tyrant",
    "Welcome the Dead",
    "Fraying Sanity",
    "Infesting Radroach",
    "Centaur Vinecrasher",
    "Polluted Cistern // Dim Oubliette",
    "Undead Alchemist",
    "Lorcan, Warlock Collector",
    "Astrologian's Planisphere",
    "Akim, the Soaring Wind",
    "Avalanche of Sector 7",
    "Mila, Crafty Companion",
    "Prowling Geistcatcher",
    "Szarel, Genesis Shepherd",
    "Desert Warfare",
    "Bag of Devouring",
    "Cyan, Vengeful Samurai",
    "Imotekh the Stormlord",
    "Syrix, Carrier of the Flame",
    "Skeleton Crew",
];
