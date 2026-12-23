//! Cards push 3, desktop lane D12. Scripts in src/scripts/w3_d12.rs. Helpers copied from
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

/// Answers with `want`'s targets, else Yes, else the first legal action.
fn yes_pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut aim = pick(want);
    move |g: &Game| match aim(g) {
        a @ Action::Target(_) => a,
        _ => yes_or_first(g),
    }
}

/// Attacks player 1 with `attackers`, leaving the attack triggers unresolved.
fn attack(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

/// Plays on to the second main phase with no blocks, answering targets and decisions with `f`.
fn to_main2(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() || !g.triggered.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Activates ability `n` of `id` (its costs payable now), answering with `f`, and resolves it.
fn activate_with(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn counters(g: &Game, id: ObjId) -> i32 {
    g.obj(id).counters
}

/// `name` on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    assert_eq!(g.players[p].library.last(), Some(&c));
    c
}

/// Passes until a free cast is offered, then casts the card offered (or declines) and resolves.
fn free_cast(g: &mut Game, take: bool) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::FreeCast(_)) {
        guard += 1;
        assert!(guard < 50, "no free cast: {:?}", g.pending);
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            yes_or_first(g)
        };
        act(g, a);
    }
    let cast = g
        .legal_actions()
        .into_iter()
        .find(|&a| a != Action::PassPriority)
        .expect("a card to cast");
    act(g, if take { cast } else { Action::PassPriority });
    settle(g);
}

