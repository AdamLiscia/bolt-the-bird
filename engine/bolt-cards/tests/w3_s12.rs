//! Cards push 3, Standard lane S12. Scripts in src/scripts/w3_s12.rs. Helpers copied from
//! tests/w2_l8.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, resolve_all};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with five of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 5)
}

/// `game_n` with `k` of each basic land per player.
fn game_with(n: usize, k: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..k {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn game2() -> Game {
    game_n(2)
}

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
}

/// Resolves everything on the stack, answering targets and decisions with `f`.
fn run(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(
            g.pending,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn yes_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

fn no_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::No) {
        Action::No
    } else {
        l[0]
    }
}

fn settle(g: &mut Game) {
    run(g, first);
}

/// The objects offered as targets now.
fn object_targets(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Object(x)) => Some(x),
            _ => None,
        })
        .collect()
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Seat `q`'s turn `turn`, at its first main phase with priority.
fn turn_of(g: &mut Game, turn: u32, q: usize) {
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// Casts `card` from hand, answering targets and decisions with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Answers the first target offered of `want` (else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => first(g),
    };
    act(g, a);
}

/// Steps until attackers are declared, then declares `attackers` at seat 1; the attack triggers wait.
fn declare(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        let action = if g.multi_combat {
            Action::AttackPlayer(a, 1)
        } else {
            Action::Attack(a)
        };
        act(g, action);
    }
    act(g, Action::FinishAttacks);
}

/// Attacks seat 1 with `attackers`, unblocked, through combat, with the first legal answers.
fn attack(g: &mut Game, attackers: &[ObjId]) {
    declare(g, attackers);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// Puts a card on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Kills `victim` with player 0's Murder, answering what follows with `f`.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(Target::Object(victim)));
    run(g, f);
}

/// Chooses the object `t` as the target now asked for, then resolves everything.
fn cast_target(g: &mut Game, t: ObjId) {
    act(g, Action::Target(Target::Object(t)));
    settle(g);
}

/// Seat 0 attacks seat `q` with `attackers`, unblocked, through combat, with the first legal answers.
fn attack_seat(g: &mut Game, attackers: &[ObjId], q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        act(g, Action::AttackPlayer(a, q));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

#[test]
fn every_lane_w3_s12_card_is_supported() {
    // Parked:
    // Darkness Descends: needs -1/-1 counters on each creature as one event — MinusCounterEach places one counter for one player at a time.
    // Luminollusk: needs vivid life gain — no life gain equal to the colors among your permanents.
    // Puca's Eye: needs become the chosen color on entering — and "activate only if there are five colors among permanents you control".
    // Spiral into Solitude: needs exile enchanted creature after its Aura is sacrificed for the cost — LpOEffect::ExileEnchanted needs the Aura on the battlefield.
    // Wary Farmer: needs creature entered under your control this turn condition — only the last-turn condition exists.
    // The Rise of Sozin // Fire Lord Sozin: needs firebending mana that lasts until end of combat — attack-trigger mana empties at the end of the declare attackers step; also a named-card exile from a graveyard, hand and library.
    // White Lotus Tile: needs mana equal to your largest shared creature type — only damage counts it (DamageSlotGreatestSharedType).
    // Waterbender Ascension: needs waterbend costs — tapping artifacts and creatures to pay for an activation.
    // Firebending Student: needs firebending mana that lasts until end of combat — attack-trigger mana empties at the end of the declare attackers step.
    // Elemental Teachings: needs an opponent-splits search for land cards onto the battlefield — SearchDifferentNamesOpponentSplits takes any cards, and only to hand or graveyard.
    // Iroh, Grand Lotus: needs firebending mana that lasts until end of combat — attack-trigger mana empties at the end of the declare attackers step; also granted flashback to graveyard cards on your turn.
    // Toph, the First Metalbender: needs nontoken artifacts you control are lands — no static that adds the land type.
    // Destined Confrontation: needs each player keeps creatures with total power N or less — no such choice.
    // Ember Island Production: needs token copy with a set size and an added creature type — no copy that is a 4/4 Hero or 2/2 Coward in addition.
    // Ruinous Waterbending: needs waterbend costs — tapping artifacts and creatures to pay for a spell's additional cost.
    // Fire Nation Attacks: needs a new token — "2/2 red Soldier creature token with firebending 1".
    // Yip Yip!: needs keyword grant if the target has a subtype — only PumpIfSubtype exists.
    // Sparring Dummy: needs mill then take a land card and check a milled Lesson — no such mill effect.
    // Dragonfly Swarm: needs Lesson card in your graveyard condition — also power equal to the noncreature, nonland cards in your graveyard.
    // Lost Days: needs owner chooses second from the top or bottom — SecondFromTop gives no choice.
    // Walltop Sentries: needs Lesson card in your graveyard condition — only the Elf card one exists.
    // Vindictive Warden: needs firebending mana that lasts until end of combat — attack-trigger mana empties at the end of the declare attackers step.
    // Norman Osborn // Green Goblin: needs granted mayhem to graveyard cards — also a discount for spells cast from your graveyard.
    // Cosmic Spider-Man: needs other creatures of a subtype gain keywords — GrantSubtypeYouControlEot includes the source.
    // With Great Power . . .: needs enchant "you control" rechecked as a state-based action — an Aura stays on a creature its controller no longer controls.
    // Black Cat, Cunning Thief: needs look at an opponent's top cards and exile some face down to play — no such look, pick and play effect.
    // Shadow of the Goblin: needs trigger on a land played or a spell cast from anywhere but your hand — only the from-exile one covers both.
    // Silk, Web Weaver: [needs:cost] web-slinging as a card's own alternative cost — only the granted one exists (GrPdExt::legendary_web_slinging); human_citizen_1_1_green_white exists now.
    // Interdimensional Web Watch: needs mana spendable only on spells from exile — no such restriction.
    // Heroes' Hangout: needs "until the end of your next turn" for a chosen card with more than two players — LookTo::PlayFromExile ends two turns later.
    // Web-Warriors: needs a +1/+1 counter on each other creature you control — only CountersAll and the by-subtype one exist.
    // Spider-Man, Brooklyn Visionary: [needs:cost] web-slinging as a card's own alternative cost — only the granted one exists (GrPdExt::legendary_web_slinging).
    // Famished Worldsire: [needs:other] devour land — devour takes creatures only; also look at X cards by power and put lands onto the battlefield.
    // Astelli Reclaimer: [needs:count] mana spent to cast it as a target's mana value cap — no such filter on an enters trigger.
    // Emissary Escort: [needs:count] power by the greatest mana value among other artifacts — only an until-end-of-turn pump counts it.
    // Elegy Acolyte: [needs:keyword-trigger] void — no "a nonland permanent left the battlefield or a spell was warped this turn" condition (robot_2_2_artifact exists now).
    // Possibility Technician: [needs:zone-cast] an exiled card playable while you control a Kavu — no condition on the permission to play.
    // Cosmogoyf: [needs:count] power and toughness by the cards you own in exile — no such scale.
    // Space-Time Anomaly: [needs:count] mill equal to your life total — no such amount.
    // Emergency Eject: [needs:other] a token for the destroyed permanent's last controller — after Destroy, Who::ControllerOf gives it to the owner of a stolen permanent; DestroyControllerCreatesToken gives none if it's indestructible.
    // Tractor Beam: [needs:other] enchant creature or Spacecraft — no filter for a creature or a permanent with that subtype.
    // Hylderblade: [needs:keyword-trigger] void — no "a nonland permanent left the battlefield or a spell was warped this turn" condition.
    // Tragic Trajectory: [needs:keyword-trigger] void — no "a nonland permanent left the battlefield or a spell was warped this turn" condition.
    // Kavaron Harrier: [needs:other] sacrifice the created token at end of combat — SacrificeCreatedAtEnd waits for the end step (robot_2_2_artifact exists now).
    // Terrapact Intimidator: [needs:branch] "target opponent may ... if they don't" — OpponentMay only runs the rest when they accept.
    // Pull Through the Weft: [needs:other] two "up to" target words in one spell — target_word_break is for triggers only.
    // Survey Mechan: [needs:cost][needs:count] a discount per differently named land you control — no such cost reduction.
    // Mechan Shieldmate: [needs:branch] artifact entered under your control this turn condition — no such condition.
    // Comet Crawler: [needs:cost] sacrifice another creature or artifact — MaySacrificeArtifactOrCreature offers the source too.
    // Frontline War-Rager: [needs:count] two or more tapped creatures condition — no such condition.
    // Plasma Bolt: [needs:keyword-trigger] void — no "a nonland permanent left the battlefield or a spell was warped this turn" condition.
    // Fungal Colossus: [needs:cost][needs:count] a discount per differently named land you control — no such cost reduction.
    // Skystinger: [needs:keyword-trigger] trigger on blocking a creature with flying — When::Blocks has no filter on the attacker.
    // Gogo, Master of Mimicry: [needs:copy] copy target ability X times — CopyTargetAbilityYouControl copies once.
    // Edgar, King of Figaro: [needs:random] coin flips that come up heads — no replacement of a flip's result.
    // Cecil, Dark Knight // Cecil, Redeemed Paladin: [needs:branch] half your starting life total condition — also untap and transform after losing that much life.
    // Raubahn, Bull of Ala Mhigo: [needs:cost] ward paid with life equal to its power — ward_life is a fixed number.
    // Esper Origins // Summon: Esper Maduin: [needs:choice] surveil order choice
    // Hope Estheim: [needs:count] mill equal to the life you gained this turn — no such amount.
    // Tellah, Great Sage: [needs:branch] riders on the mana spent to cast the triggering spell — no four-or-more and eight-or-more steps in one trigger.
    // Beatrix, Loyal General: [needs:other] attach any number of Equipment only — LpFEffect::AttachAnyNumberToSlot moves Auras too.
    // Delivery Moogle: [needs:other] search a library and/or graveyard for an artifact card — only instants, sorceries and creatures have one.
    // Sleep Magic: [needs:keyword-trigger] trigger on enchanted creature being dealt damage — When::DealtDamage is the source's own.
    // Reno and Rude: [needs:cost][needs:zone-cast] sacrifice another creature or artifact — and then play the exiled card with mana of any type.
    // Freya Crescent: [needs:other] mana spendable only on Equipment spells or equip abilities — no such restriction.
    // Sorceress's Schemes: [needs:other] target exiled card with flashback you own — no exile-zone target.
    // Exdeath, Void Warlock // Neo Exdeath, Dimension's End: [needs:count] permanent cards in your graveyard condition — and power equal to that number.
    // Omega, Heartless Evolution: [needs:count][needs:counters] X stun counters by nonbasic lands you control — TapAndStun puts one.
    // Elixir: [needs:count] shuffle all nonland cards from your graveyard and gain that much life — no such effect.
    // Aerith Rescue Mission: [needs:counters][needs:choice] choose one of the targets for a stun counter — no choice among targets on resolution.
    // Slash of Light: [needs:count] damage equal to creatures plus Equipment you control — no such count.
    // Syncopate: [needs:branch] counter unless they pay {X}, then exile — CounterUnlessPaysX puts it into the graveyard.
    // Item Shopkeep: [needs:other] target equipped creature — no filter for an equipped creature.
    // Brightglass Gearhulk: [needs:other] search for artifact, creature or enchantment cards by mana value — no such search filter.
    // Sab-Sunen, Luxa Embodied: [needs:count][needs:counters] even or odd number of counters condition — on attacking, blocking and drawing.
    // Demonic Junker: [needs:branch] a rider on a creature you controlled being destroyed this way — no such condition after destroying.
    // Full Throttle: [needs:other] two additional combat phases with an untap at each — only one extra combat can be added this way.
    // Winter, Cursed Rider: [needs:cost] artifacts you control have ward — others_ward_life covers creatures only; also an exile-X-artifact-cards cost.
    // Tune Up: [needs:branch] a returned Vehicle becomes an artifact creature for good — no such rider on a return.
    // Hellish Sideswipe: [needs:branch] a rider on what was sacrificed to cast it — no "if the sacrificed permanent was a Vehicle" condition.
    // Push the Limit: [needs:other] mass return of Mount and Vehicle cards — also making every Vehicle you control a creature.
    // Earthrumbler: [needs:cost] exile an artifact or creature card from your graveyard as a cost — only creature cards or any card.
    // Point the Way: [needs:other] start your engines and max speed — no speed in the engine.
    // Rangers' Aetherhive: [needs:keyword-trigger] trigger on activating an exhaust ability — no such trigger.
    // Rover Blades: [needs:other] an Equipment that becomes a creature to come unattached — the state-based check looks only at the equipped permanent.
    // Brightfield Mustang: [needs:keyword-trigger] attacks while saddled condition — no such condition.
    // Glitch Ghost Surveyor: [needs:other] start your engines and max speed — no speed in the engine.
    // Wreckage Wickerfolk: [needs:choice] surveil order choice
    // Goblin Surveyor: [needs:other] start your engines and max speed — no speed in the engine.
    // Ancestor Dragon: [needs:count] gain life for each attacking creature — no such amount on an attack trigger.
    // Linden, the Steadfast Queen: [needs:keyword-trigger] trigger on a creature of a color you control attacking — no such trigger.
    // Joraga Invocation: [needs:other] each creature you control must be blocked this turn — only a single creature can be.
    // Fog Bank: [needs:other] prevent all combat damage to and dealt by this creature — no such static.
    // Hoarding Dragon: [needs:other] search for a card and exile it linked to this permanent — and return it on dying.
    // Garna, Bloodfist of Keld: [needs:branch] whether the dying creature was attacking — no such condition.
    for name in bolt_cards::scripts::W3_S12_SCRIPTED {
        supported(name);
    }
    // Already supported at 68da7a6b (keywords only).
    for name in ["Hullcarver", "Tajuru Pathwarden"] {
        supported(name);
    }
}

#[test]
fn requiting_hex_gains_life_only_when_blighted() {
    let mut g = game2();
    let small = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Ordinary Bear");
    let hex = hand(&mut g, 0, "Requiting Hex");
    assert!(
        !g.legal_actions().contains(&Action::CastModal(hex, 1)),
        "the life needs a blight"
    );
    act(&mut g, Action::CastModal(hex, 0));
    assert_eq!(object_targets(&g), vec![small], "not {big:?}: mana value 4");
    cast_target(&mut g, small);
    assert_eq!(g.obj(small).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40]);

    let small = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Ordinary Bear");
    let hex = hand(&mut g, 0, "Requiting Hex");
    act(&mut g, Action::CastWith(hex, mine));
    cast_target(&mut g, small);
    assert_eq!(g.obj(small).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![42, 40]);
    assert_eq!((g.power(mine), g.toughness(mine)), (3, 4), "blighted 1");
}

