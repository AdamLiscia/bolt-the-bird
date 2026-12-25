//! Cards push 5, lane I. Scripts in src/scripts/w5_i.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

fn counters(g: &Game, id: ObjId) -> i32 {
    g.objects[id.0 as usize].counters
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn t(id: ObjId) -> Vec<Target> {
    vec![Target::Object(id)]
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Passes to the declare attackers step, then attacks each `(creature, seat)`, stopping there.
fn declare(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance_to_attacks(g);
    for &(c, q) in attacks {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn advance_to_attacks(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// `declare`, unblocked, answering with `f`, up to Main2.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    declare(g, attacks);
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn murder(g: &mut Game, victim: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(t(victim)));
    assert_eq!(g.obj(victim).zone, Zone::Graveyard);
}

/// A modal trigger's mode `m`, then the targets, else the first action.
fn mode_then(m: u8, want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut p = pick(want);
    move |g: &Game| {
        if can(g, Action::Mode(m)) {
            Action::Mode(m)
        } else {
            p(g)
        }
    }
}

/// Declines optional targets and questions.
fn none(g: &Game) -> Action {
    let l = g.legal_actions();
    for a in [Action::No, Action::PassPriority] {
        if l.contains(&a) {
            return a;
        }
    }
    panic!("nothing to decline: {l:?}")
}

fn crew_with(g: &mut Game, vehicle: ObjId, ability: usize, c: ObjId) {
    act(g, Action::ActivateWith(vehicle, ability, c));
    settle(g);
    assert!(g.obj(c).tapped);
    assert!(g.types_of(vehicle).creature && g.types_of(vehicle).artifact);
}

fn station_with(g: &mut Game, craft: ObjId, c: ObjId, n: i32) {
    act(g, Action::ActivateWith(craft, 0, c));
    settle(g);
    assert!(g.obj(c).tapped);
    assert_eq!(g.obj(craft).kind_counters, n);
}

/// To the end step of seat 0's turn, everything there resolved.
fn end_step(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && g.items.is_empty() && g.triggered.is_empty()
    });
}

#[test]
fn every_lane_w5_i_card_is_supported() {
    // Parked, one line per card:
    // Geralf, Visionary Stitcher: [needs:cost][needs:token=X/X blue Zombie creature] sacrifice another nontoken creature; the token is X/X, X that creature's toughness
    // Grub, Storied Matriarch // Grub, Notorious Auntie: [needs:branch][needs:other] may pay {R} at your first main phase to transform; the transforms-into trigger
    // Deepwood Denizen: [needs:cost] costs {1} less to activate for each +1/+1 counter on creatures you control
    // Informed Inkwright: [needs:keyword-trigger] repartee: you cast an instant or sorcery spell that targets a creature (the Inkling token exists)
    // Tamiyo, Inquisitive Student // Tamiyo, Seasoned Scholar: [needs:other] when you draw your third card in a turn, exile and return transformed (planeswalker back face)
    // Pinnacle Emissary: [needs:token=1/1 colorless Drone artifact creature with flying and "This token can block only creatures with flying."]
    // March of Otherworldly Light: [needs:cost] exile any number of white cards from hand, {2} less for each
    // Mishra, Claimed by Gix: [needs:other] meld with Phyrexian Dragon Engine, entering tapped and attacking
    // Emeria's Call // Emeria, Shattered Skyclave: [needs:token=4/4 white Angel Warrior creature with flying][needs:other] non-Angel creatures you control gain indestructible until your next turn
    // Serra the Benevolent: [needs:other] emblem: while you control a creature, damage that would reduce your life below 1 reduces it to 1
    // Resplendent Marshal: [needs:branch][needs:other] may exile another creature card; when you do, counters on your other creatures sharing a creature type with it
    // Mr. Spock, Science Officer: [needs:other] every draw doubled (only "except the first in your draw step" exists)
    // Swallowed by Leviathan: [needs:count] counter unless its controller pays {1} for each card in your graveyard, after surveil 2
    // Dash Hopes: [needs:multiplayer][needs:branch] when cast, any player may pay 5 life to counter it
    // Command Performance: [needs:other] Attractions, tickets and stickers
    // Friendly Rivalry: [needs:other] two creature-you-control target slots can overlap ("other" isn't enforced)
    // Filth: [needs:other] static from the graveyard while you control a Swamp: your creatures have swampwalk
    // Flamekin Bladewhirl: [needs:cost] additional cost: reveal an Elemental card from your hand or pay {3}
    // Daemogoth Woe-Eater: [needs:keyword-trigger] "when you sacrifice this creature"
    // Botanical Brawler: [needs:counters] the first time +1/+1 counters are put on another permanent you control this turn (only "creature, any counters" exists)
    // Oscorp Industries: [needs:zone-cast] mayhem for a land, and "when this land enters from a graveyard"
    // Sauron, the Dark Lord: [needs:choice][needs:other] amass Orcs, the Ring tempts you, ward—sacrifice a legendary artifact or creature
    // Xu-Ifit, Osteoharmonist: [needs:other] the returned creature is a Skeleton and has no abilities (no end)
    // Ares, God of War: [needs:keyword-trigger] an attacking creature you control dies, return that card to hand
    // Neerdiv, Devious Diver: [needs:keyword-trigger] you cast a spell from your graveyard or activate an ability of a card in your graveyard
    // Grim Reaper's Scythe: [needs:keyword-trigger][needs:counters] one or more creature cards leave your graveyard; reanimate with a finality counter for two sacrificed creatures
    // Fated Firepower: [needs:counters][needs:other] enters with X fire counters; damage to opponents and their permanents increased by them
    // Molten-Core Maestro: [needs:keyword-trigger][needs:count] opus: add {R} equal to its power if five or more mana was spent
    // The Eagles Are Coming!: [needs:token=4/4 white Bird Soldier creature with flying][needs:count] kicked: any number of targets; a token at the next upkeep per creature returned
    // Dion, Bahamut's Dominant // Bahamut, Warden of Light: [needs:other] transform (Bahamut back face); Knights you control have flying during your turn
    // Sanctifier en-Vec: [needs:other] black or red permanents, spells and cards are exiled instead of going to a graveyard
    // Seasoned Pyromancer: [needs:count] an Elemental token for each nonland card discarded this way
    // Chainer, Dementia Master: [needs:other] the reanimated creature is black and a Nightmare; exile all Nightmares when it leaves
    // Inevitable Betrayal: [needs:other] search target opponent's library for a creature card onto the battlefield under your control
    // Vindictive Triumph: [needs:branch] if its mana value was 3 or less, return it tapped under your control, exiled at the next end step
    // Oran-Rief Hydra: [needs:branch] "if that land is a Forest": plain landfall doesn't keep the land
    // Grief: [needs:cost] evoke by exiling a black card from your hand
    // Irencrag Feat: [needs:other] you can cast only one more spell this turn
    // Animation Module: [needs:counters][needs:branch] may pay {1} when counters are put on a permanent; give another counter of a chosen kind to a permanent or player
    // Mana Web: [needs:other] tap all lands that player controls that could produce the tapped land's mana
    // Iron Lad, Diverging Destiny: [needs:branch][needs:other] look at the top card any time; reveal it and draw if it's an artifact card
    // Ugin's Binding: [needs:keyword-trigger][needs:zone-cast] from your graveyard when you cast a colorless spell with mana value 7 or greater
    // Thief of Existence: [needs:branch] if you do, it gains "When this creature leaves the battlefield, target opponent draws a card."
    // Elanor Gardner: [needs:branch] if you sacrificed a Food this turn
    // Bringer of the Last Gift: [needs:other] each player sacrifices all other creatures, then returns creature cards not put there this way
    // Swift Warkite: [needs:zone-cast] a creature card with mana value 3 or less from hand or graveyard, haste, back to hand at the end step
    // Gold-Forged Thopteryx: [needs:other] each legendary permanent you control has ward {2}
    // Heartstone: [needs:cost] creatures' activated abilities cost {1} less, not below one mana
    // Kethek, Crucible Goliath: [needs:branch][needs:random] reveal until a nonlegendary creature with lesser mana value, rest on the bottom at random
    // Pillage the Bog: [needs:count][needs:zone-cast] look at twice your lands; plot
    // Doc Samson, Super Psychiatrist: [needs:counters][needs:count] one more counter of each kind; X mana of one color, X its power
    // Reluctant Role Model: [needs:counters][needs:choice] survival: your choice of flying, lifelink or +1/+1 counter; move a dying creature's counters
    // Bard Class: [needs:cost][needs:zone-cast] Class: legendary creatures enter with a counter, legendary spells cost {R}{G} less, exile two and play them
    // Mysterio, Master of Illusion: [needs:token=3/3 blue Illusion Villain creature][needs:count] one per nontoken Villain, exiled when Mysterio leaves
    // Saheeli, Filigree Master: [needs:branch][needs:other] "you may tap an untapped artifact you control. If you do"; the emblem
    // Press the Enemy: [needs:zone-cast] cast an instant or sorcery with equal or lesser mana value from hand free
    // Rootcoil Creeper: [needs:other] mana spent only on spells cast from your graveyard; return a card with flashback from exile
    // Berta, Wise Extrapolator: [needs:keyword-trigger][needs:token=0/0 green and blue Fractal creature] increment; mana when counters are put on it
    // Dismiss into Dream: [needs:other] opponents' creatures are Illusions with "sacrifice it when targeted"
    // Thalakos Lowlands: [needs:other] after its colored mana, it doesn't untap during your next untap step
    // Soundwave, Sonic Spy // Soundwave, Superior Captain: [needs:copy][needs:other] More Than Meets the Eye, convert
    // Captain Marvel, Shooting Star: [needs:keyword-trigger] a creature other than this is exiled from the battlefield; that creature's controller gains life equal to its power
    // Nevermore: [needs:choice] choose a nonland card name (only an approximated enters trigger exists)
    // Sanar, Unfinished Genius // Wild Idea: [needs:other] prepared copy of Wild Idea; activate only if you've cast an instant or sorcery this turn
    // Tragic Trajectory: [needs:keyword-trigger] void
    // Great Hall of the Biblioplex: [needs:other] mana only for instant or sorcery spells; becomes a 2/4 Wizard with a cast trigger
    // Edgar, King of Figaro: [needs:random] the two-headed coin
    // Ajani's Anguish: [needs:count] X damage, X the source permanent's X as cast (no such damage effect)
    // Last Light of Durin's Day: [needs:counters][needs:branch] quest counters on Mountains entering; at six, sacrifice and put a Dragon from hand or library
    // Ori, Keeper of Songs: [needs:other] storied, enduring story
    // Getaway Barrel: [needs:random] a random creature among the top thirteen
    // Bothersome Noisemaker: [needs:choice] amass Goblins
    for name in bolt_cards::scripts::W5_I_SCRIPTED {
        supported(name);
    }
}

fn black_mana(g: &Game, p: usize) -> usize {
    g.players[p]
        .pool
        .iter()
        .filter(|m| m.colors == [false, false, true, false, false])
        .count()
}

#[test]
fn urzas_command_shrinks_opponents_creatures_and_makes_a_tapped_powerstone_at_four_seats() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Urza's Command");
    // Pairs in order 01 02 03 12 13 23: mode 0 is -2/-0 and the Powerstone.
    act(&mut g, Action::CastModal(c, 0));
    settle(&mut g);
    assert_eq!(pt(&g, mine), (2, 2));
    for &b in &theirs {
        assert_eq!(pt(&g, b), (0, 2), "every opponent's");
    }
    let p = tokens(&g, 0, "Powerstone");
    assert_eq!(p.len(), 1);
    assert!(g.obj(p[0]).tapped);
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, theirs[1]), (2, 2), "until end of turn");
}