/// It's the opponent's main phase and they cast `name`, aiming at `at`; you have priority.
fn opponent_casts(g: &mut Game, name: &str, at: &[Target]) -> ObjId {
    turn_of(g, 4, 1);
    let c = hand(g, 1, name);
    act(g, Action::Cast(c));
    for &t in at {
        act(g, Action::Target(t));
    }
    act(g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    c
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

#[test]
fn every_lane_w3_d12_card_is_supported() {
    // Parked (each needs a bolt-core piece or a new token), one line per card:
    // Lorehold Archivist: no condition for three or more artifact and/or creature cards in your graveyard (GrPdCreatureCardsInYourGraveyardAtLeast counts creatures only).
    // Dawn's Reflection: enchanted_land_extra_any adds one mana, not two in any combination.
    // Frodo, Adventurous Hobbit: needs target-player choice for Partner with (no hard-wired "you"); and no "if this is your Ring-bearer and the Ring has tempted you two or more times" check in an effect.
    // The Sword of Kahless: no Pick for a creature card with either of two subtypes (SubtypesAny takes noncreature Warrior cards too; LpPaSubtypeCreature has one subtype).
    // Spectral Arcanist: no cast from any graveyard with mana value at most a permanent count.
    // Scriv, the Obligator: token "Contract, a white Aura enchantment with enchant creature and 'Whenever enchanted creature attacks, it gets +2/+0 until end of turn if it's attacking one of your opponents. Otherwise, its controller loses 2 life.'", and no such trigger.
    // Endless Sands: no return of every creature card exiled with the source under its owner's control (ReturnExiledWithSourceDecayed is under yours, with decayed).
    // Nightmare Shepherd: no "exile the creature that died; if you do, create a copy that's 1/1 and a Nightmare too".
    // Rose Tyler: no +1/+1 per time counter on itself, and no count of suspended cards and permanents with time counters.
    // Urge to Feed: no "tap any number of untapped Vampires, then a +1/+1 counter on each" (only Guild Summit's draw).
    // Bruse Tarl, Roving Rancher: no exile of the top card that makes an ox_2_2_white token for a land, else may be cast (not played) until the end of your next turn.
    // Space Beleren: no space sculptor (sectors).
    // Spot, Felis catus: no "another nontoken legendary permanent you control enters" trigger.
    // Thieving Varmint: no mana spendable only on spells you don't own.
    // Storm Fleet Negotiator: no parley as an attack trigger counting nonland cards; token "Map, a colorless artifact with '{1}, {T}, Sacrifice this token: Target creature you control explores. Activate only as a sorcery.'"
    // Whiplash Trap: no alternative cost gated on an opponent's creatures entered this turn.
    // Redemptor Dreadnought: no optional additional cost of exiling a creature card from your graveyard, linked to the permanent.
    // Love on the Battlefield: no "attack with exactly two creatures" trigger that remembers those creatures.
    // Next of Kin: no creature from hand or the command zone with lesser mana value, nor its delayed return attached.
    // The War Games: no goad for as long as the source remains, no counters on every Warrior, no exile of all Warriors.
    // Jace, Mirror Mage: no nonlegendary token copy of the source with starting loyalty 1, no loyalty loss by the drawn card's mana value.
    // Salt Road Ambushers: no megamorph counter, no "another permanent you control is turned face up" trigger.
    // Peri Brown: no convoke for the first historic spell each turn.
    // Missy: no return face down as a 2/2 Cyberman artifact creature, no draw-and-chaos villainous choice.
    // Queen Mother Ramonda: no "creatures with power 2 or less can't attack you" while you're the monarch.
    // Lone Revenant: no "you control no other creatures" condition.
    // Djinn Illuminatus: no granted replicate.
    // Breaching Leviathan: no tap-and-freeze of all nonblue creatures.
    // Ghired's Belligerence: no X damage divided without Crackle-style doubling, nor a death watch on the creatures dealt damage this way.
    // Heavenly Blademaster: LpFEffect::AttachAnyNumberToSlot needs a slot, and an enters trigger doesn't fill a triggering slot with the source itself.
    // Elderwood Scion: no discount for your spells that target it (the tax half exists: targeted_tax).
    // Grazilaxx, Illithid Scholar: no "a creature you control becomes blocked" trigger for creatures other than the source.
    // Shifting Sliver: no "can't be blocked except by [subtype]" for a subtype.
    // Dimir Spybug: no surveil-only trigger (YouScryOrSurveil fires on scry too).
    // Nicol Bolas, the Ravager: no creature-or-planeswalker graveyard target filter, no exile of all but the bottom card of a library.
    // Fluctuator: no discount for cycling abilities only.
    // Marcus, Mutant Mayor: no "draw if that creature has a +1/+1 counter, else put one on it" for the creature that hit.
    // Taigam, Sidisi's Hand: no "exile X cards from your graveyard" activation cost.
    // Sabin, Master Monk: no blitz with an added discard, nor cast from the graveyard for its blitz cost.
    // Bounty of the Luxa: no "remove all flood counters; if none were removed, ..., otherwise add mana".
    // Wickersmith's Tools: no trigger for -1/-1 counters put on any creature; token "Scarecrow, a 2/2 colorless artifact creature" (X, tapped, by its charge counters).
    // Éomer, King of Rohan: no "enters with a counter for each other Human you control", no target player becomes the monarch.
    // Exocrine: no X damage to each player and each other creature.
    // Grishnákh, Brash Instigator: no reflexive target limited by the amassed Army's power.
    // Galadriel, Elven-Queen: no "another Elf entered this turn" condition, no dominion-or-guidance vote.
    // Mystic Barrier: no direction chosen again each upkeep (Pramikon chooses once, as it enters).
    // Ruination: no destroy all nonbasic lands.
    // Mocking Doppelganger: no copy exception adding "other creatures with the same name are goaded".
    // Migratory Greathorn: no mutate.
    // Discovery // Dispersal: no "each opponent returns their greatest mana value nonland permanent, then discards".
    // Vindictive Lich: a modal trigger offers modes needing more different target players than there are opponents (trigger_can_target passes any player slot).
    // Secrets of the Dead: no "you cast a spell from your graveyard" trigger (LpPbYouCastNotFromHand is any zone but hand).
    // Wasitora, Nekoru Queen: no "if the player can't sacrifice" branch; token "Cat Dragon, a 3/3 black, red, and green creature with flying".
    // Spectral Deluge: no bounce of opponents' creatures with toughness at most your Islands.
    // Ao, the Dawn Sky: no "any number of nonland permanents with total mana value 4 or less from the top seven", no counters on each creature or Vehicle.
    // Runic Repetition: no target in exile.
    // Inquisitorial Rosette: token "Astartes Warrior, a 2/2 white creature with vigilance", created attacking.
    // Endurance Bobblehead: no "up to X targets" with X the number of a subtype you control.
    // Captain Mar-Vell, Space-Born: no flash for all spells only while an opponent has cast a spell this turn.
    // Sparkshaper Visionary: no planeswalkers becoming creatures with a granted combat-damage trigger.
    // Bess, Soul Nourisher: no base power and toughness 1/1 trigger or pump.
    // Kalamax, the Stormsire: no "your first instant spell each turn" trigger, no "you copy an instant spell" trigger.
    // Primeval Spawn: no "if it wasn't cast or no mana was spent, exile it instead", no cast of any number with total mana value 10 or less.
    // Estinien Varlineau: no count of opponents dealt combat damage by the source or a Dragon this turn.
    // Aerial Surveyor: at more than two seats "defending player controls more lands than you" is checked against any opponent (OpponentControlsMoreLands on an attack trigger, with or without MpPcRole::ThatPlayer).
    for name in bolt_cards::scripts::W3_D12_SCRIPTED {
        supported(name);
    }
}

#[test]
fn sanitarium_skeleton_returns_from_the_graveyard_only() {
    let mut g = game2();
    let s = graveyard(&mut g, 0, "Sanitarium Skeleton");
    let field = put(&mut g, 0, "Sanitarium Skeleton");
    assert!(!can(&g, Action::Activate(field, 0)), "not from the battlefield");
    activate_with(&mut g, s, 0, first);
    assert_eq!(g.obj(s).zone, Zone::Hand);
    assert_eq!(g.obj(field).zone, Zone::Battlefield);
}

#[test]
fn somberwald_beastmaster_makes_three_deathtouch_tokens() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Somberwald Beastmaster");
    cast_with(&mut g, c, first);
    let wolf = tokens(&g, 0, "Wolf");
    let beasts = tokens(&g, 0, "Beast");
    assert_eq!((wolf.len(), beasts.len()), (1, 2));
    assert_eq!((g.power(wolf[0]), g.toughness(wolf[0])), (2, 2));
    let mut sizes: Vec<_> = beasts.iter().map(|&b| (g.power(b), g.toughness(b))).collect();
    sizes.sort();
    assert_eq!(sizes, [(3, 3), (4, 4)]);
    for t in wolf.into_iter().chain(beasts) {
        assert_eq!(g.colors_of(t), [false, false, false, false, true]);
        assert!(g.keywords(t).has(Keywords::DEATHTOUCH));
    }
    assert!(!g.keywords(bears).has(Keywords::DEATHTOUCH), "not a token");
    assert!(!g.keywords(c).has(Keywords::DEATHTOUCH), "nor the Beastmaster");
}

#[test]
fn where_ancients_tread_deals_five_for_a_big_creature() {
    let mut g = game2();
    put(&mut g, 0, "Where Ancients Tread");
    let small = hand(&mut g, 0, "Alpine Grizzly");
    cast_with(&mut g, small, yes_pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), [40, 40], "power 4");
    let big = hand(&mut g, 0, "Colossal Dreadmaw");
    cast_with(&mut g, big, yes_pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), [40, 35]);
    let big = hand(&mut g, 0, "Colossal Dreadmaw");
    let mut aim = pick(vec![Target::Player(1)]);
    cast_with(&mut g, big, |g| match aim(g) {
        a @ Action::Target(_) => a,
        _ => no_or_first(g),
    });
    assert_eq!(life(&g), [40, 35], "you may");
}