#[test]
fn sizzling_changeling_exiles_a_card_to_play_through_your_next_turn() {
    let mut g = game2();
    let c = put(&mut g, 0, "Sizzling Changeling");
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    assert!(g.has_subtype(c, "Goblin"));
    murder(&mut g, c, first);
    assert_eq!(g.obj(bolt).zone, Zone::Exile);
    turn_of(&mut g, 5, 0);
    assert!(g.legal_actions().contains(&Action::Cast(bolt)), "your next turn");
    turn_of(&mut g, 7, 0);
    assert!(!g.legal_actions().contains(&Action::Cast(bolt)), "too late");
}

#[test]
fn eclipsed_kithkin_takes_a_kithkin_forest_or_plains() {
    let mut g = game2();
    on_top(&mut g, 0, "Mountain");
    let forest = on_top(&mut g, 0, "Forest");
    let watcher = on_top(&mut g, 0, "Crossroads Watcher");
    on_top(&mut g, 0, "Lightning Bolt");
    let n = g.players[0].library.len();
    let k = hand(&mut g, 0, "Eclipsed Kithkin");
    act(&mut g, Action::Cast(k));
    while !matches!(g.pending, Pending::Decide(_)) {
        act(&mut g, Action::PassPriority);
    }
    let l = g.legal_actions();
    assert!(l.contains(&Action::No), "you may");
    assert_eq!(l.len(), 3, "the Forest, the Kithkin and none: {l:?}");
    act(&mut g, Action::Pick(watcher));
    settle(&mut g);
    assert_eq!(g.obj(watcher).zone, Zone::Hand);
    assert_eq!(g.obj(forest).zone, Zone::Library);
    assert_eq!(g.players[0].library.len(), n - 1, "the rest are on the bottom");
}

#[test]
fn silvergill_peddler_loots_when_tapped() {
    let mut g = game2();
    let p = put(&mut g, 0, "Silvergill Peddler");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let n = hand_len(&g, 0);
    declare(&mut g, &[p]);
    run(&mut g, |g| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|&a| a == Action::Discard(bolt))
            .unwrap_or(l[0])
    });
    assert_eq!(hand_len(&g, 0), n, "drew one, discarded one");
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
}

#[test]
fn boggart_prankster_pumps_an_attacking_goblin() {
    let mut g = game2();
    let p = put(&mut g, 0, "Boggart Prankster");
    let goblin = put(&mut g, 0, "Skirk Prospector");
    let bears = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[goblin, bears]);
    assert_eq!(
        object_targets(&g),
        vec![goblin],
        "attacking Goblins only: not {p:?}, {bears:?}"
    );
    act(&mut g, Action::Target(Target::Object(goblin)));
    settle(&mut g);
    assert_eq!((g.power(goblin), g.toughness(goblin)), (2, 1));
}