#[test]
fn urzas_command_makes_a_tapped_construct_then_scries_and_draws() {
    let mut g = game2();
    put(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Urza's Command");
    let n = hand_len(&g, 0);
    act(&mut g, Action::CastModal(c, 5));
    settle(&mut g);
    let k = tokens(&g, 0, "Construct");
    assert_eq!(k.len(), 1);
    assert!(g.obj(k[0]).tapped);
    assert_eq!(pt(&g, k[0]), (2, 2), "Sol Ring and itself");
    assert_eq!(hand_len(&g, 0), n, "cast one, drew one");
}

#[test]
fn portable_hole_exiles_a_cheap_opposing_permanent_until_it_leaves() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let big = put(&mut g, 1, "Aggressive Mammoth");
    let mine = put(&mut g, 0, "Sol Ring");
    let h = hand(&mut g, 0, "Portable Hole");
    act(&mut g, Action::Cast(h));
    run(&mut g, |g: &Game| {
        let o = object_targets(g);
        assert!(o.contains(&ring) && !o.contains(&big) && !o.contains(&mine));
        Action::Target(Target::Object(ring))
    });
    assert_eq!(g.obj(ring).zone, Zone::Exile);
    let d = hand(&mut g, 0, "Disenchant");
    cast_with(&mut g, d, pick(t(h)));
    assert_eq!(g.obj(h).zone, Zone::Graveyard);
    let back = named(&g, 1, "Sol Ring");
    assert_eq!(back.len(), 1, "returned to its owner");
}