#[test]
fn angel_of_flight_alabaster_returns_a_spirit_card_each_upkeep() {
    let mut g = game2();
    put(&mut g, 0, "Angel of Flight Alabaster");
    let spirit = graveyard(&mut g, 0, "Silent Observer");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Silent Observer");
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(spirit).zone, Zone::Graveyard, "your upkeep only");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(spirit).zone, Zone::Hand);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
}

#[test]
fn experiment_one_evolves_and_regenerates() {
    let mut g = game2();
    let e = put(&mut g, 0, "Experiment One");
    for (name, n) in [
        ("Memnite", 0),
        ("Grizzly Bears", 1),
        ("Runeclaw Bear", 1),
        ("Alpine Grizzly", 2),
    ] {
        assert!(!can(&g, Action::Activate(e, 0)), "fewer than two counters");
        let c = hand(&mut g, 0, name);
        cast_with(&mut g, c, first);
        assert_eq!(counters(&g, e), n, "after {name}");
    }
    activate_with(&mut g, e, 0, first);
    assert_eq!(counters(&g, e), 0);
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![Target::Object(e)]));
    assert_eq!(g.obj(e).zone, Zone::Battlefield, "regenerated");
    assert!(g.obj(e).tapped);
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![Target::Object(e)]));
    assert_eq!(g.obj(e).zone, Zone::Graveyard, "one shield only");
}

#[test]
fn dreadbringer_lampads_grants_intimidate_for_each_enchantment() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Runeclaw Bear");
    let l = hand(&mut g, 0, "Dreadbringer Lampads");
    cast_with(&mut g, l, pick(vec![Target::Object(a)]));
    assert!(g.keywords(a).has(Keywords::INTIMIDATE), "it sees itself enter");
    let c = hand(&mut g, 0, "Memnite");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert!(!g.keywords(b).has(Keywords::INTIMIDATE), "not an enchantment");
    let e = hand(&mut g, 0, "Where Ancients Tread");
    cast_with(&mut g, e, pick(vec![Target::Object(b)]));
    assert!(g.keywords(b).has(Keywords::INTIMIDATE));
    advance(&mut g, |g| g.active == 1);
    assert!(!g.keywords(a).has(Keywords::INTIMIDATE) && !g.keywords(b).has(Keywords::INTIMIDATE));
}

#[test]
fn chromanticore_as_a_creature_and_bestowed() {
    let all = Keywords::FLYING
        .with(Keywords::FIRST_STRIKE)
        .with(Keywords::VIGILANCE)
        .with(Keywords::TRAMPLE)
        .with(Keywords::LIFELINK);
    let mut g = game2();
    let c = hand(&mut g, 0, "Chromanticore");
    cast_with(&mut g, c, first);
    assert!(g.types_of(c).creature && g.keywords(c).has(all));
    assert_eq!(tapped_lands(&g, 0), 5);

    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Chromanticore");
    act(&mut g, Action::CastAlternative(c));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(tapped_lands(&g, 0), 7);
    assert!(!g.types_of(c).creature, "an Aura while attached");
    assert_eq!((g.power(bears), g.toughness(bears)), (6, 6));
    assert!(g.keywords(bears).has(all));
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert!(g.types_of(c).creature, "a creature again");
    assert_eq!((g.power(c), g.toughness(c)), (4, 4));
}

#[test]
fn aethersnatch_takes_a_creature_spell_and_redirects_a_bolt() {
    let mut g = game2();
    let bears = opponent_casts(&mut g, "Grizzly Bears", &[]);
    let a = hand(&mut g, 0, "Aethersnatch");
    cast_with(&mut g, a, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears).controller, 0);

    let mut g = game2();
    let bolt = opponent_casts(&mut g, "Lightning Bolt", &[Target::Player(0)]);
    let a = hand(&mut g, 0, "Aethersnatch");
    cast_with(&mut g, a, pick(vec![Target::Object(bolt), Target::Player(1)]));
    assert_eq!(life(&g), [40, 37]);
    assert!(g.players[1].graveyard.contains(&bolt), "its owner's graveyard");
}

#[test]
fn hidden_nursery_discovers_four_as_a_sorcery() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Hidden Nursery");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    for take in [true, false] {
        let mut g = game2();
        let n = put(&mut g, 0, "Hidden Nursery");
        let bears = on_top(&mut g, 0, "Grizzly Bears");
        let big = on_top(&mut g, 0, "Colossal Dreadmaw");
        act(&mut g, Action::Activate(n, 0));
        assert_eq!(g.obj(n).zone, Zone::Graveyard);
        free_cast(&mut g, take);
        assert_eq!(
            g.obj(bears).zone,
            if take { Zone::Battlefield } else { Zone::Hand }
        );
        assert_eq!(g.obj(big).zone, Zone::Library, "mana value 6");
        assert_eq!(tapped_lands(&g, 0), 5);
    }
    let mut g = game2();
    let n = put(&mut g, 0, "Hidden Nursery");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    assert!(!can(&g, Action::Activate(n, 0)), "sorcery speed");
}