#[test]
fn enraged_flamecaster_pings_for_mana_value_four() {
    let mut g = game2();
    put(&mut g, 0, "Enraged Flamecaster");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(life(&g), vec![40, 40]);
    let giant = hand(&mut g, 0, "Ordinary Bear");
    cast_with(&mut g, giant, first);
    assert_eq!(life(&g), vec![40, 38]);
}

#[test]
fn crossroads_watcher_grows_for_another_creature_of_yours() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Crossroads Watcher");
    cast_with(&mut g, w, first);
    assert_eq!(g.power(w), 3, "not for itself");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!((g.power(w), g.toughness(w)), (4, 3));
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(g.power(w), 3);
}

#[test]
fn chitinous_graspling_is_every_creature_type_with_reach() {
    let mut g = game2();
    let c = put(&mut g, 0, "Chitinous Graspling");
    assert!(g.has_subtype(c, "Goblin") && g.has_subtype(c, "Merfolk"));
    assert!(g.keywords(c).has(Keywords::REACH));
}

/// Chooses mode `m` when asked, and the target `t` when it's offered.
fn mode_then(m: u8, t: Option<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        [
            Some(Action::Mode(m)),
            t.map(|t| Action::Target(Target::Object(t))),
        ]
        .into_iter()
        .flatten()
        .find(|a| l.contains(a))
        .unwrap_or(l[0])
    }
}

/// Crews `v` (its ability `n`) with `by` (enough power alone).
fn crew_with(g: &mut Game, v: ObjId, n: usize, by: ObjId) {
    act(g, Action::ActivateWith(v, n, by));
    settle(g);
    assert!(g.types_of(v).creature, "crewed");
    assert!(g.obj(by).tapped);
}

#[test]
fn momo_leaves_with_a_choice_of_three() {
    for m in 0..3u8 {
        let mut g = game2();
        let momo = put(&mut g, 0, "Momo, Playful Pet");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let mut scried = false;
        let mut choose = mode_then(m, Some(bears));
        murder(&mut g, momo, |g| {
            scried |= matches!(g.decision, Some(Decision::Scry { .. }));
            assert!(!object_targets(g).contains(&theirs), "a creature you control");
            choose(g)
        });
        assert_eq!(tokens(&g, 0, "Food").len(), usize::from(m == 0));
        assert_eq!(g.power(bears), if m == 1 { 3 } else { 2 });
        assert_eq!(scried, m == 2);
    }
}

#[test]
fn sokkas_haiku_counters_draws_mills_and_untaps_a_land() {
    let mut g = game2();
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let haiku = hand(&mut g, 0, "Sokka's Haiku");
    let island = put(&mut g, 1, "Island");
    g.objects[island.0 as usize].tapped = true;
    let library = g.players[0].library.len();
    act(&mut g, Action::Cast(bears));
    act(&mut g, Action::Cast(haiku));
    let n = hand_len(&g, 0);
    act(&mut g, Action::Target(Target::Object(bears)));
    cast_target(&mut g, island);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(g.players[0].library.len(), library - 4, "one drawn, three milled");
    assert_eq!(
        g.players[0].graveyard.len(),
        5,
        "the spell, the Haiku and three milled"
    );
    assert!(!g.obj(island).tapped);
}

#[test]
fn fire_nation_engineer_rewards_a_raid() {
    let mut g = game2();
    let e = put(&mut g, 0, "Fire Nation Engineer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ship = put(&mut g, 0, "Fire Nation Warship");
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[bears]);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(g.step, Step::End);
    let l = object_targets(&g);
    assert!(
        l.contains(&bears) && l.contains(&ship),
        "a creature or an uncrewed Vehicle"
    );
    assert!(!l.contains(&e) && !l.contains(&ring) && !l.contains(&theirs));
    cast_target(&mut g, ship);
    assert_eq!(g.obj(ship).counters, 1);

    let mut g = game2();
    put(&mut g, 0, "Fire Nation Engineer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(g.obj(bears).counters, 0, "you didn't attack");
}

#[test]
fn twin_blades_enters_attached_with_double_strike() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let blades = hand(&mut g, 0, "Twin Blades");
    act(&mut g, Action::Cast(blades));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert!(!object_targets(&g).contains(&theirs));
    cast_target(&mut g, bears);
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 3));
    assert!(g.keywords(bears).has(Keywords::DOUBLE_STRIKE));
    attack(&mut g, &[bears]);
    assert_eq!(life(&g), vec![40, 34]);
    advance(&mut g, |g| g.turn == 4);
    assert!(!g.keywords(bears).has(Keywords::DOUBLE_STRIKE));
    assert_eq!(g.power(bears), 3, "still equipped");
    let other = put(&mut g, 0, "Elvish Warrior");
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(blades, 0));
    cast_target(&mut g, other);
    assert_eq!((g.power(other), g.power(bears)), (3, 2));
}

#[test]
fn professor_zei_loots_and_returns_a_spell_on_your_turn() {
    let mut g = game2();
    let zei = put(&mut g, 0, "Professor Zei, Anthropologist");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let n = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(zei, 0, bolt));
    settle(&mut g);
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n);

    advance(&mut g, |g| g.turn == 4 && g.pending == Pending::Priority(0));
    g.objects[zei.0 as usize].tapped = false;
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Activate(zei, 1)), "only during your turn");
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(zei, 1));
    assert_eq!(object_targets(&g), vec![bolt], "not {bears:?}");
    cast_target(&mut g, bolt);
    assert_eq!(g.obj(bolt).zone, Zone::Hand);
    assert_eq!(g.obj(zei).zone, Zone::Graveyard);
}