#[test]
fn kabira_takedown_deals_damage_per_creature_or_is_played_as_a_tapped_land() {
    let mut g = game2();
    for _ in 0..3 {
        put(&mut g, 0, "Grizzly Bears");
    }
    let m = put(&mut g, 1, "Aggressive Mammoth");
    let k = hand(&mut g, 0, "Kabira Takedown // Kabira Plateau");
    cast_with(&mut g, k, pick(t(m)));
    assert_eq!(g.obj(m).damage, 3);
    let mut g = game2();
    let k = hand(&mut g, 0, "Kabira Takedown // Kabira Plateau");
    act(&mut g, Action::PlayLand(k));
    settle(&mut g);
    assert_eq!(g.def_of(k).name, "Kabira Plateau");
    assert!(g.types_of(k).land && g.obj(k).tapped);
}

#[test]
fn jagged_barrens_enters_tapped_and_pings_a_chosen_opponent_at_four_seats() {
    let mut g = multi(4);
    let j = hand(&mut g, 0, "Jagged Barrens");
    act(&mut g, Action::PlayLand(j));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Target(Target::Player(0))), "an opponent");
        Action::Target(Target::Player(2))
    });
    assert!(g.obj(j).tapped);
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
}

#[test]
fn multiversal_recruitment_copies_without_legendary_and_flashes_back() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kraum, Violent Cacophony");
    let c = hand(&mut g, 0, "Multiversal Recruitment");
    cast_with(&mut g, c, pick(t(k)));
    let copies: Vec<ObjId> = named(&g, 0, "Kraum, Violent Cacophony")
        .into_iter()
        .filter(|&x| g.is_token(x))
        .collect();
    assert_eq!(copies.len(), 1);
    assert!(!g.types_of(copies[0]).legendary);
    assert_eq!(g.obj(k).zone, Zone::Battlefield, "no legend rule");
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert!(can(&g, Action::CastFlashback(c)));
    act(&mut g, Action::CastFlashback(c));
    run(&mut g, pick(t(k)));
    assert_eq!(named(&g, 0, "Kraum, Violent Cacophony").len(), 3);
    assert_eq!(g.obj(c).zone, Zone::Exile);
}

