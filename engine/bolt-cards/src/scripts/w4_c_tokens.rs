//! Cards push 4, lane tokens: cards that were waiting for a token (`grown_token_def`, the keys under
//! "Cards push 4, lane tokens"). Card-only: no engine-core changes. Tests: tests/w4_c_tokens.rs.
use super::*;
use bolt_core::effect::{W3cObjs, W3cRider, W3cTokens, W4cC2Effect};
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAOn, W3cATo, W3cAWhat, W3cAWho};
use bolt_core::game::w3c_c::w3c_only_creature_type;
use bolt_core::game::w3c_g::{W3cGEffect, W3cGWhen};
use bolt_core::game::w4c_dmgtrig::{DmgTrig, DmgWho};
use bolt_core::{LpJEffect, LpPbEffect, MpPaEffect, W3cFEffect, W3cHEffect, W3cHSet};
use bolt_core::{W3cBCond, W3cBEffect, W3cHCount, W3cHFrom, W3cHKinds};

fn one(def: usize) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n: 1,
    }
}

/// "This creature deals `n` damage to itself", if it's still there.
fn damage_itself(n: i32) -> Effect {
    let to = W3cATo::Objects(W3cAOn::Source);
    W3cAEffect::Run(W3cACount::Fixed(n), W3cADo::Damage(to)).effect()
}

/// "Amass Goblins `n`" (CR 701.47a).
fn amass_goblins(t: &Tokens, n: u8) -> Effect {
    Effect::Amass {
        subtype: "Goblin",
        n,
        def: t.grown("goblin_army"),
    }
}

/// "Return up to three target land cards from your graveyard to the battlefield tapped. Create that
/// many [def] tokens.": `n` of them known to be legal so far, the slots from `slot` on still to look at.
/// The count is taken before the cards move, and the tokens are created all at once.
fn return_lands_then_tokens(def: usize, slot: u8, n: u8) -> Vec<Effect> {
    if slot == 3 {
        let mut all: Vec<Effect> = (0..3).map(Effect::ReturnTapped).collect();
        if n > 0 {
            all.push(Effect::CreateToken {
                who: Who::You,
                def,
                n,
            });
        }
        return all;
    }
    let rest =
        |n| -> &'static [Effect] { Box::leak(return_lands_then_tokens(def, slot + 1, n).into_boxed_slice()) };
    vec![Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(W3cBCond::SlotIsLand(slot))),
        then: rest(n + 1),
        otherwise: rest(n),
    })]
}

/// "Squad {cost}" (CR 702.157), as w3_c_f's.
fn squad(d: &mut CardDef, cost: &str) {
    d.mana_ext.multikicker = ManaCost::parse(cost);
    d.mana_ext.w3c_f.squad = true;
    let copies = Effect::LaneW3cF(W3cFEffect::SquadCopies);
    on(d, When::W3cFSquadEnters, vec![], vec![copies]);
}

/// "Except it's a legendary Alien named Prisoner Zero."
fn prisoner_zero(d: &mut CardDef) {
    d.name = "Prisoner Zero".to_string();
    d.types.legendary = true;
    w3c_only_creature_type(d, "Alien");
}

/// "Land card from your graveyard".
const YOUR_LAND_CARD: Filter = Filter {
    land_cards: true,
    ..graveyard_cards(false, Controller::You)
};