#[test]
fn fire_nation_warship_is_crewed_and_leaves_a_clue() {
    let mut g = game2();
    let ship = put(&mut g, 0, "Fire Nation Warship");
    let small = put(&mut g, 0, "Llanowar Elves");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.types_of(ship).creature);
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(ship, 0, ship)),
        "it can't crew itself"
    );
    crew_with(&mut g, ship, 0, bears);
    assert!(!g.obj(small).tapped);
    assert_eq!((g.power(ship), g.toughness(ship)), (4, 4));
    murder(&mut g, ship, first);
    assert_eq!(g.obj(ship).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn glider_kids_scries() {
    let mut g = game2();
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    let k = hand(&mut g, 0, "Glider Kids");
    let mut asked = false;
    cast_with(&mut g, k, |g| {
        asked |= g.decision
            == Some(Decision::Scry {
                cards: vec![bolt],
                kept: vec![],
            });
        let l = g.legal_actions();
        l.iter().copied().find(|&a| a == Action::No).unwrap_or(l[0])
    });
    assert!(asked, "scry 1");
    assert!(g.keywords(k).has(Keywords::FLYING));
}

#[test]
fn callous_inspector_hurts_you_and_leaves_a_clue() {
    let mut g = game2();
    let c = put(&mut g, 0, "Callous Inspector");
    murder(&mut g, c, first);
    assert_eq!(life(&g), vec![39, 40]);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn pirate_peddlers_grow_when_you_sacrifice_another_permanent() {
    let mut g = game2();
    let p = put(&mut g, 0, "Pirate Peddlers");
    let goblin = put(&mut g, 0, "Skirk Prospector");
    let theirs = put(&mut g, 1, "Pirate Peddlers");
    act(&mut g, Action::ActivateWith(goblin, 0, goblin));
    settle(&mut g);
    assert_eq!(g.obj(goblin).zone, Zone::Graveyard);
    assert_eq!(
        (g.obj(p).counters, g.obj(theirs).counters),
        (1, 0),
        "you sacrificed it"
    );
    let bears = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, bears, first);
    assert_eq!(g.obj(p).counters, 1, "destroyed, not sacrificed");
}

#[test]
fn fire_nation_raider_investigates_after_an_attack() {
    for raid in [false, true] {
        let mut g = game2();
        let bears = put(&mut g, 0, "Grizzly Bears");
        if raid {
            attack(&mut g, &[bears]);
        }
        let r = hand(&mut g, 0, "Fire Nation Raider");
        cast_with(&mut g, r, first);
        assert_eq!(tokens(&g, 0, "Clue").len(), usize::from(raid));
    }
}

#[test]
fn earth_rumble_makes_a_land_creature_that_can_fight() {
    for fight in [true, false] {
        let mut g = game2();
        let plains = named(&g, 0, "Plains")[0];
        let theirs = put(&mut g, 1, "Llanowar Elves");
        let mine = put(&mut g, 0, "Elvish Warrior");
        let r = hand(&mut g, 0, "Earth Rumble");
        act(&mut g, Action::Cast(r));
        assert!(
            !object_targets(&g).contains(&named(&g, 1, "Plains")[0]),
            "a land you control"
        );
        act(&mut g, Action::Target(Target::Object(plains)));
        while !matches!(g.pending, Pending::ChooseTarget(_)) {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!((g.power(plains), g.toughness(plains)), (2, 2));
        assert_eq!(object_targets(&g), vec![theirs]);
        act(&mut g, Action::Target(Target::Object(theirs)));
        let l = object_targets(&g);
        assert!(
            l.contains(&mine) && l.contains(&plains),
            "the land is a creature now: {l:?}"
        );
        if fight {
            act(&mut g, Action::Target(Target::Object(mine)));
        } else {
            act(&mut g, Action::No);
        }
        settle(&mut g);
        assert_eq!(g.obj(theirs).zone == Zone::Graveyard, fight);
        assert_eq!(g.obj(mine).damage, i32::from(fight));
    }
}

#[test]
fn earthbending_lesson_animates_a_land_that_comes_back_tapped() {
    let mut g = game2();
    let plains = named(&g, 0, "Plains")[0];
    let l = hand(&mut g, 0, "Earthbending Lesson");
    act(&mut g, Action::Cast(l));
    cast_target(&mut g, plains);
    assert!(g.types_of(plains).creature && g.types_of(plains).land);
    assert_eq!((g.power(plains), g.toughness(plains)), (4, 4));
    assert!(g.keywords(plains).has(Keywords::HASTE));
    murder(&mut g, plains, first);
    assert_eq!(g.obj(plains).zone, Zone::Battlefield, "returned");
    assert!(g.obj(plains).tapped);
    assert!(!g.types_of(plains).creature);
}

#[test]
fn misty_palms_oasis_enters_tapped_and_cycles_itself_away() {
    let mut g = game2();
    let o = hand(&mut g, 0, "Misty Palms Oasis");
    act(&mut g, Action::PlayLand(o));
    settle(&mut g);
    assert!(g.obj(o).tapped);
    turn_of(&mut g, 5, 0);
    g.objects[o.0 as usize].tapped = false;
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(o, 0));
    settle(&mut g);
    assert_eq!(g.obj(o).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n + 1);
    let o = put(&mut g, 0, "Misty Palms Oasis");
    g.manual_mana[0] = true;
    let l = g.legal_actions();
    let taps = |c: u8| l.contains(&Action::TapForMana(o, c));
    assert_eq!(
        [taps(0), taps(1), taps(2), taps(3), taps(4)],
        [true, false, true, false, false]
    );
}

#[test]
fn arana_counts_attackers_and_modified_hits() {
    let mut g = game2();
    let arana = put(&mut g, 0, "Araña, Heart of the Spider");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Elvish Warrior");
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    let below = g.players[0].library[g.players[0].library.len() - 2];
    declare(&mut g, &[bears, other]);
    let l = object_targets(&g);
    assert!(
        l.contains(&bears) && l.contains(&other) && !l.contains(&arana),
        "attacking creatures"
    );
    act(&mut g, Action::Target(Target::Object(bears)));
    while g.step != Step::Main2 {
        step(&mut g);
    }
    assert_eq!(g.obj(bears).counters, 1);
    assert_eq!(life(&g), vec![40, 35]);
    assert_eq!(g.obj(bolt).zone, Zone::Exile, "the modified creature hit");
    assert_eq!(
        g.obj(below).zone,
        Zone::Library,
        "the unmodified one gave nothing"
    );
    assert!(g.legal_actions().contains(&Action::Cast(bolt)), "this turn");
    turn_of(&mut g, 5, 0);
    assert!(!g.legal_actions().contains(&Action::Cast(bolt)));
}

#[test]
fn flash_thompson_taps_untaps_or_both() {
    for m in 0..3u8 {
        let mut g = game2();
        let up = put(&mut g, 1, "Grizzly Bears");
        let down = put(&mut g, 0, "Elvish Warrior");
        g.objects[down.0 as usize].tapped = true;
        let f = hand(&mut g, 0, "Flash Thompson, Spider-Fan");
        act(&mut g, Action::Cast(f));
        let mut seen = 0;
        run(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Mode(m)) {
                return Action::Mode(m);
            }
            let first_word = seen == 0 && m != 1;
            seen += 1;
            let t = Action::Target(Target::Object(if first_word { up } else { down }));
            assert!(l.contains(&t));
            t
        });
        assert_eq!(g.obj(up).tapped, m != 1, "mode {m}");
        assert_eq!(g.obj(down).tapped, m == 0, "mode {m}");
    }
    // Both on the same creature: it's tapped, then untapped.
    let mut g = game2();
    let one = put(&mut g, 1, "Grizzly Bears");
    let f = hand(&mut g, 0, "Flash Thompson, Spider-Fan");
    act(&mut g, Action::Cast(f));
    let mut chosen = 0;
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(2)) {
            return Action::Mode(2);
        }
        let t = Action::Target(Target::Object(one));
        assert!(l.contains(&t), "the same creature for both");
        chosen += 1;
        t
    });
    assert_eq!(chosen, 2);
    assert!(!g.obj(one).tapped);
}

#[test]
fn school_daze_draws_three_or_counters_and_draws() {
    let mut g = game2();
    let d = hand(&mut g, 0, "School Daze");
    let n = hand_len(&g, 0);
    assert!(
        !g.legal_actions().contains(&Action::CastModal(d, 1)),
        "no spell to counter"
    );
    act(&mut g, Action::CastModal(d, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 2);

    let mut g = game2();
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let d = hand(&mut g, 0, "School Daze");
    act(&mut g, Action::Cast(bears));
    let n = hand_len(&g, 0);
    act(&mut g, Action::CastModal(d, 1));
    cast_target(&mut g, bears);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn ezekiel_sims_pumps_a_spider_each_combat_of_yours() {
    let mut g = game2();
    let e = put(&mut g, 0, "Ezekiel Sims, Spider-Totem");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let changeling = put(&mut g, 0, "Chitinous Graspling");
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    let l = object_targets(&g);
    assert!(
        l.contains(&e) && l.contains(&changeling) && !l.contains(&bears),
        "Spiders you control"
    );
    cast_target(&mut g, e);
    assert_eq!((g.power(e), g.toughness(e)), (5, 7));
    advance(&mut g, |g| g.turn == 4);
    assert_eq!((g.power(e), g.toughness(e)), (3, 5));
    advance(&mut g, |g| g.turn == 5);
    assert_eq!(g.power(e), 3, "not on the opponent's turn");
}

#[test]
fn morbius_digs_from_the_graveyard() {
    let mut g = game2();
    let m = graveyard(&mut g, 0, "Morbius the Living Vampire");
    let plains = on_top(&mut g, 0, "Island");
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    let bears = on_top(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(m, 0));
    let mut picked = false;
    run(&mut g, |g| {
        let l = g.legal_actions();
        if !picked {
            picked = true;
            assert!(!l.contains(&Action::No), "one must be taken");
            return Action::Pick(bolt);
        }
        l[0]
    });
    assert_eq!(g.obj(m).zone, Zone::Exile);
    assert_eq!(g.obj(bolt).zone, Zone::Hand);
    let bottom = &g.players[0].library[..2];
    assert!(bottom.contains(&plains) && bottom.contains(&bears));
}

#[test]
fn daily_bugle_reporters_puff_up_or_dig_up() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Elvish Warrior");
    let r = hand(&mut g, 0, "Daily Bugle Reporters");
    act(&mut g, Action::Cast(r));
    let mut want = vec![a, b];
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Mode(0)) {
            return Action::Mode(0);
        }
        assert!(g.legal_actions().contains(&Action::No), "up to two");
        Action::Target(Target::Object(want.remove(0)))
    });
    assert_eq!((g.obj(a).counters, g.obj(b).counters), (1, 1));

    let mut g = game2();
    let small = graveyard(&mut g, 0, "Grizzly Bears");
    let big = graveyard(&mut g, 0, "Ordinary Bear");
    let r = hand(&mut g, 0, "Daily Bugle Reporters");
    act(&mut g, Action::Cast(r));
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Mode(1)) {
            return Action::Mode(1);
        }
        assert_eq!(object_targets(g), vec![small], "not {big:?}");
        Action::Target(Target::Object(small))
    });
    assert_eq!(g.obj(small).zone, Zone::Hand);
}