#[test]
fn strategic_planning_keeps_one_of_three() {
    let mut g = game2();
    let four = on_top(&mut g, 0, "Memnite");
    let a = on_top(&mut g, 0, "Grizzly Bears");
    let b = on_top(&mut g, 0, "Sol Ring");
    let c = on_top(&mut g, 0, "Murder");
    let s = hand(&mut g, 0, "Strategic Planning");
    cast_with(&mut g, s, |g| {
        let l = g.legal_actions();
        assert_eq!(l.len(), 3, "one of the three, and not none: {l:?}");
        Action::Pick(b)
    });
    assert_eq!(g.obj(b).zone, Zone::Hand);
    assert_eq!((g.obj(a).zone, g.obj(c).zone), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!(g.obj(four).zone, Zone::Library);
}

#[test]
fn stirring_wildwood_is_a_3_4_reach_creature_for_the_turn() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Stirring Wildwood");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    let w = put(&mut g, 0, "Stirring Wildwood");
    activate_with(&mut g, w, 0, first);
    assert!(g.types_of(w).creature && g.types_of(w).land);
    assert_eq!((g.power(w), g.toughness(w)), (3, 4));
    assert!(g.keywords(w).has(Keywords::REACH) && g.has_subtype(w, "Elemental"));
    assert_eq!(g.colors_of(w), [true, false, false, false, true]);
    assert!(!g.types_of(l).creature, "only the one activated");
    advance(&mut g, |g| g.active == 1);
    assert!(!g.types_of(w).creature && g.types_of(w).land);
}

#[test]
fn forum_of_amity_taps_for_two_colors_and_surveils() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Forum of Amity");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    for (answer, zone) in [(Action::Yes, Zone::Graveyard), (Action::No, Zone::Library)] {
        let mut g = game2();
        let f = put(&mut g, 0, "Forum of Amity");
        let top = on_top(&mut g, 0, "Grizzly Bears");
        activate_with(&mut g, f, 0, |_| answer);
        assert_eq!(g.obj(top).zone, zone);
        assert!(g.obj(f).tapped);
        let f = put(&mut g, 0, "Forum of Amity");
        g.manual_mana[0] = true;
        assert!(!can(&g, Action::TapForMana(f, 1)), "no blue");
        act(&mut g, Action::TapForMana(f, 2));
        assert!(g.players[0].pool[0].colors[2]);
    }
}

#[test]
fn heralds_of_tzeentch_cascades_into_a_cheaper_spell() {
    for take in [true, false] {
        let mut g = game2();
        let bears = on_top(&mut g, 0, "Grizzly Bears");
        let five = on_top(&mut g, 0, "Serra Angel");
        let h = hand(&mut g, 0, "Heralds of Tzeentch");
        act(&mut g, Action::Cast(h));
        free_cast(&mut g, take);
        assert_eq!(g.obj(h).zone, Zone::Battlefield);
        assert_eq!(
            g.obj(bears).zone,
            if take { Zone::Battlefield } else { Zone::Library }
        );
        assert_eq!(g.obj(five).zone, Zone::Library, "not cheaper");
    }
}

#[test]
fn sister_repentia_dies_for_cards_and_life() {
    let mut g = game2();
    let r = put(&mut g, 0, "Sister Repentia");
    let murder = hand(&mut g, 0, "Murder");
    let h = hand_len(&g, 0);
    cast_with(&mut g, murder, pick(vec![Target::Object(r)]));
    assert_eq!(life(&g), [42, 40]);
    assert_eq!(hand_len(&g, 0), h - 1 + 2);
}

#[test]
fn sister_repentia_miracle_on_the_first_draw_only() {
    let mut g = game2();
    let r = on_top(&mut g, 0, "Sister Repentia");
    g.start_turn(5, 0);
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.decision, Some(Decision::LpNsMiracleReveal { card: r }));
    free_cast(&mut g, true);
    assert_eq!(g.obj(r).zone, Zone::Battlefield);
    assert_eq!(tapped_lands(&g, 0), 2, "{{W}}{{B}}");

    let mut g = game2();
    turn_of(&mut g, 5, 0);
    let r = on_top(&mut g, 0, "Sister Repentia");
    let c = hand(&mut g, 0, "Opt");
    cast_with(&mut g, c, no_or_first);
    assert_eq!(g.obj(r).zone, Zone::Hand, "the second draw of the turn");
    assert_eq!(tapped_lands(&g, 0), 1, "Opt's mana only");
}

#[test]
fn atalan_jackal_may_fetch_a_tapped_basic_on_a_hit() {
    for take in [true, false] {
        let mut g = game2();
        let j = put(&mut g, 0, "Atalan Jackal");
        let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
        attack(&mut g, &[j]);
        to_main2(&mut g, if take { yes_or_first } else { no_or_first });
        assert_eq!(life(&g), [40, 38]);
        let after = g.permanents(0).filter(|&x| g.types_of(x).land).count();
        assert_eq!(after, lands + usize::from(take));
        assert_eq!(tapped_lands(&g, 0), usize::from(take));
    }
}