#[test]
fn archfiend_of_sorrows_shrinks_every_opponents_creatures_at_four_seats() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let big = put(&mut g, 2, "Aggressive Mammoth");
    let a = hand(&mut g, 0, "Archfiend of Sorrows");
    cast_with(&mut g, a, first);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
    for &b in &theirs {
        assert_eq!(g.obj(b).zone, Zone::Graveyard);
    }
    assert_eq!(pt(&g, big), (6, 6));
}

#[test]
fn archfiend_of_sorrows_unearths_as_a_sorcery() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let a = graveyard(&mut g, 0, "Archfiend of Sorrows");
    assert!(can(&g, Action::Activate(a, 0)));
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert_eq!(g.obj(a).zone, Zone::Battlefield);
    assert!(g.keywords(a).has(Keywords::HASTE));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "its enters trigger");
    end_step(&mut g);
    assert_eq!(g.obj(a).zone, Zone::Exile);
}

#[test]
fn kraum_grows_and_draws_on_the_second_spell() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kraum, Violent Cacophony");
    let (a, b) = (hand(&mut g, 0, "Mobilize"), hand(&mut g, 0, "Mobilize"));
    let n = hand_len(&g, 0);
    cast_with(&mut g, a, first);
    assert_eq!((counters(&g, k), hand_len(&g, 0)), (0, n - 1));
    cast_with(&mut g, b, first);
    assert_eq!((counters(&g, k), hand_len(&g, 0)), (1, n - 1));
}