#[test]
fn arana_triggers_on_a_hit_to_any_opponent() {
    let mut g = multi(4);
    let arana = put(&mut g, 0, "Araña, Heart of the Spider");
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    attack_seat(&mut g, &[arana], 2);
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
    assert_eq!(g.obj(bolt).zone, Zone::Exile);
}

/// Which colors (WUBRG) `id` can be tapped for now.
fn taps_for(g: &mut Game, id: ObjId) -> [bool; 5] {
    let was = g.manual_mana[0];
    g.manual_mana[0] = true;
    let l = g.legal_actions();
    g.manual_mana[0] = was;
    [0, 1, 2, 3, 4].map(|c| l.contains(&Action::TapForMana(id, c)))
}

#[test]
fn beetle_leaves_a_counter_and_flying_behind() {
    let mut g = game2();
    let beetle = graveyard(&mut g, 0, "Beetle, Legacy Criminal");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    assert!(
        !g.legal_actions().contains(&Action::Activate(beetle, 0)),
        "only as a sorcery"
    );
    settle(&mut g);
    act(&mut g, Action::Activate(beetle, 0));
    cast_target(&mut g, bears);
    assert_eq!(g.obj(beetle).zone, Zone::Exile);
    assert_eq!(g.obj(bears).counters, 1);
    assert!(g.keywords(bears).has(Keywords::FLYING));
    advance(&mut g, |g| g.turn == 4);
    assert!(!g.keywords(bears).has(Keywords::FLYING));
    assert_eq!(g.obj(bears).counters, 1);
}

#[test]
fn common_crook_leaves_a_treasure() {
    let mut g = game2();
    let c = put(&mut g, 0, "Common Crook");
    murder(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    assert_eq!(tokens(&g, 1, "Treasure").len(), 0);
}

#[test]
fn venoms_hunger_is_cheaper_with_a_villain() {
    for villain in [false, true] {
        // Three Swamps and nothing else: {2}{B} is payable, {4}{B} isn't.
        let mut g = game_with(2, 0);
        for _ in 0..3 {
            put(&mut g, 0, "Swamp");
        }
        let bears = put(&mut g, 1, "Grizzly Bears");
        put(&mut g, 1, "Common Crook"); // the opponent's Villain doesn't count
        if villain {
            put(&mut g, 0, "Common Crook");
        }
        let v = hand(&mut g, 0, "Venom's Hunger");
        assert_eq!(g.legal_actions().contains(&Action::Cast(v)), villain);
        if villain {
            act(&mut g, Action::Cast(v));
            cast_target(&mut g, bears);
            assert_eq!(g.obj(bears).zone, Zone::Graveyard);
            assert_eq!(life(&g), vec![42, 40]);
        }
    }
}

#[test]
fn taxi_driver_gives_haste_for_the_turn() {
    let mut g = game2();
    let t = put(&mut g, 0, "Taxi Driver");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    act(&mut g, Action::Activate(t, 0));
    cast_target(&mut g, bears);
    assert!(g.obj(t).tapped);
    assert!(g.keywords(bears).has(Keywords::HASTE));
    attack(&mut g, &[bears]);
    assert_eq!(life(&g), vec![40, 38]);
    advance(&mut g, |g| g.turn == 4);
    assert!(!g.keywords(bears).has(Keywords::HASTE));
}

#[test]
fn hot_dog_cart_makes_food_and_any_color() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Hot Dog Cart");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
    assert_eq!(taps_for(&mut g, c), [true; 5]);
}

#[test]
fn savage_mansion_enters_tapped_and_surveils() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Savage Mansion");
    act(&mut g, Action::PlayLand(m));
    assert!(g.obj(m).tapped);
    g.objects[m.0 as usize].tapped = false;
    assert_eq!(taps_for(&mut g, m), [false, false, false, true, true]);
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Activate(m, 0));
    let mut asked = false;
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::Surveil { .. })) {
            asked = true;
            return Action::Yes;
        }
        first(g)
    });
    assert!(asked);
    assert!(g.obj(m).tapped);
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
}

#[test]
fn seam_rip_holds_a_small_permanent_until_it_leaves() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    put(&mut g, 1, "Ordinary Bear");
    put(&mut g, 0, "Grizzly Bears");
    let rip = hand(&mut g, 0, "Seam Rip");
    act(&mut g, Action::Cast(rip));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(
        object_targets(&g),
        vec![ring],
        "nonland, an opponent's, mana value 2 or less"
    );
    cast_target(&mut g, ring);
    assert_eq!(g.obj(ring).zone, Zone::Exile);
    g.move_card(rip, Zone::Graveyard);
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    assert_eq!((g.obj(ring).zone, g.obj(ring).controller), (Zone::Battlefield, 1));
}

#[test]
fn gigastorm_titan_is_cheaper_as_a_second_spell() {
    let mut g = game_with(2, 0);
    for _ in 0..3 {
        put(&mut g, 0, "Island");
    }
    let ornithopter = hand(&mut g, 0, "Ornithopter");
    let t = hand(&mut g, 0, "Gigastorm Titan");
    assert!(
        !g.legal_actions().contains(&Action::Cast(t)),
        "{{4}}{{U}} with three lands"
    );
    cast_with(&mut g, ornithopter, first);
    assert!(g.legal_actions().contains(&Action::Cast(t)), "{{1}}{{U}} now");
    cast_with(&mut g, t, first);
    let untapped = named(&g, 0, "Island")
        .into_iter()
        .filter(|&x| !g.obj(x).tapped)
        .count();
    assert_eq!(untapped, 1);
}

#[test]
fn mmmenon_puts_a_counter_for_each_artifact_of_yours() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mm'menon, Uthros Exile");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(
        g.obj(m).counters + g.obj(theirs).counters + g.obj(bears).counters,
        0
    );
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, pick(vec![Target::Object(theirs)]));
    assert_eq!(g.obj(theirs).counters, 1, "any creature");
}

#[test]
fn cloudsculpt_technician_wants_an_artifact_of_yours() {
    let mut g = game2();
    let c = put(&mut g, 0, "Cloudsculpt Technician");
    put(&mut g, 1, "Sol Ring");
    assert_eq!((g.power(c), g.toughness(c)), (1, 4));
    let ring = put(&mut g, 0, "Sol Ring");
    assert_eq!((g.power(c), g.toughness(c)), (2, 4));
    g.move_card(ring, Zone::Graveyard);
    assert_eq!(g.power(c), 1);
}

#[test]
fn sephiroth_shrinks_every_opponents_creatures_and_grows() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let dying: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let big = put(&mut g, 2, "Ordinary Bear");
    let s = hand(&mut g, 0, "Sephiroth, Planet's Heir");
    cast_with(&mut g, s, first);
    for &d in &dying {
        assert_eq!(g.obj(d).zone, Zone::Graveyard);
    }
    assert_eq!((g.power(big), g.toughness(big)), (2, 3));
    assert_eq!(g.toughness(mine), 2, "yours are untouched");
    assert_eq!(g.obj(s).counters, 3, "one for each opponent's creature");
    murder(&mut g, mine, first);
    assert_eq!(g.obj(s).counters, 3, "not for yours");
    murder(&mut g, big, first);
    assert_eq!(g.obj(s).counters, 4);
}

#[test]
fn ultima_weapon_destroys_as_its_bearer_attacks() {
    let mut g = multi(4);
    let w = put(&mut g, 0, "Ultima Weapon");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let mine = put(&mut g, 0, "Elvish Warrior");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Ordinary Bear")).collect();
    act(&mut g, Action::Activate(w, 0));
    cast_target(&mut g, bears);
    assert_eq!((g.power(bears), g.toughness(bears)), (9, 9));
    declare(&mut g, &[bears]);
    let l = object_targets(&g);
    assert!(
        theirs.iter().all(|t| l.contains(t)) && !l.contains(&mine),
        "any opponent's creature"
    );
    cast_target(&mut g, theirs[1]);
    let zones: Vec<Zone> = theirs.iter().map(|&t| g.obj(t).zone).collect();
    assert_eq!(zones, vec![Zone::Battlefield, Zone::Graveyard, Zone::Battlefield]);
}