#[test]
fn winged_sliver_lifts_every_sliver() {
    let mut g = game2();
    let w = put(&mut g, 0, "Winged Sliver");
    let mine = put(&mut g, 0, "Manaweft Sliver");
    let theirs = put(&mut g, 1, "Manaweft Sliver");
    let bears = put(&mut g, 0, "Grizzly Bears");
    for s in [w, mine, theirs] {
        assert!(g.keywords(s).has(Keywords::FLYING));
    }
    assert!(!g.keywords(bears).has(Keywords::FLYING));
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![Target::Object(w)]));
    assert!(!g.keywords(mine).has(Keywords::FLYING));
}

#[test]
fn blur_sliver_hastes_your_slivers() {
    let mut g = game2();
    let b = put(&mut g, 0, "Blur Sliver");
    let mine = put(&mut g, 0, "Manaweft Sliver");
    let theirs = put(&mut g, 1, "Manaweft Sliver");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(g.keywords(b).has(Keywords::HASTE) && g.keywords(mine).has(Keywords::HASTE));
    assert!(!g.keywords(theirs).has(Keywords::HASTE) && !g.keywords(bears).has(Keywords::HASTE));
    let fresh = hand(&mut g, 0, "Winged Sliver");
    cast_with(&mut g, fresh, first);
    attack(&mut g, &[fresh]);
    to_main2(&mut g, first);
    assert_eq!(life(&g), [40, 39], "attacked the turn it came in");
}

#[test]
fn arcade_cabinet_counters_and_doubles_for_a_token() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = put(&mut g, 0, "Memnite");
    let cab = hand(&mut g, 0, "Arcade Cabinet");
    cast_with(&mut g, cab, |g| {
        let l = g.legal_actions();
        [a, b]
            .iter()
            .map(|&x| Action::Target(Target::Object(x)))
            .find(|t| l.contains(t))
            .unwrap_or(Action::No)
    });
    assert_eq!(
        [a, b, c].map(|x| counters(&g, x)),
        [1, 1, 0],
        "up to four, each once"
    );
    let ability = |g: &Game| {
        g.legal_actions()
            .into_iter()
            .find(|x| matches!(x, Action::Activate(i, 0) | Action::ActivateWith(i, 0, _) if *i == cab))
    };
    assert_eq!(ability(&g), None, "no token to sacrifice");
    let rally = hand(&mut g, 0, "Goblin Rally");
    cast_with(&mut g, rally, first);
    g.objects[a.0 as usize].counters = 3;
    let go = ability(&g).expect("a Goblin to sacrifice");
    act(&mut g, go);
    run(&mut g, pick(vec![Target::Object(a)]));
    assert_eq!([a, b, c].map(|x| counters(&g, x)), [6, 1, 0]);
    assert_eq!(tokens(&g, 0, "Goblin").len(), 3);
}

#[test]
fn haunted_cloak_gives_three_keywords_where_it_goes() {
    let mut g = game2();
    let c = put(&mut g, 0, "Haunted Cloak");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Runeclaw Bear");
    let all = Keywords::VIGILANCE.with(Keywords::TRAMPLE).with(Keywords::HASTE);
    activate_with(&mut g, c, 0, pick(vec![Target::Object(a)]));
    assert_eq!(tapped_lands(&g, 0), 1);
    assert!(g.keywords(a).has(all) && !g.keywords(b).has(Keywords::HASTE));
    activate_with(&mut g, c, 0, pick(vec![Target::Object(b)]));
    assert!(g.keywords(b).has(all) && !g.keywords(a).has(Keywords::HASTE));
}

#[test]
fn mask_of_riddles_gives_fear_and_may_draw_on_a_hit() {
    for take in [true, false] {
        let mut g = game2();
        let m = put(&mut g, 0, "Mask of Riddles");
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Runeclaw Bear");
        let green = put(&mut g, 1, "Grizzly Bears");
        let black = put(&mut g, 1, "Typhoid Rats");
        let artifact = put(&mut g, 1, "Memnite");
        activate_with(&mut g, m, 0, pick(vec![Target::Object(a)]));
        assert!(g.keywords(a).has(Keywords::FEAR));
        attack(&mut g, &[a, b]);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
        let blocks = |x| {
            can(
                &g,
                Action::Block {
                    blocker: x,
                    attacker: a,
                },
            )
        };
        assert!(!blocks(green) && blocks(black) && blocks(artifact));
        let h = hand_len(&g, 0);
        to_main2(&mut g, if take { yes_or_first } else { no_or_first });
        assert_eq!(life(&g), [40, 36]);
        assert_eq!(
            hand_len(&g, 0),
            h + usize::from(take),
            "only the equipped creature's hit"
        );
    }
}

#[test]
fn leela_grows_on_extra_opponent_draws() {
    let mut g = game2();
    let l = put(&mut g, 0, "Leela, Sevateem Warrior");
    let mine = hand(&mut g, 0, "Divination");
    cast_with(&mut g, mine, first);
    assert_eq!(counters(&g, l), 0, "your own draws");
    let h = hand_len(&g, 1);
    turn_of(&mut g, 4, 1);
    assert_eq!(hand_len(&g, 1), h + 1);
    assert_eq!(counters(&g, l), 0, "the draw step's first card");
    let c = hand(&mut g, 1, "Divination");
    cast_with(&mut g, c, first);
    assert_eq!(counters(&g, l), 2, "each card drawn");
    assert_eq!(g.power(l), 5);
}