#[test]
fn mobilize_untaps_only_your_creatures() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.objects[mine.0 as usize].tapped = true;
    g.objects[theirs.0 as usize].tapped = true;
    let m = hand(&mut g, 0, "Mobilize");
    cast_with(&mut g, m, first);
    assert!(!g.obj(mine).tapped);
    assert!(g.obj(theirs).tapped);
}

#[test]
fn blood_vassal_sacrifices_for_two_black() {
    let mut g = game2();
    let v = put(&mut g, 0, "Blood Vassal");
    act(&mut g, Action::Activate(v, 0));
    settle(&mut g);
    assert_eq!(g.obj(v).zone, Zone::Graveyard);
    assert_eq!(black_mana(&g, 0), 2);
}

#[test]
fn molten_vortex_discards_a_land_to_deal_two() {
    let mut g = game2();
    let v = put(&mut g, 0, "Molten Vortex");
    let land = hand(&mut g, 0, "Mountain");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    assert!(!can(&g, Action::ActivateWith(v, 0, bear)), "a land card");
    act(&mut g, Action::ActivateWith(v, 0, land));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.obj(land).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 38]);
}

fn lands(g: &Game, p: usize) -> usize {
    g.permanents(p).filter(|&x| g.types_of(x).land).count()
}

#[test]
fn stocking_the_pantry_stores_supply_counters_and_draws_with_them() {
    let mut g = game2();
    let p = put(&mut g, 0, "Stocking the Pantry");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert!(!can(&g, Action::Activate(p, 0)), "no supply counter yet");
    let burst = hand(&mut g, 0, "Biosynthic Burst");
    cast_with(&mut g, burst, pick(t(b)));
    assert_eq!(counters(&g, b), 1);
    assert_eq!(g.obj(p).kind_counters, 1);
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(g.obj(p).kind_counters, 0);
    assert!(!can(&g, Action::Activate(p, 0)));
}

#[test]
fn slaughter_specialist_gives_each_opponent_a_human_and_grows_on_their_deaths_at_four_seats() {
    let mut g = game_with(4, 8);
    g.multi_combat = true;
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let s = hand(&mut g, 0, "Slaughter Specialist");
    cast_with(&mut g, s, first);
    assert!(tokens(&g, 0, "Human").is_empty());
    for p in 1..4 {
        let h = tokens(&g, p, "Human");
        assert_eq!(h.len(), 1, "seat {p}");
        assert_eq!(g.colors_of(h[0]), [true, false, false, false, false]);
        assert_eq!(pt(&g, h[0]), (1, 1));
    }
    murder(&mut g, theirs);
    assert_eq!(counters(&g, s), 1);
    murder(&mut g, mine);
    assert_eq!(counters(&g, s), 1, "only an opponent's");
}

#[test]
fn lilianas_elite_counts_creature_cards_in_your_graveyard() {
    let mut g = game2();
    let e = put(&mut g, 0, "Liliana's Elite");
    assert_eq!(pt(&g, e), (1, 1));
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Plains");
    graveyard(&mut g, 1, "Grizzly Bears");
    assert_eq!(pt(&g, e), (3, 3));
}

#[test]
fn galvanic_blast_deals_four_with_metalcraft() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Galvanic Blast");
    cast_with(&mut g, b, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 38]);
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Sol Ring");
    let b = hand(&mut g, 0, "Galvanic Blast");
    cast_with(&mut g, b, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 36], "two artifacts: still 2");
    put(&mut g, 0, "Sol Ring");
    let b = hand(&mut g, 0, "Galvanic Blast");
    cast_with(&mut g, b, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 32]);
}

#[test]
fn genemorph_imago_sets_base_three_three_or_six_six_with_six_lands() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Genemorph Imago");
    let b = put(&mut g, 1, "Aggressive Mammoth");
    let f = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(f));
    run(&mut g, pick(t(b)));
    assert_eq!(pt(&g, b), (3, 3));
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, b), (8, 8), "until end of turn");
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Genemorph Imago");
    let b = put(&mut g, 1, "Grizzly Bears");
    let f = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(f));
    run(&mut g, pick(t(b)));
    assert_eq!(pt(&g, b), (6, 6), "six lands");
}