#[test]
fn cargo_ship_pays_only_for_artifacts() {
    let mut g = game_with(2, 0);
    let ship = put(&mut g, 0, "Cargo Ship");
    let ring = hand(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Forest");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    assert!(g.legal_actions().contains(&Action::Cast(ring)));
    assert!(
        !g.legal_actions().contains(&Action::Cast(bears)),
        "{{1}}{{G}} isn't an artifact spell"
    );
    cast_with(&mut g, ring, first);
    assert!(g.obj(ship).tapped);

    let mut g = game2();
    let ship = put(&mut g, 0, "Cargo Ship");
    let elves = put(&mut g, 0, "Llanowar Elves");
    crew_with(&mut g, ship, 0, elves);
    assert_eq!((g.power(ship), g.toughness(ship)), (2, 3));
    assert!(g.keywords(ship).has(Keywords::FLYING) && g.keywords(ship).has(Keywords::VIGILANCE));
}

#[test]
fn dark_knights_greatsword_makes_a_hero_and_equips_for_life() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let s = hand(&mut g, 0, "Dark Knight's Greatsword");
    cast_with(&mut g, s, first);
    let hero = tokens(&g, 0, "Hero")[0];
    assert_eq!((g.power(hero), g.toughness(hero)), (4, 1));
    assert!(g.has_subtype(hero, "Knight") && g.has_subtype(hero, "Hero"));
    act(&mut g, Action::Activate(s, 0));
    cast_target(&mut g, bears);
    assert_eq!(life(&g), vec![37, 40]);
    assert_eq!((g.power(bears), g.power(hero)), (5, 1));
    assert!(g.has_subtype(bears, "Knight") && !g.has_subtype(hero, "Knight"));
    assert!(
        !g.legal_actions().contains(&Action::Activate(s, 0)),
        "once each turn"
    );
    turn_of(&mut g, 5, 0);
    assert!(g.legal_actions().contains(&Action::Activate(s, 0)));
    g.players[0].life = 2;
    assert!(
        !g.legal_actions().contains(&Action::Activate(s, 0)),
        "3 life to pay"
    );
}

#[test]
fn raise_a_chocobo_transforms_with_four_birds() {
    let mut g = game2();
    let q = hand(&mut g, 0, "Sidequest: Raise a Chocobo // Black Chocobo");
    cast_with(&mut g, q, first);
    let bird = tokens(&g, 0, "Bird")[0];
    assert_eq!((g.power(bird), g.toughness(bird)), (2, 2));
    put(&mut g, 0, "Suntail Hawk");
    let hawk = put(&mut g, 0, "Suntail Hawk");
    turn_of(&mut g, 5, 0);
    settle(&mut g);
    assert!(!g.types_of(q).creature, "three Birds");
    put(&mut g, 0, "Suntail Hawk");
    let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    // Its trigger is on the stack.
    advance(&mut g, |g| {
        (g.turn, g.step) == (7, Step::Main1) && !g.items.is_empty() && g.pending == Pending::Priority(0)
    });
    run(&mut g, |g| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(_)))
            .unwrap_or(l[0])
    });
    assert_eq!(g.def_of(q).name, "Black Chocobo");
    let after: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    assert_eq!(after.len(), lands + 1);
    assert_eq!(
        after.iter().filter(|&&x| g.obj(x).tapped).count(),
        1,
        "the land enters tapped"
    );
    // Its landfall sees that land: each Bird +1/+0, and the token's own +1/+0.
    assert_eq!((g.power(q), g.power(hawk), g.power(bird)), (3, 2, 4));
}

#[test]
fn ice_flan_stuns_and_islandcycles() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let f = hand(&mut g, 0, "Ice Flan");
    act(&mut g, Action::Cast(f));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    let l = object_targets(&g);
    assert!(l.contains(&theirs) && l.contains(&ring) && !l.contains(&mine) && l.len() == 2);
    cast_target(&mut g, ring);
    assert!(g.obj(ring).tapped);
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert!(g.obj(ring).tapped, "the stun counter came off instead");
    assert_eq!(g.obj(ring).stun, 0);
    advance(&mut g, |g| g.turn == 6 && g.step == Step::Main1);
    assert!(!g.obj(ring).tapped);

    let mut g = game2();
    let island = on_top(&mut g, 0, "Island");
    let f = hand(&mut g, 0, "Ice Flan");
    act(&mut g, Action::Activate(f, 0));
    assert_eq!(g.obj(f).zone, Zone::Graveyard);
    let mut asked = false;
    run(&mut g, |g| {
        let l = g.legal_actions();
        let picks: Vec<Action> = l
            .iter()
            .copied()
            .filter(|a| matches!(a, Action::Pick(_)))
            .collect();
        if !picks.is_empty() {
            asked = true;
            assert_eq!(picks, vec![Action::Pick(island)], "Islands only");
            return picks[0];
        }
        l[0]
    });
    assert!(asked);
    assert_eq!(g.obj(island).zone, Zone::Hand);
}

#[test]
fn shinra_reinforcements_mill_three_and_gain_three() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Shinra Reinforcements");
    let n = g.players[0].library.len();
    cast_with(&mut g, r, first);
    assert_eq!(g.players[0].library.len(), n - 3);
    assert_eq!(g.players[0].graveyard.len(), 3);
    assert_eq!(life(&g), vec![43, 40]);
}

#[test]
fn airship_crash_hits_fliers_artifacts_and_enchantments_or_cycles() {
    let mut g = game2();
    let hawk = put(&mut g, 1, "Suntail Hawk");
    let ring = put(&mut g, 1, "Sol Ring");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let aura = put(&mut g, 1, "Seam Rip");
    let c = hand(&mut g, 0, "Airship Crash");
    act(&mut g, Action::Cast(c));
    let l = object_targets(&g);
    assert!([hawk, ring, aura].iter().all(|x| l.contains(x)) && !l.contains(&bears));
    cast_target(&mut g, hawk);
    assert_eq!(g.obj(hawk).zone, Zone::Graveyard);

    let c = hand(&mut g, 0, "Airship Crash");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn gysahl_greens_makes_a_bird_twice() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Gysahl Greens");
    cast_with(&mut g, s, first);
    let bird = tokens(&g, 0, "Bird")[0];
    assert_eq!(g.colors_of(bird), [false, false, false, false, true]);
    let plains = hand(&mut g, 0, "Plains");
    act(&mut g, Action::PlayLand(plains));
    settle(&mut g);
    assert_eq!((g.power(bird), g.toughness(bird)), (3, 2));
    act(&mut g, Action::CastFlashback(s));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Bird").len(), 2);
    assert_eq!(g.obj(s).zone, Zone::Exile);
}

#[test]
fn lunatic_pandora_surveils_then_destroys() {
    let mut g = game2();
    let p = put(&mut g, 0, "Lunatic Pandora");
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Activate(p, 0));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
    g.objects[p.0 as usize].tapped = false;
    let ring = put(&mut g, 1, "Sol Ring");
    let mine = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(p, 1));
    let l = object_targets(&g);
    assert!(l.contains(&ring) && l.contains(&mine) && l.iter().all(|&x| !g.types_of(x).land));
    cast_target(&mut g, ring);
    assert_eq!(
        (g.obj(ring).zone, g.obj(p).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
}

#[test]
fn gongaga_enters_tapped_for_red_or_green() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Gongaga, Reactor Town");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    g.objects[l.0 as usize].tapped = false;
    assert_eq!(taps_for(&mut g, l), [false, false, false, true, true]);
}

#[test]
fn salvation_engine_leads_artifact_creatures_and_returns_one() {
    let mut g = game2();
    let e = put(&mut g, 0, "Salvation Engine");
    let thopter = put(&mut g, 0, "Ornithopter");
    let theirs = put(&mut g, 1, "Ornithopter");
    let bear = put(&mut g, 0, "Gigantosaurus");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    graveyard(&mut g, 0, "Lightning Bolt");
    graveyard(&mut g, 1, "Sol Ring");
    assert_eq!((g.power(thopter), g.toughness(thopter)), (2, 4));
    assert_eq!((g.power(theirs), g.power(bear)), (0, 10));
    crew_with(&mut g, e, 0, bear);
    assert_eq!((g.power(e), g.toughness(e)), (6, 10), "other artifact creatures");
    declare(&mut g, &[e]);
    assert_eq!(object_targets(&g), vec![ring]);
    assert!(g.legal_actions().contains(&Action::No), "up to one");
    cast_target(&mut g, ring);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
}

#[test]
fn voyager_glidecar_flies_when_three_creatures_tap() {
    let mut g = game2();
    let car = hand(&mut g, 0, "Voyager Glidecar");
    let mut scried = false;
    cast_with(&mut g, car, |g| {
        scried |= matches!(g.decision, Some(Decision::Scry { .. }));
        first(g)
    });
    assert!(scried);
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(car, 0, a)),
        "only two creatures"
    );
    let c = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(car, 0, a));
    run(&mut g, |g| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(_)))
            .unwrap_or(l[0])
    });
    assert!([a, b, c].iter().all(|&x| g.obj(x).tapped));
    assert!(g.types_of(car).creature && g.types_of(car).artifact);
    assert!(g.keywords(car).has(Keywords::FLYING));
    assert_eq!((g.power(car), g.toughness(car)), (3, 4));
    advance(&mut g, |g| g.turn == 4);
    assert!(!g.types_of(car).creature);
    assert_eq!(g.obj(car).counters, 1, "the counter stays");
    assert!(!g.keywords(car).has(Keywords::FLYING));
}