#[test]
fn rogue_refiner_draws_and_gives_two_energy() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Rogue Refiner");
    let h = hand_len(&g, 0);
    cast_with(&mut g, r, first);
    assert_eq!(hand_len(&g, 0), h, "one cast, one drawn");
    assert_eq!((g.players[0].energy, g.players[1].energy), (2, 0));
}

#[test]
fn sinister_starfish_taps_to_surveil() {
    for (answer, zone) in [(Action::Yes, Zone::Graveyard), (Action::No, Zone::Library)] {
        let mut g = game2();
        let s = put(&mut g, 0, "Sinister Starfish");
        let top = on_top(&mut g, 0, "Grizzly Bears");
        activate_with(&mut g, s, 0, |_| answer);
        assert_eq!(g.obj(top).zone, zone);
        assert!(g.obj(s).tapped);
        assert!(!can(&g, Action::Activate(s, 0)));
    }
}

#[test]
fn avengers_tower_colors_only_heroes() {
    let mut g = game_with(2, 0);
    let hero = hand(&mut g, 0, "Rescue, Pepper Potts");
    let looter = hand(&mut g, 0, "Merfolk Looter");
    let ring = hand(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Avengers Tower");
    assert!(can(&g, Action::Cast(ring)), "{{C}} for anything");
    put(&mut g, 0, "Plains");
    assert!(can(&g, Action::Cast(hero)), "the Tower's {{U}}");
    assert!(!can(&g, Action::Cast(looter)), "not a Hero");
    let parker = put(&mut g, 0, "Peter Parker // Amazing Spider-Man");
    let forum = put(&mut g, 0, "Forum of Amity");
    g.objects[forum.0 as usize].tapped = true;
    put(&mut g, 0, "Mountain");
    assert!(
        !can(&g, Action::Activate(parker, 0)),
        "no {{G}} and {{U}} both from the Tower"
    );
    put(&mut g, 0, "Forest");
    assert!(can(&g, Action::Activate(parker, 0)), "a Hero's ability");
    g.objects[forum.0 as usize].tapped = false;
    let tapped_plains = named(&g, 0, "Plains")[0];
    g.objects[tapped_plains.0 as usize].tapped = true;
    assert!(!can(&g, Action::Activate(forum, 0)), "not a Hero's ability");
}

#[test]
fn avengers_tower_digs_for_a_hero() {
    for take in [true, false] {
        let mut g = game2();
        let t = put(&mut g, 0, "Avengers Tower");
        let four = on_top(&mut g, 0, "Memnite");
        let a = on_top(&mut g, 0, "Grizzly Bears");
        let hero = on_top(&mut g, 0, "Rescue, Pepper Potts");
        let c = on_top(&mut g, 0, "Sol Ring");
        let mut looked = false;
        activate_with(&mut g, t, 0, |g| {
            let l = g.legal_actions();
            if !looked {
                looked = true;
                assert_eq!(l, [Action::Pick(hero), Action::No], "a Hero card, or none");
                return if take { l[0] } else { l[1] };
            }
            if l.contains(&Action::Pick(a)) {
                Action::Pick(a)
            } else {
                l[0]
            }
        });
        assert_eq!(g.obj(hero).zone, if take { Zone::Hand } else { Zone::Library });
        let lib = &g.players[0].library;
        assert_eq!(lib.last(), Some(&four), "the rest went to the bottom");
        let depth = |x| lib.iter().position(|&y| y == x).expect("in the library");
        assert!(
            depth(a) > depth(c),
            "in the order chosen: the Bears first, the Ring under them"
        );
    }
}

#[test]
fn vampires_vengeance_spares_vampires_and_makes_blood() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Runeclaw Bear");
    let big = put(&mut g, 1, "Alpine Grizzly");
    let tough = put(&mut g, 1, "Aegis Turtle");
    let vampire = put(&mut g, 1, "Vampire of the Dire Moon");
    let v = hand(&mut g, 0, "Vampires' Vengeance");
    cast_with(&mut g, v, first);
    for dead in [mine, theirs, big] {
        assert_eq!(g.obj(dead).zone, Zone::Graveyard);
    }
    for alive in [tough, vampire] {
        assert_eq!(g.obj(alive).zone, Zone::Battlefield);
    }
    assert_eq!(life(&g), [40, 40]);
    let blood = tokens(&g, 0, "Blood");
    assert_eq!(blood.len(), 1);
    let discard = hand(&mut g, 0, "Memnite");
    let h = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(blood[0], 0, discard));
    settle(&mut g);
    assert_eq!(g.obj(discard).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), h);
}

#[test]
fn augur_of_bolas_may_take_an_instant_or_sorcery() {
    for take in [true, false] {
        let mut g = game2();
        let four = on_top(&mut g, 0, "Divination");
        let a = on_top(&mut g, 0, "Grizzly Bears");
        let murder = on_top(&mut g, 0, "Murder");
        let c = on_top(&mut g, 0, "Sol Ring");
        let augur = hand(&mut g, 0, "Augur of Bolas");
        let mut looked = false;
        cast_with(&mut g, augur, |g| {
            let l = g.legal_actions();
            if !looked {
                looked = true;
                assert_eq!(l, [Action::Pick(murder), Action::No]);
                return if take { l[0] } else { l[1] };
            }
            if l.contains(&Action::Pick(c)) {
                Action::Pick(c)
            } else {
                l[0]
            }
        });
        assert_eq!(g.obj(murder).zone, if take { Zone::Hand } else { Zone::Library });
        let lib = &g.players[0].library;
        assert_eq!(lib.last(), Some(&four));
        let depth = |x| lib.iter().position(|&y| y == x).expect("in the library");
        assert!(depth(c) > depth(a), "in the order chosen");
    }
}