#[test]
fn oxidize_destroys_an_artifact() {
    let mut g = game2();
    let r = put(&mut g, 1, "Sol Ring");
    let b = put(&mut g, 1, "Grizzly Bears");
    let o = hand(&mut g, 0, "Oxidize");
    act(&mut g, Action::Cast(o));
    run(&mut g, |g: &Game| {
        assert!(!object_targets(g).contains(&b));
        Action::Target(Target::Object(r))
    });
    assert_eq!(g.obj(r).zone, Zone::Graveyard);
}

#[test]
fn act_of_treason_steals_untaps_and_hastes_until_end_of_turn() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    let a = hand(&mut g, 0, "Act of Treason");
    cast_with(&mut g, a, pick(t(b)));
    assert_eq!(g.obj(b).controller, 0);
    assert!(!g.obj(b).tapped);
    assert!(g.keywords(b).has(Keywords::HASTE));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(b).controller, 1);
}

#[test]
fn introduction_to_annihilation_exiles_and_its_controller_draws_at_four_seats() {
    let mut g = multi(4);
    let r = put(&mut g, 2, "Sol Ring");
    let before: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    let c = hand(&mut g, 0, "Introduction to Annihilation");
    cast_with(&mut g, c, pick(t(r)));
    assert_eq!(g.obj(r).zone, Zone::Exile);
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(after, vec![before[0], before[1], before[2] + 1, before[3]]);
}

#[test]
fn raiders_wake_makes_a_chosen_opponent_discard_after_a_raid_and_drains_them_at_four_seats() {
    let mut g = multi(4);
    put(&mut g, 0, "Raiders' Wake");
    let b = put(&mut g, 0, "Grizzly Bears");
    hand(&mut g, 2, "Plains");
    let n = hand_len(&g, 2);
    attack(&mut g, &[(b, 1)], first);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert!(!can(&g, Action::Target(Target::Player(0))), "an opponent");
    act(&mut g, Action::Target(Target::Player(2)));
    run(&mut g, first);
    assert_eq!(hand_len(&g, 2), n - 1);
    assert_eq!(life(&g), vec![40, 38, 38, 40], "seat 1 was hit, seat 2 discarded");
}

#[test]
fn raiders_wake_needs_a_raid() {
    let mut g = game2();
    put(&mut g, 0, "Raiders' Wake");
    let card = hand(&mut g, 1, "Plains");
    end_step(&mut g);
    assert_eq!(g.obj(card).zone, Zone::Hand);
}

#[test]
fn time_reversal_gives_each_player_seven_new_cards_and_exiles_itself_at_four_seats() {
    let mut g = multi(4);
    for p in 0..4 {
        graveyard(&mut g, p, "Grizzly Bears");
        hand(&mut g, p, "Grizzly Bears");
    }
    let c = hand(&mut g, 0, "Time Reversal");
    cast_with(&mut g, c, first);
    for p in 0..4 {
        assert_eq!(hand_len(&g, p), 7, "seat {p}");
        assert!(g.players[p].graveyard.is_empty(), "seat {p}");
    }
    assert_eq!(g.obj(c).zone, Zone::Exile);
}

#[test]
fn gretchen_titchwillow_draws_and_may_put_a_land() {
    let mut g = game2();
    let gr = put(&mut g, 0, "Gretchen Titchwillow");
    hand(&mut g, 0, "Forest");
    let (n, l) = (hand_len(&g, 0), lands(&g, 0));
    act(&mut g, Action::Activate(gr, 0));
    run(&mut g, yes_or_first);
    assert_eq!(lands(&g, 0), l + 1);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn goblin_chainwhirler_pings_each_opponent_and_their_creatures_at_four_seats() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Llanowar Elves");
    let elves: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Llanowar Elves")).collect();
    let bear = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Goblin Chainwhirler");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
    assert_eq!(g.obj(c).damage, 0);
    for &e in &elves {
        assert_eq!(g.obj(e).zone, Zone::Graveyard);
    }
    assert_eq!(g.obj(bear).damage, 1);
}

#[test]
fn mistblade_shinobi_may_bounce_a_creature_of_the_damaged_player_at_four_seats() {
    let mut g = multi(4);
    let s = put(&mut g, 0, "Mistblade Shinobi");
    let near = put(&mut g, 1, "Grizzly Bears");
    let far = put(&mut g, 2, "Grizzly Bears");
    attack(&mut g, &[(s, 2)], |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            return Action::Yes;
        }
        let o = object_targets(g);
        assert!(o.contains(&far) && !o.contains(&near), "that player's creature");
        Action::Target(Target::Object(far))
    });
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    assert_eq!(g.obj(far).zone, Zone::Hand);
    assert_eq!(g.obj(near).zone, Zone::Battlefield);
}