#[test]
fn debris_beetle_drains_each_opponent_for_three() {
    let mut g = multi(4);
    let b = hand(&mut g, 0, "Debris Beetle");
    cast_with(&mut g, b, first);
    assert_eq!(life(&g), vec![43, 37, 37, 37], "you gain 3 once");
    let bears = put(&mut g, 0, "Grizzly Bears");
    crew_with(&mut g, b, 0, bears);
    assert_eq!((g.power(b), g.toughness(b)), (6, 6));
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
}

/// Lets the enters trigger of the permanent spell `id` ask for its target.
fn cast_until_target(g: &mut Game, id: ObjId) {
    act(g, Action::Cast(id));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, Action::PassPriority);
    }
}

#[test]
fn detention_chariot_holds_its_prisoner() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 1, "Seam Rip");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Detention Chariot");
    cast_until_target(&mut g, c);
    let l = object_targets(&g);
    assert!(l.contains(&ring) && l.contains(&theirs) && l.len() == 2);
    cast_target(&mut g, theirs);
    assert_eq!(g.obj(theirs).zone, Zone::Exile);
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(c, 0, mine)),
        "crew 3 with power 2"
    );
    let bear = put(&mut g, 0, "Ordinary Bear");
    crew_with(&mut g, c, 0, bear);
    murder(&mut g, c, first);
    assert_eq!(
        (g.obj(theirs).zone, g.obj(theirs).controller),
        (Zone::Battlefield, 1)
    );

    let mut g = game2();
    let c = hand(&mut g, 0, "Detention Chariot");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 1));
    settle(&mut g);
    assert_eq!((g.obj(c).zone, hand_len(&g, 0)), (Zone::Graveyard, n));
}

#[test]
fn scrounging_skyray_grows_with_each_discard() {
    let mut g = game2();
    let s = put(&mut g, 0, "Scrounging Skyray");
    let other = hand(&mut g, 0, "Scrounging Skyray");
    act(&mut g, Action::Activate(other, 0));
    settle(&mut g);
    assert_eq!(g.obj(other).zone, Zone::Graveyard);
    assert_eq!(g.obj(s).counters, 1, "cycling discards a card");
    // Two cards at once: one trigger, two counters.
    let study = hand(&mut g, 0, "Careful Study");
    cast_with(&mut g, study, first);
    assert_eq!(g.obj(s).counters, 3);
    let theirs = hand(&mut g, 1, "Scrounging Skyray");
    let extra = hand_len(&g, 0) as i32 - 7;
    advance(&mut g, |g| g.turn == 4 && g.pending == Pending::Priority(1));
    assert_eq!(hand_len(&g, 0), 7);
    assert_eq!(
        g.obj(s).counters,
        3 + extra,
        "the discard down to hand size counts too"
    );
    act(&mut g, Action::Activate(theirs, 0));
    settle(&mut g);
    assert_eq!(g.obj(s).counters, 3 + extra, "an opponent's discard");
}

#[test]
fn wretched_doll_surveils() {
    let mut g = game2();
    let d = put(&mut g, 0, "Wretched Doll");
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Activate(d, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        l.iter().copied().find(|&a| a == Action::No).unwrap_or(l[0])
    });
    assert_eq!(g.obj(bolt).zone, Zone::Library, "you may keep it");
    assert!(g.obj(d).tapped);
    g.objects[d.0 as usize].tapped = false;
    act(&mut g, Action::Activate(d, 0));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
}

#[test]
fn cloudspire_skycycle_distributes_two_counters() {
    for two in [false, true] {
        let mut g = game2();
        let bears = put(&mut g, 0, "Grizzly Bears");
        let ship = put(&mut g, 0, "Fire Nation Warship");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Cloudspire Skycycle");
        cast_until_target(&mut g, c);
        let l = object_targets(&g);
        assert!(l.contains(&bears) && l.contains(&ship));
        assert!(!l.contains(&c) && !l.contains(&theirs), "other ones you control");
        assert!(!g.legal_actions().contains(&Action::No), "one or two");
        act(&mut g, Action::Target(Target::Object(bears)));
        assert!(!object_targets(&g).contains(&bears), "two different targets");
        act(
            &mut g,
            if two {
                Action::Target(Target::Object(ship))
            } else {
                Action::No
            },
        );
        settle(&mut g);
        let want = if two { (1, 1) } else { (2, 0) };
        assert_eq!((g.obj(bears).counters, g.obj(ship).counters), want);
    }
}

#[test]
fn lotusguard_disciple_protects_a_creature_or_vehicle() {
    let mut g = game2();
    let ship = put(&mut g, 0, "Fire Nation Warship");
    let ring = put(&mut g, 0, "Sol Ring");
    let l = hand(&mut g, 0, "Lotusguard Disciple");
    cast_until_target(&mut g, l);
    let t = object_targets(&g);
    assert!(t.contains(&ship) && t.contains(&l) && !t.contains(&ring));
    cast_target(&mut g, l);
    let k = g.keywords(l);
    assert!(k.has(Keywords::LIFELINK) && k.has(Keywords::INDESTRUCTIBLE));
    murder(&mut g, l, first);
    assert_eq!(g.obj(l).zone, Zone::Battlefield);
    advance(&mut g, |g| g.turn == 4);
    assert!(!g.keywords(l).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn spectral_interference_taxes_an_artifact_or_creature_spell() {
    for pays in [true, false] {
        let mut g = game2();
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let s = hand(&mut g, 0, "Spectral Interference");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(1)));
        assert!(
            !g.legal_actions().contains(&Action::Cast(s)),
            "not an instant spell"
        );
        settle(&mut g);
        let ring = hand(&mut g, 0, "Sol Ring");
        act(&mut g, Action::Cast(ring));
        act(&mut g, Action::Cast(s));
        act(&mut g, Action::Target(Target::Object(ring)));
        run(&mut g, if pays { yes_or_first } else { no_or_first });
        let want = if pays { Zone::Battlefield } else { Zone::Graveyard };
        assert_eq!(g.obj(ring).zone, want);
    }
}

#[test]
fn maximum_overdrive_leaves_only_the_counter() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Maximum Overdrive");
    act(&mut g, Action::Cast(m));
    cast_target(&mut g, bears);
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 3));
    assert!(g.keywords(bears).has(Keywords::DEATHTOUCH));
    murder(&mut g, bears, first);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "indestructible");
    advance(&mut g, |g| g.turn == 4);
    assert!(!g.keywords(bears).has(Keywords::DEATHTOUCH) && !g.keywords(bears).has(Keywords::INDESTRUCTIBLE));
    assert_eq!(g.power(bears), 3);
}

#[test]
fn hazard_of_the_dunes_exhausts_once() {
    let mut g = game2();
    let h = put(&mut g, 0, "Hazard of the Dunes");
    act(&mut g, Action::Activate(h, 0));
    settle(&mut g);
    assert_eq!((g.power(h), g.toughness(h)), (7, 7));
    turn_of(&mut g, 5, 0);
    assert!(
        !g.legal_actions().contains(&Action::Activate(h, 0)),
        "only once, ever"
    );
}

#[test]
fn veloheart_bike_gains_life_taps_for_mana_and_rides() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Veloheart Bike");
    cast_with(&mut g, b, first);
    assert_eq!(life(&g), vec![42, 40]);
    assert_eq!(taps_for(&mut g, b), [true; 5]);
    let bears = put(&mut g, 0, "Grizzly Bears");
    crew_with(&mut g, b, 0, bears);
    assert_eq!((g.power(b), g.toughness(b)), (4, 2));
}

#[test]
fn ticket_tortoise_checks_every_opponents_lands() {
    for behind in [false, true] {
        let mut g = game_with(4, 3);
        if behind {
            put(&mut g, 2, "Plains");
        }
        let t = hand(&mut g, 0, "Ticket Tortoise");
        cast_with(&mut g, t, first);
        let made: Vec<usize> = (0..4).map(|p| tokens(&g, p, "Treasure").len()).collect();
        assert_eq!(made, vec![usize::from(behind), 0, 0, 0]);
    }
}