#[test]
fn farm_destroys_a_creature_in_combat_and_market_loots_from_the_graveyard() {
    let mut g = game2();
    let f = hand(&mut g, 0, "Farm // Market");
    let a = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Runeclaw Bear");
    let blocker = put(&mut g, 1, "Grizzly Bears");
    assert!(!can(&g, Action::Cast(f)), "nothing is attacking or blocking");
    attack(&mut g, &[a]);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    act(&mut g, Action::Block { blocker, attacker: a });
    act(&mut g, Action::FinishBlocks);
    act(&mut g, Action::Cast(f));
    let on = object_targets(&g);
    assert!(on.contains(&a) && on.contains(&blocker) && !on.contains(&home));
    run(&mut g, pick(vec![Target::Object(blocker)]));
    assert_eq!(g.obj(blocker).zone, Zone::Graveyard);
    assert_eq!(g.obj(f).zone, Zone::Graveyard);
    to_main2(&mut g, first);
    assert_eq!(g.obj(a).zone, Zone::Battlefield);
    let (h, gy) = (hand_len(&g, 0), g.players[0].graveyard.len());
    let go = g
        .legal_actions()
        .into_iter()
        .find(|x| matches!(x, Action::CastFlashback(c) | Action::CastOmen(c) if *c == f))
        .expect("Market from the graveyard");
    act(&mut g, go);
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h, "two drawn, two discarded");
    assert_eq!(g.players[0].graveyard.len(), gy - 1 + 2);
    assert_eq!(g.obj(f).zone, Zone::Exile);
}

#[test]
fn fissure_vent_destroys_either_or_both() {
    for mode in 0..3u8 {
        let mut g = game2();
        let ring = put(&mut g, 1, "Sol Ring");
        let land = put(&mut g, 1, "Forum of Amity");
        let v = hand(&mut g, 0, "Fissure Vent");
        act(&mut g, Action::CastModal(v, mode));
        if mode == 1 {
            assert_eq!(object_targets(&g), [land], "no basics");
        }
        run(&mut g, pick(vec![Target::Object(ring), Target::Object(land)]));
        let gone = |x: ObjId| g.obj(x).zone == Zone::Graveyard;
        assert_eq!((gone(ring), gone(land)), (mode != 1, mode != 0));
    }
    let mut g = game2();
    put(&mut g, 1, "Sol Ring");
    let v = hand(&mut g, 0, "Fissure Vent");
    assert!(can(&g, Action::CastModal(v, 0)));
    assert!(
        !can(&g, Action::CastModal(v, 1)) && !can(&g, Action::CastModal(v, 2)),
        "only basic lands"
    );
}

#[test]
fn blustersquall_taps_one_or_each() {
    for overload in [false, true] {
        let mut g = game2();
        let mine = put(&mut g, 0, "Grizzly Bears");
        let a = put(&mut g, 1, "Grizzly Bears");
        let b = put(&mut g, 1, "Wardscale Crocodile");
        let s = hand(&mut g, 0, "Blustersquall");
        if overload {
            act(&mut g, Action::CastAlternative(s));
            settle(&mut g);
        } else {
            act(&mut g, Action::Cast(s));
            run(&mut g, |g| {
                let on = object_targets(g);
                assert!(
                    !on.contains(&mine) && !on.contains(&b),
                    "not yours, not a hexproof one"
                );
                Action::Target(Target::Object(a))
            });
        }
        assert_eq!(tapped_lands(&g, 0), if overload { 4 } else { 1 });
        assert_eq!([mine, a, b].map(|x| g.obj(x).tapped), [false, true, overload]);
    }
}

#[test]
fn haunted_library_pays_for_a_spirit_when_their_creature_dies() {
    for take in [true, false] {
        let mut g = game2();
        put(&mut g, 0, "Haunted Library");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, yes_pick(vec![Target::Object(mine)]));
        assert_eq!(tokens(&g, 0, "Spirit").len(), 0, "your own creature");
        let murder = hand(&mut g, 0, "Murder");
        let mut aim = pick(vec![Target::Object(theirs)]);
        cast_with(&mut g, murder, |g| match aim(g) {
            a @ Action::Target(_) => a,
            _ if take => yes_or_first(g),
            _ => no_or_first(g),
        });
        let s = tokens(&g, 0, "Spirit");
        assert_eq!(s.len(), usize::from(take));
        assert_eq!(tapped_lands(&g, 0), 6 + usize::from(take));
        for s in s {
            assert_eq!((g.power(s), g.toughness(s)), (1, 1));
            assert!(g.keywords(s).has(Keywords::FLYING) && g.colors_of(s)[0]);
        }
    }
}

#[test]
fn erkenbrand_pumps_for_himself_and_each_human() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let e = hand(&mut g, 0, "Erkenbrand, Lord of Westfold");
    cast_with(&mut g, e, first);
    assert_eq!([bears, e, theirs].map(|x| g.power(x)), [3, 4, 2]);
    let c = hand(&mut g, 0, "Memnite");
    cast_with(&mut g, c, first);
    assert_eq!([bears, e, c].map(|x| g.power(x)), [3, 4, 1], "not a Human");
    let h = hand(&mut g, 0, "Dragon Sniper");
    cast_with(&mut g, h, first);
    assert_eq!([bears, e, c, h].map(|x| g.power(x)), [4, 5, 2, 2]);
    assert_eq!(g.toughness(bears), 2);
    advance(&mut g, |g| g.active == 1);
    assert_eq!(g.power(bears), 2);
}