const ATTACKER: Filter = Filter {
    attacking: true,
    ..CREATURE
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The attach as Iron Hills Stalwart's, the equipped creatures as Firion's.
        "Blacksmith's Talent" => s(
            &[
                "When this Class enters, create a colorless Equipment artifact token named Sword with \"Equipped creature gets +1/+1\" and equip {2}.",
                "{2}{R}: Level 2",
                "At the beginning of combat on your turn, attach target Equipment you control to up to one target creature you control.",
                "{3}{R}: Level 3",
                "During your turn, equipped creatures you control have double strike and haste.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![one(t.grown("sword"))]);
                for (level, cost) in [(2, "{2}{R}"), (3, "{3}{R}")] {
                    let n = activated(d, cost, false, vec![], vec![Effect::ClassLevelUp(level)]);
                    d.activated[n].sorcery = true;
                    d.activated[n].level_up_to = level;
                }
                let equipment = Filter { subtype: Some("Equipment"), ..ARTIFACT.controlled_by(Controller::You) };
                let attach = Effect::LaneLpS(bolt_core::LpSEffect::AttachSlotTo { what: 0, to: 1 });
                let mut a = Ability::new(vec![equipment, YOUR_CREATURE], vec![attach]);
                a.min_targets = Some(1);
                a.condition = Some(Condition::ClassLevelAtLeast(2));
                d.triggers.push(Trigger { when: When::BeginCombatYourTurn, ability: a });
                static_on(d, Scope::LpFYourEquippedCreatures, true, Keywords::DOUBLE_STRIKE.with(Keywords::HASTE));
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::ClassLevelAtLeast(3));
            },
        ),
        "Spawning Kraken" => s(
            &["Whenever a Kraken, Leviathan, Octopus, or Serpent you control deals combat damage to a player, create a 9/9 blue Kraken creature token."],
            |d, t| {
                let when = When::YourCreatureOfSubtypesDealsCombatDamageToPlayer(&["Kraken", "Leviathan", "Octopus", "Serpent"]);
                on(d, when, vec![], vec![one(t.grown("kraken_9_9_blue"))]);
            },
        ),
        "Emperor Mihail II" => s(
            &[
                "You may look at the top card of your library any time.",
                "You may cast Merfolk spells from the top of your library.",
                "Whenever you cast a Merfolk spell, you may pay {1}. If you do, create a 1/1 blue Merfolk creature token.",
            ],
            |d, t| {
                d.top_spells_subtype = Some("Merfolk"); // looking at the top card is information only
                let pay = Effect::MayPay(ManaCost::parse("{1}").expect("cost"));
                on(d, When::YouCastSubtype("Merfolk"), vec![], vec![pay, one(t.grown("merfolk_1_1_blue"))]);
            },
        ),
        "Crescent Island Temple" => s(
            &[
                "When Crescent Island Temple enters, for each Shrine you control, create a 1/1 red Monk creature token with prowess.",
                "Whenever another Shrine you control enters, create a 1/1 red Monk creature token with prowess.",
            ],
            |d, t| {
                let def = t.grown("monk_1_1_red_prowess");
                let each = Effect::LaneLpPb(LpPbEffect::CreateTokensPerSubtype { def, sub: "Shrine" });
                on(d, When::Enters, vec![], vec![each]);
                on(d, When::AnotherYouControlEntersWithAnySubtype(&["Shrine"]), vec![], vec![one(def)]);
            },
        ),
        "Draconautics Engineer" => s(
            &[
                "Exhaust — {R}: Other creatures you control gain haste until end of turn. Put a +1/+1 counter on this creature.",
                "Exhaust — {3}{R}: Create a 4/4 red Dinosaur Dragon creature token with flying.",
            ],
            |d, t| {
                let haste = Effect::PumpOthersAndGrant { power: 0, toughness: 0, keywords: Keywords::HASTE };
                let n = activated(d, "{R}", false, vec![], vec![haste, Effect::CountersSelf { n: 1 }]);
                d.activated[n].exhaust = true;
                let dragon = one(t.grown("dinosaur_dragon_4_4_red_flying"));
                let n = activated(d, "{3}{R}", false, vec![], vec![dragon]);
                d.activated[n].exhaust = true;
            },
        ),
        "Robotics Mastery" => s(
            &[
                "Enchant creature",
                "When this Aura enters, create two 1/1 colorless Robot artifact creature tokens with flying.",
                "Enchanted creature gets +2/+2.",
            ],
            |d, t| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                let robots = Effect::CreateToken { who: Who::You, def: t.grown("robot_1_1_artifact_flying"), n: 2 };
                on(d, When::Enters, vec![], vec![robots]);
                attached(d, false, 2, 2, Keywords::NONE);
            },
        ),
        // Grasp of Fate's exile, one optional slot per player (you too).
        "Battle at the Helvault" => s(
            &[
                "I, II — For each player, exile up to one target non-Saga, nonland permanent that player controls until this Saga leaves the battlefield.",
                "III — Create Avacyn, a legendary 8/8 white Angel creature token with flying, vigilance, and indestructible.",
            ],
            |d, t| {
                let theirs = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    nonland_permanents: true,
                    not_subtype: Some("Saga"),
                    ..Filter::ANY
                };
                for n in [1, 2] {
                    let targets = per_player(theirs, bolt_core::LpPdSlot::EachUpTo);
                    chapter(d, n, up_to(targets, per_slot(theirs, Effect::ExileUntilSourceLeaves)));
                }
                chapter(d, 3, Ability::new(vec![], vec![one(t.grown("avacyn"))]));
            },
        ),
        // The trigger is Surge Conductor's. This card isn't an artifact, so "another" is every one.
        "Weapons Manufacturing" => s(
            &["Whenever a nontoken artifact you control enters, create a colorless artifact token named Munitions with \"When this token leaves the battlefield, it deals 2 damage to any target.\""],
            |d, t| {
                d.lp_pb.on_nontoken_artifact = true;
                on(d, When::LpPbAnotherNontokenArtifactEnters, vec![], vec![one(t.grown("munitions"))]);
            },
        ),
        // Squirrel Nest's granted ability.
        "Spawning Grounds" => s(
            &["Enchant land", "Enchanted land has \"{T}: Create a 5/5 green Beast creature token with trample.\""],
            |d, t| {
                d.aura = true;
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                d.spell = Some(Ability::new(vec![land], vec![]));
                let n = activated(d, "", false, vec![], vec![one(t.grown("beast_5_5_green_trample"))]);
                d.activated[n].granted_to_attached = true;
                d.activated[n].tap_attached = true;
            },
        ),
        // Sire of the Storm's two triggers: no card is both a Spirit and Arcane.
        "Oyobi, Who Split the Heavens" => s(
            &["Whenever you cast a Spirit or Arcane spell, create a 3/3 white Spirit creature token with flying."],
            |d, t| {
                for sub in ["Spirit", "Arcane"] {
                    on(d, When::YouCastSubtype(sub), vec![], vec![one(t.grown("spirit_3_3_white_flying"))]);
                }
            },
        ),
        "Voice of Resurgence" => s(
            &["Whenever an opponent casts a spell during your turn and when this creature dies, create a green and white Elemental creature token with \"This token's power and toughness are each equal to the number of creatures you control.\""],
            |d, t| {
                let def = t.grown("elemental_green_white_your_creatures");
                conditional(d, When::OpponentCasts, Condition::YourTurn, vec![], vec![one(def)]);
                on(d, When::Dies, vec![], vec![one(def)]);
            },
        ),
        "Gwaihir, Greatest of the Eagles" => s(
            &[
                "Whenever Gwaihir attacks, target attacking creature gains flying until end of turn.",
                "At the beginning of each end step, if you gained 3 or more life this turn, create a 3/3 white Bird creature token with flying and \"Whenever this token attacks, target attacking creature gains flying until end of turn.\"",
            ],
            |d, t| {
                let fly = Effect::Grant { slot: 0, keywords: Keywords::FLYING };
                on(d, When::Attacks, vec![ATTACKER], vec![fly]);
                let gained = Condition::LpALifeGainedThisTurnAtLeast(3);
                let bird = one(t.grown("bird_3_3_white_flying_attack"));
                conditional(d, When::EndStep { your_turn_only: false }, gained, vec![], vec![bird]);
            },
        ),
        "Triskelavus" => s(
            &[
                "This creature enters with three +1/+1 counters on it.",
                "{1}, Remove a +1/+1 counter from this creature: Create a 1/1 colorless Triskelavite artifact creature token with flying. It has \"Sacrifice this token: This token deals 1 damage to any target.\"",
            ],
            |d, t| {
                d.enters_counters = Some((3, Condition::Always));
                let make = one(t.grown("triskelavite_1_1_artifact_flying"));
                let n = activated(d, "{1}", false, vec![], vec![make]);
                d.activated[n].remove_plus_counters = 1;
            },
        ),
        // As it becomes a land it's no longer attached (CR 704.5n), which the engine doesn't check.
        "Dowsing Dagger" => s(
            &[
                "When this Equipment enters, target opponent creates two 0/2 green Plant creature tokens with defender.",
                "Equipped creature gets +2/+1.",
                "Whenever equipped creature deals combat damage to a player, you may transform this Equipment.",
                "Equip {2}",
                "Back: {T}: Add three mana of any one color.",
            ],
            |d, t| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let def = t.grown("plant_0_2_green_defender");
                on(d, When::Enters, vec![opponent], vec![Effect::CreateToken { who: Who::TargetPlayer(0), def, n: 2 }]);
                attached(d, false, 2, 1, Keywords::NONE);
                let off = Effect::LaneLpPa(bolt_core::LpPaEffect::ReconfigureUnattach);
                may(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![Effect::TransformSelf, off]);
                equip(d, "{2}");
                let cost = d.cost;
                let b = d.back.as_mut().expect("Lost Vale");
                b.cost = cost; // turned over, not cast: the front's mana value (CR 712.8e)
                b.mana = Some(ManaSource::of(&Color::ALL));
                b.mana_amount = 3;
            },
        ),
        // Squirrel Nest's granted ability, with mana.
        "Leafdrake Roost" => s(
            &["Enchant land", "Enchanted land has \"{G}{U}, {T}: Create a 2/2 green and blue Drake creature token with flying.\""],
            |d, t| {
                d.aura = true;
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                d.spell = Some(Ability::new(vec![land], vec![]));
                let n = activated(d, "{G}{U}", false, vec![], vec![one(t.grown("drake_2_2_green_blue_flying"))]);
                d.activated[n].granted_to_attached = true;
                d.activated[n].tap_attached = true;
            },
        ),
        // The tokens' own abilities: `GROWN_DIES_INTO`.
        "Mitotic Slime" => s(
            &["When this creature dies, create two 2/2 green Ooze creature tokens. They have \"When this token dies, create two 1/1 green Ooze creature tokens.\""],
            |d, t| {
                let def = t.grown("ooze_2_2_green_dies_oozes");
                on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 2 }]);
            },
        ),
        "Reef Worm" => s(
            &["When this creature dies, create a 3/3 blue Fish creature token with \"When this token dies, create a 6/6 blue Whale creature token with 'When this token dies, create a 9/9 blue Kraken creature token.'\""],
            |d, t| on(d, When::Dies, vec![], vec![one(t.grown("fish_3_3_blue_dies_whale"))]),
        ),
        "Setzer, Wandering Gambler" => s(
            &[
                "When Setzer enters, create The Blackjack, a legendary 3/3 colorless Vehicle artifact token with flying and crew 2.",
                "Whenever a Vehicle you control deals combat damage to a player, flip a coin.",
                "Whenever you win a coin flip, create two tapped Treasure tokens.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![one(t.grown("the_blackjack"))]);
                let flip = Effect::LaneW3cG(W3cGEffect::Flip { win: &[], lose: &[] });
                on(d, When::LpPYourSubtypeDealsCombatDamageToPlayer("Vehicle"), vec![], vec![flip]);
                let treasures = Effect::CreateTokensTapped { def: t.treasure, n: 2 };
                on(d, When::W3cG(W3cGWhen::YouWinFlip), vec![], vec![treasures]);
            },
        ),
        // The exile as Crib Swap's, the encore as w3_c_f's.
        "Amphin Mutineer" => s(
            &[
                "When this creature enters, exile up to one target non-Salamander creature. That creature's controller creates a 4/3 blue Salamander Warrior creature token.",
                "Encore {4}{U}{U}",
            ],
            |d, t| {
                let other = Filter { not_subtype: Some("Salamander"), ..CREATURE };
                let def = t.grown("salamander_warrior_4_3_blue");
                let token = Effect::CreateToken { who: Who::ControllerOf(0), def, n: 1 };
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![other], vec![Effect::Exile(0), token]) });
                renew(d, "{4}{U}{U}", vec![], vec![Effect::LaneW3cF(W3cFEffect::Encore)]);
            },
        ),
        "Teval's Judgment" => s(
            &[
                "Whenever one or more cards leave your graveyard, choose one that hasn't been chosen this turn —",
                "• Draw a card.",
                "• Create a Treasure token.",
                "• Create a 2/2 black Zombie Druid creature token.",
            ],
            |d, t| {
                let modes = [draw(1), one(t.treasure), one(t.zombie_druid)];
                let modes = modes.into_iter().map(|e| Ability::new(vec![], vec![e])).collect();
                on_modal(d, When::CardsLeaveYourGraveyard, None, modes);
                d.modes_once_each_turn = true;
            },
        ),
        // Rally counters are the enchantment's only kind (`Object::kind_counters`).
        "Aligned Heart" => s(
            &["Flurry — Whenever you cast your second spell each turn, put a rally counter on this enchantment. Then create a 1/1 white Monk creature token with prowess for each rally counter on it."],
            |d, t| {
                let monks = Effect::LaneLpJ(LpJEffect::CreateTokensPerKindCounter { def: t.monk });
                flurry(d, vec![], vec![Effect::KindCounterSelf(1), monks]);
            },
        ),
        "Monstrous Rage" => s(
            &["Target creature gets +2/+0 until end of turn. Create a Monster Role token attached to it."],
            |d, t| {
                let pump = Effect::Pump { slot: 0, power: 2, toughness: 0 };
                let role = Effect::CreateRoleAttached { def: t.grown("monster_role"), slot: 0 };
                spell(d, vec![CREATURE], vec![pump, role]);
            },
        ),
        "Royal Treatment" => s(
            &["Target creature you control gains hexproof until end of turn. Create a Royal Role token attached to that creature."],
            |d, t| {
                let hexproof = Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF };
                let role = Effect::CreateRoleAttached { def: t.grown("royal_role"), slot: 0 };
                spell(d, vec![YOUR_CREATURE], vec![hexproof, role]);
            },
        ),
        "Pollenbright Wings" => s(
            &[
                "Enchant creature",
                "Enchanted creature has flying.",
                "Whenever enchanted creature deals combat damage to a player, create that many 1/1 green Saproling creature tokens.",
            ],
            |d, t| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 0, 0, Keywords::FLYING);
                let many = Effect::CreateTokensAmount { def: t.saproling };
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![many]);
            },
        ),
        "Selesnya Evangel" => s(
            &["{1}, {T}, Tap an untapped creature you control: Create a 1/1 green Saproling creature token."],
            |d, t| {
                let n = activated(d, "{1}", true, vec![], vec![one(t.saproling)]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
            },
        ),
        "Shroofus Sproutsire" => s(
            &["Whenever a Saproling you control deals combat damage to a player, create that many 1/1 green Saproling creature tokens."],
            |d, t| {
                let many = Effect::CreateTokensAmount { def: t.saproling };
                on(d, When::LpPYourSubtypeDealsCombatDamageToPlayer("Saproling"), vec![], vec![many]);
            },
        ),
        "Scepter of Celebration" => s(
            &[
                "Equipped creature gets +2/+0 and has trample.",
                "Whenever equipped creature deals combat damage to a player, create that many 1/1 green and white Citizen creature tokens.",
                "Equip {3}",
            ],
            |d, t| {
                attached(d, false, 2, 0, Keywords::TRAMPLE);
                let many = Effect::CreateTokensAmount { def: t.citizen };
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![many]);
                equip(d, "{3}");
            },
        ),
        "Endless Foot Assault" => s(
            &[
                "Squad {1}{W}",
                "Whenever you attack, for each opponent, create a 1/1 black Ninja creature token that's tapped and attacking that player.",
            ],
            |d, t| {
                squad(d, "{1}{W}");
                let ninjas = MpPaEffect::TokenAttackingEachOpponent(t.grown("ninja_1_1_black"));
                on(d, When::YouAttack, vec![], vec![Effect::LaneMpPa(ninjas)]);
            },
        ),
        "Roadkill Rodney" => s(
            &["Squad {3}", "Whenever this creature deals combat damage to a player, create a Mutagen token."],
            |d, t| {
                squad(d, "{3}");
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![one(t.grown("mutagen"))]);
            },
        ),
        "Friendly Neighborhood" => s(
            &[
                "Enchant land",
                "When this Aura enters, create three 1/1 green and white Human Citizen creature tokens.",
                "Enchanted land has \"{1}, {T}: Target creature gets +1/+1 until end of turn for each creature you control. Activate only as a sorcery.\"",
            ],
            |d, t| {
                d.aura = true;
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                d.spell = Some(Ability::new(vec![land], vec![]));
                let def = t.grown("human_citizen_1_1_green_white");
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 3 }]);
                let pump = Effect::PumpPerCreatures { slot: 0, attacking: false };
                let n = activated(d, "{1}", false, vec![CREATURE], vec![pump]);
                d.activated[n].sorcery = true;
                d.activated[n].granted_to_attached = true;
                d.activated[n].tap_attached = true;
            },
        ),
        "Scurry of Gremlins" => s(
            &[
                "When this enchantment enters, create two 1/1 red Gremlin creature tokens. Then you get an amount of {E}  equal to the number of creatures you control.",
                "Pay {E}{E}{E}{E}: Creatures you control get +1/+0 and gain haste until end of turn.",
            ],
            |d, t| {
                let def = t.grown("gremlin_1_1_red");
                let creatures = W3cACount::Permanents(W3cAWho::You, W3cAWhat::CREATURE);
                let energy = W3cAEffect::Run(creatures, W3cADo::Energy).effect();
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 2 }, energy]);
                let set = W3cHSet::Filter(&YOUR_CREATURE);
                let pump = W3cHEffect::PumpEach { set, power: 1, toughness: 0, keywords: Keywords::HASTE };
                let n = activated(d, "", false, vec![], vec![Effect::LaneW3cH(pump)]);
                d.activated[n].lppa_energy = 4;
            },
        ),
        "Tarmogoyf Nest" => s(
            &["Enchant land", "Enchanted land has \"{1}{G}, {T}: Create a Tarmogoyf token.\""],
            |d, t| {
                d.aura = true;
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                d.spell = Some(Ability::new(vec![land], vec![]));
                let n = activated(d, "{1}{G}", false, vec![], vec![one(t.grown("tarmogoyf"))]);
                d.activated[n].granted_to_attached = true;
                d.activated[n].tap_attached = true;
            },
        ),
        "The Prydwen, Steel Flagship" => s(
            &[
                "Whenever another nontoken artifact you control enters, create a 2/2 white Human Knight creature token with \"This token gets +2/+2 as long as an artifact entered the battlefield under your control this turn.\"",
                "Crew 2",
            ],
            |d, t| {
                d.lp_pb.on_nontoken_artifact = true;
                // +0/+0: with the Knights' condition on the ship too, the game notes artifacts that
                // enter before the first Knight exists (`Game::w3cf_note_def`).
                static_on(d, Scope::This, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::W3cFArtifactEntered);
                let knight = one(t.grown("human_knight_2_2_white_artifact_entered"));
                on(d, When::LpPbAnotherNontokenArtifactEnters, vec![], vec![knight]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        "The Eleventh Hour" => s(
            &[
                "I — Search your library for a Doctor card, reveal it, put it into your hand, then shuffle.",
                "II — Create a Food token and a 1/1 white Human creature token with \"Doctor spells you cast cost {1} less to cast.\"",
                "III — Create a token that's a copy of target creature, except it's a legendary Alien named Prisoner Zero.",
            ],
            |d, t| {
                let find = search(SearchFor::AnySubtype(&["Doctor"]), SearchTo::Hand);
                chapter(d, 1, Ability::new(vec![], vec![find]));
                let human = one(t.grown("human_1_1_white_doctors_cost_less"));
                chapter(d, 2, Ability::new(vec![], vec![one(t.food), human]));
                let copy = W3cTokens { rider: Some(W3cRider(prisoner_zero)), ..W3cTokens::of(W3cObjs::Slot(0)) };
                chapter(d, 3, Ability::new(vec![CREATURE], vec![copy.effect()]));
            },
        ),
        "Vernal Sovereign" => s(
            &["Whenever this creature enters or attacks, create a green and white Elemental creature token with \"This token's power and toughness are each equal to the number of creatures you control.\""],
            |d, t| {
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![one(t.grown("elemental_green_white_your_creatures"))]);
                }
            },
        ),
        "Fearsome Goblin Pair" => s(&["When this creature dies, amass Goblins 4."], |d, t| {
            on(d, When::Dies, vec![], vec![amass_goblins(t, 4)]);
        }),
        "Goblin-town Flunkies" => s(&["When this creature enters, amass Goblins 1."], |d, t| {
            on(d, When::Enters, vec![], vec![amass_goblins(t, 1)]);
        }),
        "Misty Mountains Raider" => s(&["Whenever you attack, amass Goblins 2."], |d, t| {
            on(d, When::YouAttack, vec![], vec![amass_goblins(t, 2)]);
        }),
        "Gathering of Darkness" => s(
            &["Return up to one target creature card from your graveyard to your hand.", "Amass Goblins 3."],
            |d, t| {
                let card = graveyard_cards(true, Controller::You);
                d.spell = Some(up_to(vec![card], vec![Effect::Bounce(0), amass_goblins(t, 3)]));
            },
        ),
        "Rage into the Valley" => s(&["You draw a card and lose 1 life.", "Amass Goblins 2."], |d, t| {
            let lose = Effect::LoseLife { who: Who::You, n: 1 };
            spell(d, vec![], vec![draw(1), lose, amass_goblins(t, 2)]);
        }),
        "Replicating Ring" => s(
            &[
                "{T}: Add one mana of any color.",
                "At the beginning of your upkeep, put a night counter on this artifact. Then if it has eight or more night counters on it, remove all of them and create eight colorless snow artifact tokens named Replicated Ring with \"{T}: Add one mana of any color.\"",
            ],
            |d, t| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                // Night counters are its own kind of counter (`Object::kind_counters`).
                d.lp_pb.w3c_h.on = true;
                let remove = Effect::LaneW3cH(W3cHEffect::RemoveAll { from: W3cHFrom::Source, kinds: W3cHKinds::OWN });
                let rings = Effect::CreateToken { who: Who::You, def: t.grown("replicated_ring"), n: 8 };
                let check = Effect::LaneW3cH(W3cHEffect::If {
                    count: W3cHCount::OnSource(W3cHKinds::OWN),
                    at_least: 8,
                    then: Box::leak(Box::new([remove, rings])),
                    otherwise: &[],
                });
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::KindCounterSelf(1), check]);
            },
        ),
        "Vengeful Regrowth" => s(
            &[
                "Return up to three target land cards from your graveyard to the battlefield tapped. Create that many 4/2 green Plant Warrior creature tokens with reach.",
                "Flashback {6}{G}{G}",
            ],
            |d, t| {
                let effects = return_lands_then_tokens(t.grown("plant_warrior_4_2_green_reach"), 0, 0);
                d.spell = Some(up_to(vec![YOUR_LAND_CARD; 3], effects));
                d.flashback = ManaCost::parse("{6}{G}{G}");
            },
        ),
        "Goblin Kaboomist" => s(
            &["At the beginning of your upkeep, create a colorless artifact token named Land Mine with \"{R}, Sacrifice this token: This token deals 2 damage to target attacking creature without flying.\" Then flip a coin. If you lose the flip, this creature deals 2 damage to itself."],
            |d, t| {
                let hurt: &[Effect] = Box::leak(Box::new([damage_itself(2)]));
                let flip = Effect::LaneW3cG(W3cGEffect::Flip { win: &[], lose: hurt });
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![one(t.grown("land_mine")), flip]);
            },
        ),
        // Enrage from lane dmgtrig: once for all damage dealt to it at the same time.
        "Vrondiss, Rage of Ancients" => s(
            &[
                "Enrage — Whenever Vrondiss is dealt damage, you may create a 5/4 red and green Dragon Spirit creature token with \"When this token deals damage, sacrifice it.\"",
                "Whenever you roll one or more dice, you may have Vrondiss deal 1 damage to itself.",
            ],
            |d, t| {
                let dealt = DmgTrig::IsDealt { who: DmgWho::This, first_each_turn: false };
                let spirit = one(t.grown("dragon_spirit_5_4_red_green"));
                on(d, When::LaneW4cDmgtrig(dealt), vec![], vec![Effect::MayContinue, spirit]);
                on(d, When::W3cG(W3cGWhen::YouRollDice), vec![], vec![Effect::MayContinue, damage_itself(1)]);
            },
        ),
        "Nettling Nuisance" => s(
            &[
                "Whenever one or more Faeries you control deal combat damage to a player, that player creates a 4/2 red Pirate creature token with \"This token can't block.\" The token is goaded for the rest of the game.",
            ],
            |d, t| {
                let def = t.grown("pirate_4_2_red_cant_block");
                let pirate = Effect::CreateToken { who: Who::ThatPlayer, def, n: 1 };
                let goad = Effect::LaneW4cC2(W4cC2Effect::GoadCreatedForever);
                on(d, When::YourSubtypeDealCombatDamageToPlayer("Faerie"), vec![], vec![pirate, goad]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_TOKENS_SCRIPTED: &[&str] = &[
    "Blacksmith's Talent",
    "Spawning Kraken",
    "Emperor Mihail II",
    "Crescent Island Temple",
    "Draconautics Engineer",
    "Robotics Mastery",
    "Battle at the Helvault",
    "Weapons Manufacturing",
    "Spawning Grounds",
    "Oyobi, Who Split the Heavens",
    "Voice of Resurgence",
    "Gwaihir, Greatest of the Eagles",
    "Triskelavus",
    "Dowsing Dagger",
    "Leafdrake Roost",
    "Mitotic Slime",
    "Reef Worm",
    "Setzer, Wandering Gambler",
    "Amphin Mutineer",
    "Teval's Judgment",
    "Aligned Heart",
    "Monstrous Rage",
    "Royal Treatment",
    "Pollenbright Wings",
    "Selesnya Evangel",
    "Shroofus Sproutsire",
    "Scepter of Celebration",
    "Endless Foot Assault",
    "Roadkill Rodney",
    "Friendly Neighborhood",
    "Scurry of Gremlins",
    "Tarmogoyf Nest",
    "The Prydwen, Steel Flagship",
    "The Eleventh Hour",
    "Vernal Sovereign",
    "Fearsome Goblin Pair",
    "Goblin-town Flunkies",
    "Misty Mountains Raider",
    "Gathering of Darkness",
    "Rage into the Valley",
    "Replicating Ring",
    "Vengeful Regrowth",
    "Goblin Kaboomist",
    "Vrondiss, Rage of Ancients",
    "Nettling Nuisance",
];