#[test]
fn stromkirk_noble_slips_past_humans_and_grows() {
    let mut g = multi(4);
    let n = put(&mut g, 0, "Stromkirk Noble");
    let human = put(&mut g, 2, "Kargan Dragonrider");
    let elf = put(&mut g, 2, "Elvish Warrior");
    let other = put(&mut g, 1, "Stromkirk Noble");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::AttackPlayer(n, 2));
    act(&mut g, Action::FinishAttacks);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        step(&mut g);
    }
    assert_eq!(g.pending, Pending::DeclareBlockers(2));
    let l = g.legal_actions();
    assert!(
        l.contains(&Action::Block {
            blocker: elf,
            attacker: n
        }) && !l.contains(&Action::Block {
            blocker: human,
            attacker: n
        })
    );
    act(&mut g, Action::FinishBlocks);
    while g.step != Step::Main2 {
        step(&mut g);
    }
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    assert_eq!((g.obj(n).counters, g.obj(other).counters), (1, 0));
}

#[test]
fn twinblade_paladin_grows_and_strikes_twice_at_25_life() {
    let mut g = game2();
    g.players[0].life = 22;
    let p = put(&mut g, 0, "Twinblade Paladin");
    let bears = put(&mut g, 1, "Grizzly Bears");
    assert!(!g.keywords(p).has(Keywords::DOUBLE_STRIKE));
    let m = hand(&mut g, 0, "Moment of Craving");
    act(&mut g, Action::Cast(m));
    cast_target(&mut g, bears);
    assert_eq!((g.players[0].life, g.obj(p).counters), (24, 1));
    assert!(!g.keywords(p).has(Keywords::DOUBLE_STRIKE), "24 life");
    g.players[0].life = 25;
    assert!(g.keywords(p).has(Keywords::DOUBLE_STRIKE));
    attack(&mut g, &[p]);
    assert_eq!(life(&g), vec![25, 32]);
}

#[test]
fn prayer_of_binding_exiles_up_to_one_and_gains_two() {
    for take in [true, false] {
        let mut g = game2();
        let ring = put(&mut g, 1, "Sol Ring");
        let p = hand(&mut g, 0, "Prayer of Binding");
        cast_until_target(&mut g, p);
        assert_eq!(object_targets(&g), vec![ring]);
        act(
            &mut g,
            if take {
                Action::Target(Target::Object(ring))
            } else {
                Action::No
            },
        );
        settle(&mut g);
        assert_eq!(g.obj(ring).zone == Zone::Exile, take);
        assert_eq!(life(&g), vec![42, 40]);
        g.move_card(p, Zone::Graveyard);
        act(&mut g, Action::PassPriority);
        settle(&mut g);
        assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    }
}

#[test]
fn deadly_riposte_hits_a_tapped_creature() {
    let mut g = game2();
    let up = put(&mut g, 1, "Grizzly Bears");
    let r = hand(&mut g, 0, "Deadly Riposte");
    assert!(!g.legal_actions().contains(&Action::Cast(r)), "nothing is tapped");
    let down = put(&mut g, 1, "Ordinary Bear");
    g.objects[down.0 as usize].tapped = true;
    act(&mut g, Action::Cast(r));
    assert_eq!(object_targets(&g), vec![down], "not {up:?}");
    cast_target(&mut g, down);
    assert_eq!(g.obj(down).damage, 3);
    assert_eq!(life(&g), vec![42, 40]);
}

#[test]
fn moment_of_craving_shrinks_and_gains() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Ordinary Bear");
    let m = hand(&mut g, 0, "Moment of Craving");
    act(&mut g, Action::Cast(m));
    cast_target(&mut g, bear);
    assert_eq!((g.power(bear), g.toughness(bear)), (2, 3));
    assert_eq!(life(&g), vec![42, 40]);
    advance(&mut g, |g| g.turn == 4);
    assert_eq!((g.power(bear), g.toughness(bear)), (4, 5));
}

#[test]
fn kindled_fury_strikes_first() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let k = hand(&mut g, 0, "Kindled Fury");
    act(&mut g, Action::Cast(k));
    cast_target(&mut g, bears);
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 2));
    assert!(g.keywords(bears).has(Keywords::FIRST_STRIKE));
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(g.power(bears), 2);
    assert!(!g.keywords(bears).has(Keywords::FIRST_STRIKE));
}

#[test]
fn driver_of_the_dead_brings_back_a_small_creature() {
    let mut g = game2();
    let d = put(&mut g, 0, "Driver of the Dead");
    let small = graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Ordinary Bear");
    graveyard(&mut g, 0, "Sol Ring");
    graveyard(&mut g, 1, "Grizzly Bears");
    murder(&mut g, d, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert_eq!(object_targets(g), vec![small]);
        }
        first(g)
    });
    assert_eq!(
        (g.obj(small).zone, g.obj(small).controller),
        (Zone::Battlefield, 0)
    );
}

#[test]
fn kargan_dragonrider_flies_beside_a_dragon() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kargan Dragonrider");
    put(&mut g, 1, "Shivan Dragon");
    assert!(!g.keywords(k).has(Keywords::FLYING), "an opponent's Dragon");
    let d = put(&mut g, 0, "Shivan Dragon");
    assert!(g.keywords(k).has(Keywords::FLYING));
    g.move_card(d, Zone::Graveyard);
    assert!(!g.keywords(k).has(Keywords::FLYING));
}

#[test]
fn enraged_flamecaster_hits_all_three_opponents() {
    let mut g = multi(4);
    put(&mut g, 0, "Enraged Flamecaster");
    let bear = hand(&mut g, 0, "Ordinary Bear");
    cast_with(&mut g, bear, first);
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
}

#[test]
fn sizzling_changeling_lasts_through_three_opponents_turns() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Sizzling Changeling");
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    murder(&mut g, c, first);
    for turn in 4..=7 {
        advance(&mut g, |g| g.turn == turn && g.pending == Pending::Priority(0));
        assert!(g.legal_actions().contains(&Action::Cast(bolt)), "turn {turn}");
    }
    assert_eq!(g.active, 0, "turn 7 is your next turn");
    advance(&mut g, |g| g.turn == 8 && g.pending == Pending::Priority(0));
    assert!(
        !g.legal_actions().contains(&Action::Cast(bolt)),
        "it ended with that turn"
    );
}

/// Casts `card` for its warp cost, answering with the first legal action.
fn cast_warp(g: &mut Game, card: ObjId) {
    act(g, Action::CastAlternative(card));
    settle(g);
    assert_eq!(g.obj(card).zone, Zone::Battlefield);
}

/// A warped `card` is exiled at the next end step and castable from exile on a later turn.
fn warp_ends(g: &mut Game, card: ObjId) {
    while g.step != Step::Cleanup && g.obj(card).zone == Zone::Battlefield {
        step(g);
    }
    assert_eq!((g.step, g.obj(card).zone), (Step::End, Zone::Exile));
    turn_of(g, g.turn + 2, 0);
    assert!(g.legal_actions().contains(&Action::Cast(card)));
}

#[test]
fn eusocial_engineering_makes_a_robot_for_each_of_your_lands_and_warps() {
    let mut g = game2();
    let e = hand(&mut g, 0, "Eusocial Engineering");
    cast_warp(&mut g, e);
    assert!(tokens(&g, 0, "Robot").is_empty());
    let l = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    let r = tokens(&g, 0, "Robot");
    assert_eq!(r.len(), 1);
    assert_eq!((g.power(r[0]), g.toughness(r[0])), (2, 2));
    assert!(g.types_of(r[0]).artifact && g.types_of(r[0]).creature);
    assert_eq!(g.colors_of(r[0]), [false; 5]);
    warp_ends(&mut g, e);
    assert_eq!(tokens(&g, 0, "Robot").len(), 1, "the Robot stays");
    // Cast for its mana cost it stays, and an opponent's land doesn't trigger it.
    let mut g = game2();
    let e = hand(&mut g, 0, "Eusocial Engineering");
    cast_with(&mut g, e, first);
    turn_of(&mut g, 4, 1);
    let l = hand(&mut g, 1, "Forest");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!(g.obj(e).zone, Zone::Battlefield);
    assert!((0..2).all(|p| tokens(&g, p, "Robot").is_empty()));
}

#[test]
fn knight_luminary_brings_a_white_human_soldier_and_warps() {
    for warp in [true, false] {
        let mut g = game2();
        let k = hand(&mut g, 0, "Knight Luminary");
        if warp {
            cast_warp(&mut g, k);
        } else {
            cast_with(&mut g, k, first);
        }
        let s: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
        assert_eq!(s.len(), 1);
        assert_eq!((g.power(s[0]), g.toughness(s[0])), (1, 1));
        assert_eq!(g.colors_of(s[0]), [true, false, false, false, false]);
        assert!(g.has_subtype(s[0], "Human") && g.has_subtype(s[0], "Soldier"));
        if warp {
            warp_ends(&mut g, k);
        } else {
            turn_of(&mut g, 4, 1);
            assert_eq!(g.obj(k).zone, Zone::Battlefield);
        }
        assert_eq!(g.obj(s[0]).zone, Zone::Battlefield);
    }
}