#[test]
fn daxoss_torment_attacks_as_a_demon_each_enchantment_turn() {
    let mut g = game2();
    let t = hand(&mut g, 0, "Daxos's Torment");
    cast_with(&mut g, t, first);
    assert!(g.types_of(t).creature && g.types_of(t).enchantment && g.has_subtype(t, "Demon"));
    assert_eq!((g.power(t), g.toughness(t)), (5, 5));
    assert_eq!(g.colors_of(t), [false, false, true, false, false], "still black");
    attack(&mut g, &[t]);
    to_main2(&mut g, first);
    assert_eq!(life(&g), [40, 35], "haste");
    advance(&mut g, |g| g.active == 1);
    assert!(!g.types_of(t).creature && g.types_of(t).enchantment);
    turn_of(&mut g, 5, 0);
    let c = hand(&mut g, 0, "Memnite");
    cast_with(&mut g, c, first);
    assert!(!g.types_of(t).creature, "not an enchantment");
    let e = hand(&mut g, 0, "Haunted Library");
    cast_with(&mut g, e, first);
    assert!(g.types_of(t).creature);
}

#[test]
fn sure_footed_infiltrator_taps_another_rogue_of_your_choice() {
    let mut g = game2();
    let i = put(&mut g, 0, "Sure-Footed Infiltrator");
    let a = put(&mut g, 0, "Pulse Tracker");
    let b = put(&mut g, 0, "Triton Shorestalker");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Pulse Tracker");
    let can_tap = |g: &Game, x| can(g, Action::ActivateWith(i, 0, x));
    assert!(can_tap(&g, a) && can_tap(&g, b));
    assert!(!can_tap(&g, i) && !can_tap(&g, bears) && !can_tap(&g, theirs));
    act(&mut g, Action::ActivateWith(i, 0, b));
    assert!(g.obj(b).tapped && !g.obj(a).tapped);
    settle(&mut g);
    assert!(!can_tap(&g, b), "tapped now");
    let blocker = put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[i, bears]);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    assert!(!can(&g, Action::Block { blocker, attacker: i }));
    assert!(can(
        &g,
        Action::Block {
            blocker,
            attacker: bears
        }
    ));
    let h = hand_len(&g, 0);
    to_main2(&mut g, first);
    assert_eq!(hand_len(&g, 0), h + 1);
}

#[test]
fn mirkwood_elk_returns_elves_and_gains_their_power() {
    let mut g = game2();
    let archer = graveyard(&mut g, 0, "Dawn's Light Archer");
    let warrior = graveyard(&mut g, 0, "Elvish Warrior");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Elvish Warrior");
    let elk = hand(&mut g, 0, "Mirkwood Elk");
    cast_with(&mut g, elk, |g| {
        let on = object_targets(g);
        assert!(on.contains(&warrior) && !on.contains(&bears) && !on.contains(&theirs));
        Action::Target(Target::Object(archer))
    });
    assert_eq!(g.obj(archer).zone, Zone::Hand);
    assert_eq!(life(&g), [44, 40]);
    let elk = put(&mut g, 0, "Mirkwood Elk");
    attack(&mut g, &[elk]);
    to_main2(&mut g, first);
    assert_eq!(g.obj(warrior).zone, Zone::Hand);
    assert_eq!(life(&g), [46, 34]);
}

// Plumeveil has only keywords, so it was already supported without a script.
#[test]
fn plumeveil_flashes_in_and_blocks_but_cant_attack() {
    supported("Plumeveil");
    let mut g = game2();
    let p = hand(&mut g, 0, "Plumeveil");
    let a = put(&mut g, 1, "Suntail Hawk");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    cast_with(&mut g, p, first);
    assert_eq!(g.obj(p).zone, Zone::Battlefield, "on their turn");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Attack(a));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    act(
        &mut g,
        Action::Block {
            blocker: p,
            attacker: a,
        },
    );
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    turn_of(&mut g, 7, 0);
    put(&mut g, 0, "Grizzly Bears");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert!(!can(&g, Action::Attack(p)), "defender");
}

#[test]
fn night_scythe_brings_its_own_crew() {
    let mut g = game2();
    let v = hand(&mut g, 0, "Night Scythe");
    cast_with(&mut g, v, first);
    let n = tokens(&g, 0, "Necron Warrior");
    assert_eq!(n.len(), 1);
    assert_eq!((g.power(n[0]), g.toughness(n[0])), (2, 2));
    assert_eq!(g.colors_of(n[0]), [false, false, true, false, false]);
    assert!(g.types_of(n[0]).artifact && g.types_of(n[0]).creature);
    assert!(!g.types_of(v).creature);
    let small = put(&mut g, 0, "Memnite");
    let crews = |g: &Game| {
        g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::ActivateWith(x, 0, _) if *x == v))
    };
    act(&mut g, Action::ActivateWith(v, 0, n[0]));
    settle(&mut g);
    assert!(g.types_of(v).creature && g.obj(n[0]).tapped && !g.obj(small).tapped);
    assert_eq!((g.power(v), g.toughness(v)), (3, 1));
    advance(&mut g, |g| g.active == 1);
    assert!(!g.types_of(v).creature);
    assert!(!crews(&g), "power 1 is too little");
}