#[test]
fn flay_essence_exiles_and_gains_life_per_counter() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    g.objects[b.0 as usize].counters = 3;
    let f = hand(&mut g, 0, "Flay Essence");
    cast_with(&mut g, f, pick(t(b)));
    assert_eq!(g.obj(b).zone, Zone::Exile);
    assert_eq!(life(&g), vec![43, 40]);
}

#[test]
fn practiced_scrollsmith_exiles_a_noncreature_card_you_may_cast_until_your_next_turn_ends() {
    let mut g = game2();
    let m = graveyard(&mut g, 0, "Mobilize");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let s = hand(&mut g, 0, "Practiced Scrollsmith");
    act(&mut g, Action::Cast(s));
    run(&mut g, |g: &Game| {
        let o = object_targets(g);
        assert!(o.contains(&m) && !o.contains(&bear), "noncreature, nonland");
        Action::Target(Target::Object(m))
    });
    assert_eq!(g.obj(m).zone, Zone::Exile);
    turn_of(&mut g, 5, 0);
    assert!(can(&g, Action::Cast(m)), "through your next turn");
    cast_with(&mut g, m, first);
    assert_eq!(g.obj(m).zone, Zone::Graveyard);
}

#[test]
fn anduril_counters_each_creature_on_attack_and_two_with_the_citys_blessing() {
    // Five lands each: fewer than ten permanents, so no city's blessing from ascend yet.
    let mut g = game_with(2, 1);
    let a = put(
        &mut g,
        0,
        "And\u{fa}ril, Narsil Reforged // And\u{fa}ril, Narsil Reforged",
    );
    let b = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, pick(t(b)));
    attack(&mut g, &[(b, 1)], first);
    assert_eq!(
        (counters(&g, b), counters(&g, other), counters(&g, theirs)),
        (1, 1, 0)
    );
    turn_of(&mut g, 5, 0);
    g.city_blessing[0] = true;
    attack(&mut g, &[(b, 1)], first);
    assert_eq!((counters(&g, b), counters(&g, other)), (3, 3));
}

#[test]
fn glistening_oil_gives_infect_withers_its_creature_and_comes_back() {
    let mut g = game2();
    let b = put(&mut g, 0, "Aggressive Mammoth");
    let o = hand(&mut g, 0, "Glistening Oil");
    cast_with(&mut g, o, pick(t(b)));
    assert!(g.obj(o).attached_to.is_some_and(|(x, _)| x == b));
    attack(&mut g, &[(b, 1)], first);
    assert_eq!(g.players[1].poison, 8);
    assert_eq!(life(&g), vec![40, 40], "infect");
    turn_of(&mut g, 5, 0);
    assert_eq!(counters(&g, b), -1, "your upkeep");
    assert_eq!(pt(&g, b), (7, 7));
    murder(&mut g, b);
    assert_eq!(g.obj(o).zone, Zone::Hand);
}

#[test]
fn shred_memory_exiles_up_to_four_cards_from_one_graveyard() {
    let mut g = game2();
    let theirs: Vec<ObjId> = (0..5).map(|_| graveyard(&mut g, 1, "Grizzly Bears")).collect();
    let mine = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Shred Memory");
    act(&mut g, Action::Cast(c));
    let mut k = 0;
    run(&mut g, |g: &Game| {
        let o = object_targets(g);
        if k > 0 {
            assert!(!o.contains(&mine), "a single graveyard");
        }
        k += 1;
        match theirs.iter().find(|x| o.contains(x)) {
            Some(&x) => Action::Target(Target::Object(x)),
            None => first(g),
        }
    });
    let gone = theirs.iter().filter(|&&x| g.obj(x).zone == Zone::Exile).count();
    assert_eq!(gone, 4);
    assert_eq!(g.obj(mine).zone, Zone::Graveyard);
}

#[test]
fn shred_memory_transmutes_for_a_two_drop() {
    let mut g = game2();
    let bear = top(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Shred Memory");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(bear)) {
            Action::Pick(bear)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(g.obj(bear).zone, Zone::Hand);
}
