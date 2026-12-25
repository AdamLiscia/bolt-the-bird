//! Cards push 5, lane V: the cards it scripted (src/scripts/w5_v.rs). Helpers from handoff/push4/test_helpers.rs.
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

/// Kills `victim` with player 0's Murder, then resolves the whole stack.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(obj(victim)));
    run(g, f);
}

/// Declares `attackers` at player `q` (or at the only defender), then resolves the triggers.
fn attack_with(g: &mut Game, attackers: &[ObjId], q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        let l = g.legal_actions();
        let at = Action::AttackPlayer(a, q);
        act(g, if l.contains(&at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    run(g, &mut f);
}

/// Through combat damage to the second main phase, no blocks, triggers answered with the first choice.
fn finish_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
    });
}

fn mode(m: u8) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let legal = g.legal_actions();
        if legal.contains(&Action::Mode(m)) {
            Action::Mode(m)
        } else {
            first(g)
        }
    }
}

fn lib(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

// ---- Batch 1 ----

#[test]
fn platoon_dispenser_draws_with_two_others_and_makes_soldiers() {
    for (others, drawn) in [(1, 0), (2, 1)] {
        let mut g = game2();
        put(&mut g, 0, "Platoon Dispenser");
        for _ in 0..others {
            put(&mut g, 0, "Grizzly Bears");
        }
        let before = lib(&g, 0);
        turn_of(&mut g, 4, 1);
        assert_eq!(before - lib(&g, 0), drawn, "{others} other creatures");
    }
    let mut g = game2();
    let p = put(&mut g, 0, "Platoon Dispenser");
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    let soldiers = tokens(&g, 0, "Soldier");
    assert_eq!(soldiers.len(), 1);
    assert!(g.types_of(soldiers[0]).artifact);
    assert_eq!((g.power(soldiers[0]), g.toughness(soldiers[0])), (1, 1));
    assert_eq!(g.def_of(soldiers[0]).colors, [false; 5]);
    // Unearth from the graveyard.
    let mut g = game2();
    let p = graveyard(&mut g, 0, "Platoon Dispenser");
    act(&mut g, Action::Activate(p, 1));
    settle(&mut g);
    assert_eq!(g.obj(p).zone, Zone::Battlefield);
}

#[test]
fn vapor_snag_bounces_and_its_controller_loses_one_at_four_seats() {
    let mut g = game_n(4);
    let b = put(&mut g, 2, "Grizzly Bears");
    let v = hand(&mut g, 0, "Vapor Snag");
    cast_with(&mut g, v, pick(vec![obj(b)]));
    assert_eq!(g.obj(b).zone, Zone::Hand);
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
}

#[test]
fn hurricane_hits_fliers_and_each_player() {
    let mut g = game_n(4);
    let flier = put(&mut g, 1, "Healer's Hawk");
    let bear = put(&mut g, 2, "Grizzly Bears");
    let h = hand(&mut g, 0, "Hurricane");
    act(&mut g, Action::CastX(h, 2));
    settle(&mut g);
    assert_eq!(life(&g), vec![38, 38, 38, 38]);
    assert_eq!(g.obj(flier).zone, Zone::Graveyard);
    assert_eq!(g.obj(bear).damage, 0);
}

#[test]
fn pressure_point_taps_and_draws() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let before = lib(&g, 0);
    let p = hand(&mut g, 0, "Pressure Point");
    cast_with(&mut g, p, pick(vec![obj(b)]));
    assert!(g.obj(b).tapped);
    assert_eq!(lib(&g, 0), before - 1);
}

#[test]
fn knights_of_dol_amroth_grow_on_the_second_draw() {
    let mut g = game2();
    let k = put(&mut g, 0, "Knights of Dol Amroth");
    let d = hand(&mut g, 0, "Divination");
    cast_with(&mut g, d, first);
    assert_eq!(g.obj(k).counters, 1);
    assert_eq!(g.power(k), 4);
}

#[test]
fn sunbeam_spellbomb_gains_five_or_draws() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sunbeam Spellbomb");
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    assert_eq!(g.players[0].life, 45);
    let mut g = game2();
    let s = put(&mut g, 0, "Sunbeam Spellbomb");
    let before = lib(&g, 0);
    act(&mut g, Action::Activate(s, 1));
    settle(&mut g);
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    assert_eq!(lib(&g, 0), before - 1);
}

#[test]
fn cosmic_hunger_bites_another_target() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Cosmic Hunger");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(mine)));
    let offered = object_targets(&g);
    assert!(!offered.contains(&mine), "another target");
    assert!(offered.contains(&theirs));
    act(&mut g, Action::Target(obj(theirs)));
    settle(&mut g);
    assert_eq!(g.obj(theirs).damage, 2);
    assert_eq!(g.obj(mine).damage, 0, "one-sided");
}

#[test]
fn go_forth_finds_a_basic_or_pumps() {
    let mut g = game2();
    let gf = hand(&mut g, 0, "Go Forth");
    let (cards, before) = (g.players[0].hand.len(), lib(&g, 0));
    act(&mut g, Action::CastModal(gf, 0));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), cards, "the spell out, a Plains in");
    assert_eq!(lib(&g, 0), before - 1);
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let gf = hand(&mut g, 0, "Go Forth");
    act(&mut g, Action::CastModal(gf, 1));
    run(&mut g, pick(vec![obj(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (4, 4));
}

#[test]
fn howling_moon_pumps_a_wolf_and_wolfs_on_an_opponents_second_spell() {
    let mut g = game_n(4);
    put(&mut g, 0, "Howling Moon");
    let wolf = put(&mut g, 0, "Ambush Wolf");
    let other = put(&mut g, 0, "Ambush Wolf");
    let elf = put(&mut g, 0, "Llanowar Elves");
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    let offered = object_targets(&g);
    assert!(offered.contains(&wolf) && offered.contains(&other) && !offered.contains(&elf));
    act(&mut g, Action::Target(obj(wolf)));
    settle(&mut g);
    assert_eq!(g.power(wolf), 6);
    // Your own two spells: nothing. Seat 2's two spells on its turn: one Wolf.
    let mut g = game_n(4);
    put(&mut g, 0, "Howling Moon");
    for _ in 0..2 {
        let o = hand(&mut g, 0, "Opt");
        cast_with(&mut g, o, first);
    }
    assert!(tokens(&g, 0, "Wolf").is_empty(), "your own spells");
    turn_of(&mut g, 5, 2);
    for _ in 0..2 {
        let o = hand(&mut g, 2, "Opt");
        cast_with(&mut g, o, first);
    }
    let wolves = tokens(&g, 0, "Wolf");
    assert_eq!(wolves.len(), 1);
    assert_eq!((g.power(wolves[0]), g.toughness(wolves[0])), (2, 2));
    assert_eq!(g.def_of(wolves[0]).colors, [false, false, false, false, true]);
}

#[test]
fn terrarion_enters_tapped_and_cycles_into_two_mana() {
    let mut g = game2();
    let t = hand(&mut g, 0, "Terrarion");
    cast_with(&mut g, t, first);
    assert!(g.obj(t).tapped);
    let mut g = game2();
    let t = put(&mut g, 0, "Terrarion");
    let before = lib(&g, 0);
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(g.obj(t).zone, Zone::Graveyard);
    assert_eq!(lib(&g, 0), before - 1, "the draw");
}

#[test]
fn dune_mover_has_toxic_and_tops_a_basic() {
    let mut g = game2();
    let d = hand(&mut g, 0, "Dune Mover");
    let before = lib(&g, 0);
    cast_with(&mut g, d, yes_or_first);
    assert_eq!(g.obj(d).zone, Zone::Battlefield);
    assert_eq!(g.def_of(d).toxic, 1);
    assert_eq!(lib(&g, 0), before);
}

#[test]
fn daru_warchief_pumps_soldiers_and_discounts_them() {
    let mut g = game_with(2, 0);
    let w = put(&mut g, 0, "Daru Warchief");
    assert_eq!((g.power(w), g.toughness(w)), (2, 3));
    let guard = hand(&mut g, 0, "Maritime Guard");
    put(&mut g, 0, "Island");
    assert!(
        g.legal_actions().contains(&Action::Cast(guard)),
        "{{1}}{{U}} for {{U}}"
    );
    cast_with(&mut g, guard, first);
    assert_eq!((g.power(guard), g.toughness(guard)), (2, 5));
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(g.power(bear), 2);
}

#[test]
fn every_lane_w5_v_card_is_supported() {
    for name in bolt_cards::scripts::W5_V_SCRIPTED {
        supported(name);
    }
    // Keyword-only cards on the list: supported with no script.
    for name in ["Battlefield Raptor", "Fencing Ace", "Kobolds of Kher Keep"] {
        supported(name);
    }
    // Parks (one line per card: what core is missing):
    // Master of Waves: [needs:count][needs:token=1/0 blue Elemental creature token] tokens equal to devotion to blue
    // Ghostfire Slice: [needs:cost] costs {2} less if an opponent controls a multicolored permanent
    // Mordenkainen: [needs:other][needs:token=blue Dog Illusion creature token with "power and toughness each equal to twice the number of cards in your hand"] exchange hand and library
    // Candlekeep Inspiration: [needs:count] artifacts get +X/+X per instant, sorcery and artifact card you own in exile and graveyard
    // Portent of Calamity: [needs:zone-cast][needs:other] reveal X card types, free cast if four or more
    // Nephalia Academy: [needs:other] discard replacement (put the discarded card on top instead)
    // Dwarven Grunt: [needs:other] mountainwalk
    // Gelatinous Genesis: [needs:token=X/X green Ooze creature token] X tokens of size X
    // Thran Temporal Gateway: [needs:other] put a historic permanent card from hand onto the battlefield
    // Increasing Savagery: [needs:branch] ten counters instead of five if cast from a graveyard
    // The Cauldron of Eternity: [needs:cost] costs {2} less per creature card in your graveyard
    // Seraphic Steed: [needs:other] "attacks while saddled" trigger
    // Incinerate: [needs:other] a creature dealt damage this way can't be regenerated this turn
    // Tolsimir, Friend to Wolves: [needs:token=Voja, Friend to Elves, legendary 3/3 green and white Wolf creature token]
    // Black Widow, Deadly Hunter: [needs:other] combat damage trigger for creatures with deathtouch
    // Aveline de Grandpré: [needs:other] combat damage trigger for creatures with deathtouch
    // Cartouche of Strength: [needs:other] the enchanted creature fights on entry (aura ETB fight with "you may")
    // Rakka Mar: [needs:token=3/1 red Elemental creature token with haste]
    // Pharika's Libation: [needs:other] target opponent sacrifices an enchantment of their choice
    // Illness in the Ranks: [needs:other] creature tokens get -1/-1 (all players')
    // Cloak of Invisibility: [needs:other] phasing granted by an aura; can't be blocked except by Walls
    // Bound by Moonsilver: [needs:other] can't transform; sacrifice-another-permanent reattach once each turn
    // Symmetry Matrix: [needs:other] creature with power equal to toughness enters trigger, pay {1}
    // Second Sunrise: [needs:other] each player returns permanents put into graveyards from the battlefield this turn
    // Loyal Inventor: [needs:branch] artifact to hand if you control an Assassin, otherwise on top
    // Painter's Studio // Defaced Gallery: [needs:zone-cast] exile top two, may play them until your next end step
    // Bill the Pony: [needs:other] assigns combat damage equal to toughness (targeted, until end of turn)
    // Embermaw Hellion: [needs:other] red sources you control deal +1 damage
    // Rooftop Bypass: [needs:other] nontoken combat damage trigger plus Room/vehicle-free line
    // Oketra the True: [needs:other] can't attack or block unless you control three other creatures; [needs:token=1/1 white Warrior creature token with vigilance]
    // Rattleback Apothecary: [needs:keyword-trigger][needs:choice] commit a crime; choice of menace or lifelink
    // Sentinel Tower: [needs:count] damage equal to the number of instants and sorceries cast before it this turn
    // Hylda of the Icy Crown: [needs:other] "whenever you tap an untapped creature an opponent controls" trigger
    // The Mirari Conjecture: [needs:copy] chapter III copies every instant and sorcery this turn
    // Victor, Valgavoth's Seneschal: [needs:other] "fully unlock a Room" trigger; surveil count by resolution
    // The Phasing of Zhalfir: [needs:other] phases out for as long as you control the Saga; [needs:token=2/2 black Phyrexian creature token]
    // Captain America, Liberator: [needs:count] Soldier tokens per attached Equipment
    // Streambed Aquitects: [needs:other] islandwalk grant; target land becomes an Island
    // Skeleton Key: [needs:other] skulk
    // Corrupted Shapeshifter: [needs:choice] enters as your choice of three creature shapes
    // Merrow Commerce: [needs:other] untap all Merfolk you control
    // Sigurd, Jarl of Ravensthorpe: [needs:counters] boast lore counter put or remove; lore-counter trigger
    // You Cannot Pass!: [needs:other] creature that blocked or was blocked by a legendary creature this turn
    // Scrounging Bandar: [needs:counters] move any number of +1/+1 counters onto another target creature
    // Engulfing Slagwurm: [needs:other] destroy the creature it blocks or is blocked by; life equal to its toughness
    // Play with Fire: [needs:branch] scry 1 if a player is dealt damage this way
    // Red Sun's Twilight: [needs:copy][needs:branch] X of 5 or more copies the destroyed artifacts
    // Frantic Scapegoat: [needs:other] suspect
    // Gwaihir the Windlord: [needs:cost] {2} less if you've drawn two or more cards this turn
    // Tale of Momo: [needs:cost][needs:other] search library and/or graveyard for an Ally
    // Hellspur Posse Boss: [needs:token=1/1 red Mercenary creature token with "{T}: Target creature you control gets +1/+0 until end of turn. Activate only as a sorcery."]
    // Blinding Light: [needs:other] tap all nonwhite creatures
    // Argent Dais: [needs:counters] oil counters
    // Hand of Vecna: [needs:cost][needs:count] equip paying life per card in hand; pump per card in hand
    // Callaphe, Beloved of the Sea: [needs:other] granted targeting tax to creatures and enchantments you control
    // Gideon, Martial Paragon: [needs:other] becomes a creature that's still a planeswalker, with damage prevention
    // Life and Limb: [needs:other] Forests and Saprolings are both creatures and Forest lands
    // Market Gnome: [needs:other] trigger when exiled while you activate a craft ability
    // Cryptic Spires: [needs:choice] circle two colors as you build the deck
    // Kumano Faces Kakkazan // Etching of Kumano: [needs:counters] next creature enters with an extra counter; dies-exile replacement on the back
    // Lodestone Bauble: [needs:other] up to four basic land cards from a player's graveyard on top; delayed draw
    // Optimistic Scavenger: [needs:other] "fully unlock a Room" trigger
    // Torment of Scarabs: [needs:other] enchanted player's upkeep trigger
    // Quest for the Nihil Stone: [needs:counters][needs:multiplayer] quest counters per opponent discard; upkeep drain
    // Adrestia: [needs:other] crewed by an Assassin check
    // Phyrexian Unlife: [needs:other] don't lose at 0 life; damage as infect
    // Transplant Theorist: [needs:other] target card from your graveyard on the bottom of your library
    // Take Out the Trash: [needs:branch] Raccoon rider
    // Bound in Gold: [needs:other] can't crew, activated abilities can't be activated unless mana abilities
    // Setessan Tactics: [needs:cost] strive with any number of targets
    // Phantom Blade: [needs:other] two "up to one" target slots where only the second may be chosen
    // Rasaad yn Bashir: [needs:other] combat damage by toughness; initiative
    // Fangorn, Tree Shepherd: [needs:count] add twice that much {G} per attacking Treefolk
    // Evolved Sleeper: [needs:other] level-up style becomes with base P/T and type checks
    // Mana Clash: [needs:random] coin flips
    // Giant Opportunity: [needs:branch][needs:token=7/7 green Giant creature token] sacrifice two Foods or make three Foods
    // Kargan Intimidator: [needs:other] Coward type change; modes not chosen this turn
    // Runechanter's Pike: [needs:count] +X/+0 per instant and sorcery in your graveyard on an Equipment
    // Severed Strands: [needs:count] spell gains life equal to the sacrificed creature's toughness
    // Titanic Brawl: [needs:cost] {1} less if it targets a creature you control with a +1/+1 counter
    // Twisted Sewer-Witch: [needs:token=Wicked Role token] Roles attached to each Rat
    // Sprouting Renewal: [needs:token=2/2 green and white Elf Knight creature token with vigilance]
    // The Deck of Many Things: [needs:random] d20 roll table
    // Bleeding Effect: [needs:count] keyword grants by creature cards in graveyard
    // The Weatherseed Treaty: [needs:count] domain pump on chapter III
    // Eater of Days: [needs:other] skip your next two turns
    // Creepy Doll: [needs:random] coin flip; enters-tapped-lie
    // Gustha's Scepter: [needs:other] face-down exile with linked return
    // Curious Inquiry: [needs:other] aura grants "deals combat damage to a player, investigate" to the creature
    // Myojin of Grim Betrayal: [needs:other] all creature cards put into graveyards from anywhere this turn
    // Feast of the Victorious Dead: [needs:count] life and divided counters per creature that died this turn
    // Inquisition of Kozilek: [needs:other] choose-discard capped at mana value 3
    // Dirge Bat: [needs:other] mutate
    // Curse of Stalked Prey: [needs:other] combat damage to the enchanted player trigger
    // Harness by Force: [needs:cost] strive gain-control any number of targets
    // Sharae of Numbing Depths: [needs:other] "whenever you tap one or more untapped creatures your opponents control" trigger
    // Essence Sliver: [needs:other] Sliver damage lifegain to its controller
    // Figure of Destiny: [needs:other] becomes with base P/T and type checks
    // Horobi, Death's Wail: [needs:other] whenever a creature becomes the target of a spell or ability
    // Silver Scrutiny: [needs:other] flash if X is 3 or less
    // Luxior, Giada's Gift: [needs:count][needs:other] equip planeswalker
    // Curse of Bloodletting: [needs:other] double damage to the enchanted player
    // Jace's Mindseeker: [needs:zone-cast] cast an instant or sorcery milled this way free
    // Dauntless Bodyguard: [needs:choice] choose another creature as it enters
    // Fire Prophecy: [needs:other] put a card from hand on the bottom, if you do draw
}

// ---- Batch 2 ----

/// Answers a mode question with `m`, a target question with `want` (else the first legal action).
fn mode_then(m: u8, want: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(m)) {
            Action::Mode(m)
        } else if l.contains(&Action::Target(obj(want))) {
            Action::Target(obj(want))
        } else {
            l[0]
        }
    }
}

/// Player 0's beginning of combat, once its trigger is waiting (a question, or on the stack).
fn at_begin_combat_trigger(g: &Game) -> bool {
    g.step == Step::BeginCombat
        && (!matches!(g.pending, Pending::Priority(_)) || !g.items.is_empty() || !g.triggered.is_empty())
}

#[test]
fn aang_gives_your_other_creatures_vigilance() {
    let mut g = game2();
    let a = put(&mut g, 0, "Aang, Air Nomad");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(g.keywords(a).has(Keywords::VIGILANCE));
    assert!(g.keywords(mine).has(Keywords::VIGILANCE));
    assert!(!g.keywords(theirs).has(Keywords::VIGILANCE));
}

#[test]
fn beanstalk_wurm_plants_beans_for_an_extra_land() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Beanstalk Wurm // Plant Beans");
    act(&mut g, Action::CastOmen(b));
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Exile, "on an adventure");
    let l1 = hand(&mut g, 0, "Forest");
    let l2 = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(l1));
    act(&mut g, Action::PlayLand(l2));
    assert_eq!(g.obj(l2).zone, Zone::Battlefield);
}

#[test]
fn lose_focus_counters_unless_two_are_paid() {
    let mut g = game2();
    let d = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(d));
    let before = lib(&g, 0);
    let lf = hand(&mut g, 0, "Lose Focus");
    act(&mut g, Action::CastX(lf, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::No) {
            Action::No
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(d).zone, Zone::Graveyard);
    assert_eq!(lib(&g, 0), before, "countered: no draws");
}

#[test]
fn gruul_cluestone_taps_for_mana_and_cashes_in() {
    let mut g = game2();
    let c = put(&mut g, 0, "Gruul Cluestone");
    assert!(g.def_of(c).mana.is_some());
    let before = lib(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(lib(&g, 0), before - 1);
}

#[test]
fn reality_ripple_phases_out_a_land() {
    let mut g = game2();
    let land = put(&mut g, 1, "Forest");
    let r = hand(&mut g, 0, "Reality Ripple");
    cast_with(&mut g, r, pick(vec![obj(land)]));
    assert!(g.phased_out_now(land));
}

#[test]
fn howl_of_the_night_pack_makes_a_wolf_per_forest() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Howl of the Night Pack");
    cast_with(&mut g, h, first);
    let wolves = tokens(&g, 0, "Wolf");
    assert_eq!(wolves.len(), 5, "five Forests");
    assert_eq!((g.power(wolves[0]), g.toughness(wolves[0])), (2, 2));
}

#[test]
fn airborne_aid_counts_every_bird() {
    let mut g = game2();
    put(&mut g, 0, "Healer's Hawk");
    put(&mut g, 1, "Healer's Hawk");
    let before = lib(&g, 0);
    let a = hand(&mut g, 0, "Airborne Aid");
    cast_with(&mut g, a, first);
    assert_eq!(lib(&g, 0), before - 2);
}

#[test]
fn chorus_of_might_counts_your_creatures_and_tramples() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Chorus of Might");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (4, 4));
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
}

#[test]
fn claws_of_valakut_counts_mountains_and_gives_first_strike() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Claws of Valakut");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (7, 2), "five Mountains");
    assert!(g.keywords(b).has(Keywords::FIRST_STRIKE));
}

#[test]
fn opposition_taps_your_creature_to_tap_their_land() {
    let mut g = game2();
    let o = put(&mut g, 0, "Opposition");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let land = put(&mut g, 1, "Forest");
    act(&mut g, Action::ActivateWith(o, 0, mine));
    run(&mut g, pick(vec![obj(land)]));
    assert!(g.obj(mine).tapped);
    assert!(g.obj(land).tapped);
}

#[test]
fn stinging_cave_crawler_descends_four() {
    for (cards, drawn) in [(3, 0), (4, 1)] {
        let mut g = game2();
        let c = put(&mut g, 0, "Stinging Cave Crawler");
        for _ in 0..cards {
            graveyard(&mut g, 0, "Grizzly Bears");
        }
        let before = lib(&g, 0);
        attack_with(&mut g, &[c], 1, first);
        assert_eq!(before - lib(&g, 0), drawn, "{cards} permanent cards");
        assert_eq!(g.players[0].life, 40 - drawn as i32);
    }
}

#[test]
fn dreamshackle_geist_taps_or_freezes() {
    let mut g = game2();
    put(&mut g, 0, "Dreamshackle Geist");
    let b = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, at_begin_combat_trigger);
    run(&mut g, mode_then(0, b));
    assert!(g.obj(b).tapped);
    // The second mode on a tapped creature: it stays tapped through its controller's untap step.
    let mut g = game2();
    put(&mut g, 0, "Dreamshackle Geist");
    let b = put(&mut g, 1, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    advance(&mut g, at_begin_combat_trigger);
    run(&mut g, mode_then(1, b));
    turn_of(&mut g, 4, 1);
    assert!(g.obj(b).tapped, "didn't untap");
}

// ---- Batch 3 ----

#[test]
fn razzle_dazzler_grows_and_slips_past_on_the_second_spell() {
    let mut g = game2();
    let r = put(&mut g, 0, "Razzle-Dazzler");
    for _ in 0..2 {
        let o = hand(&mut g, 0, "Opt");
        cast_with(&mut g, o, first);
    }
    assert_eq!(g.obj(r).counters, 1);
    assert!(g.keywords(r).has(Keywords::UNBLOCKABLE));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(r).has(Keywords::UNBLOCKABLE), "this turn only");
}

#[test]
fn fateful_showdown_hits_for_your_hand_then_wheels() {
    let mut g = game_n(4);
    let f = hand(&mut g, 0, "Fateful Showdown");
    let held: Vec<ObjId> = (0..3).map(|_| hand(&mut g, 0, "Grizzly Bears")).collect();
    let n = g.players[0].hand.len() as i32 - 1;
    let before = lib(&g, 0);
    cast_with(&mut g, f, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 40 - n, 40]);
    assert!(held.iter().all(|&c| g.obj(c).zone == Zone::Graveyard));
    assert_eq!(before - lib(&g, 0), n as usize, "drew that many");
}

#[test]
fn kitchen_imp_is_cast_for_its_madness_cost() {
    let mut g = game2();
    let bait = put(&mut g, 1, "Grizzly Bears");
    let imp = hand(&mut g, 0, "Kitchen Imp");
    let bt = hand(&mut g, 0, "Bitter Triumph");
    act(&mut g, Action::CastWith(bt, imp));
    act(&mut g, Action::Target(Target::Object(bait)));
    while !g.items.is_empty() && !matches!(g.pending, Pending::FreeCast(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert!(matches!(g.pending, Pending::FreeCast(0)), "the madness window");
    let lands = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
    act(&mut g, Action::CastAlternative(imp));
    let paid = g.permanents(0).filter(|&x| g.obj(x).tapped).count() - lands;
    assert_eq!(paid, 1, "madness {{B}}");
    settle(&mut g);
    assert_eq!(g.obj(imp).zone, Zone::Battlefield);
}

#[test]
fn cho_manno_takes_no_damage() {
    let mut g = game2();
    let c = put(&mut g, 0, "Cho-Manno, Revolutionary");
    let s = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, s, pick(vec![obj(c)]));
    assert_eq!(g.obj(c).damage, 0);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
}

/// Seat 0's next upkeep at `n` seats with Netherese Puzzle-Ward out: one d4 roll.
fn roll_once(n: usize, card: &str) -> (Game, ObjId) {
    let mut g = game_n(n);
    put(&mut g, 0, "Netherese Puzzle-Ward");
    let c = put(&mut g, 0, card);
    let next = 3 + n as u32;
    turn_of(&mut g, next, 0);
    (g, c)
}

#[test]
fn wyll_grows_when_you_roll() {
    let (g, w) = roll_once(2, "Wyll, Blade of Frontiers");
    assert_eq!(g.obj(w).counters, 1);
}

#[test]
fn brazen_dwarf_pings_each_opponent_on_a_roll_at_four_seats() {
    let (g, _) = roll_once(4, "Brazen Dwarf");
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
}

#[test]
fn sunspring_expedition_quests_to_eight_life() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sunspring Expedition");
    for turn in [3, 5, 7] {
        if turn > 3 {
            turn_of(&mut g, turn, 0);
        }
        let f = hand(&mut g, 0, "Forest");
        act(&mut g, Action::PlayLand(f));
        run(&mut g, yes_or_first);
    }
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    assert_eq!(g.players[0].life, 48);
}

#[test]
fn emancipation_angel_and_kor_skyfisher_return_a_permanent() {
    for card in ["Emancipation Angel", "Kor Skyfisher"] {
        let mut g = game2();
        let b = put(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, card);
        cast_with(&mut g, c, |g: &Game| {
            let l = g.legal_actions();
            if l.contains(&Action::Pick(b)) {
                Action::Pick(b)
            } else if l.contains(&Action::Target(obj(b))) {
                Action::Target(obj(b))
            } else {
                l[0]
            }
        });
        assert_eq!(g.obj(b).zone, Zone::Hand, "{card}");
        assert_eq!(g.obj(c).zone, Zone::Battlefield, "{card}");
    }
}

#[test]
fn truefire_captain_redirects_its_damage_to_a_player_at_four_seats() {
    let mut g = game_n(4);
    let c = put(&mut g, 0, "Truefire Captain");
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(obj(c)));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
}

#[test]
fn brute_strength_pumps_and_tramples() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let s = hand(&mut g, 0, "Brute Strength");
    cast_with(&mut g, s, pick(vec![obj(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (5, 3));
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
}

#[test]
fn eye_collector_mills_every_player_at_four_seats() {
    let mut g = multi(4);
    let e = put(&mut g, 0, "Eye Collector");
    let before: Vec<usize> = (0..4).map(|p| lib(&g, p)).collect();
    attack_with(&mut g, &[e], 2, first);
    finish_combat(&mut g);
    let after: Vec<usize> = (0..4).map(|p| lib(&g, p)).collect();
    assert_eq!(
        before.iter().zip(&after).map(|(b, a)| b - a).collect::<Vec<_>>(),
        vec![1, 1, 1, 1]
    );
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
}

// ---- Batch 4 ----

#[test]
fn spectral_snatcher_has_ward_and_swampcycles() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Spectral Snatcher");
    assert!(g.def_of(s).ward_discard);
    let swamp = g.add_card(0, cid("Swamp"), Zone::Library);
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(swamp)) {
            Action::Pick(swamp)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    assert_eq!(g.obj(swamp).zone, Zone::Hand);
}

#[test]
fn lonely_arroyo_pings_a_chosen_opponent_at_four_seats() {
    let mut g = game_n(4);
    let a = hand(&mut g, 0, "Lonely Arroyo");
    act(&mut g, Action::PlayLand(a));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert!(g.obj(a).tapped);
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
}

#[test]
fn merciless_harlequin_draws_and_drains_you() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Merciless Harlequin");
    let before = lib(&g, 0);
    cast_with(&mut g, h, first);
    assert_eq!(lib(&g, 0), before - 1);
    assert_eq!(g.players[0].life, 39);
    assert!(g.def_of(h).mana_ext.freerunning.is_some());
}

#[test]
fn skybridge_towers_cashes_in_for_a_card() {
    let mut g = game2();
    let t = put(&mut g, 0, "Skybridge Towers");
    let before = lib(&g, 0);
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(g.obj(t).zone, Zone::Graveyard);
    assert_eq!(lib(&g, 0), before - 1);
}

#[test]
fn necrogen_mists_makes_the_active_player_discard_at_four_seats() {
    let mut g = game_n(4);
    put(&mut g, 0, "Necrogen Mists");
    let yards: Vec<usize> = (0..4).map(|p| g.players[p].graveyard.len()).collect();
    turn_of(&mut g, 5, 2);
    let now: Vec<usize> = (0..4).map(|p| g.players[p].graveyard.len() - yards[p]).collect();
    // Seats 1 and 2 had their upkeeps (seven cards each, so no cleanup discard); seat 0's one card
    // is its own cleanup (eight cards after its draw); seat 3 hasn't had a turn.
    assert_eq!(now, vec![1, 1, 1, 0]);
}

#[test]
fn hoard_robber_makes_treasure_on_a_hit() {
    let mut g = game2();
    let r = put(&mut g, 0, "Hoard Robber");
    attack_with(&mut g, &[r], 1, first);
    finish_combat(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn geomancers_gambit_razes_a_land_which_its_controller_replaces() {
    let mut g = game2();
    let f = put(&mut g, 1, "Forest");
    let lands = g.permanents(1).filter(|&x| g.types_of(x).land).count();
    let before = lib(&g, 0);
    let gg = hand(&mut g, 0, "Geomancer's Gambit");
    act(&mut g, Action::Cast(gg));
    act(&mut g, Action::Target(obj(f)));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(f).zone, Zone::Graveyard);
    assert_eq!(
        g.permanents(1).filter(|&x| g.types_of(x).land).count(),
        lands,
        "a basic in its place"
    );
    assert_eq!(lib(&g, 0), before - 1);
}

#[test]
fn striped_bears_and_pond_prophet_draw() {
    for card in ["Striped Bears", "Pond Prophet"] {
        let mut g = game2();
        let c = hand(&mut g, 0, card);
        let before = lib(&g, 0);
        cast_with(&mut g, c, first);
        assert_eq!(lib(&g, 0), before - 1, "{card}");
    }
}

#[test]
fn piggy_bank_leaves_a_treasure() {
    let mut g = game2();
    let p = put(&mut g, 0, "Piggy Bank");
    murder(&mut g, p, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn healer_of_the_pride_gains_two_per_creature() {
    let mut g = game2();
    put(&mut g, 0, "Healer of the Pride");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(g.players[0].life, 42);
    hand(&mut g, 1, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    assert_eq!(g.players[0].life, 42);
}

#[test]
fn scouting_hawk_ramps_only_when_behind_on_lands() {
    for (extra, gained) in [(0, 0), (1, 1)] {
        let mut g = game2();
        for _ in 0..extra {
            put(&mut g, 1, "Forest");
        }
        let plains = |g: &Game| g.permanents(0).filter(|&x| g.def_of(x).name == "Plains").count();
        let before = plains(&g);
        let h = hand(&mut g, 0, "Scouting Hawk");
        cast_with(&mut g, h, first);
        assert_eq!(plains(&g) - before, gained, "{extra} more lands");
    }
}

#[test]
fn kuldotha_rebirth_sacrifices_an_artifact_for_goblins_and_feeds_the_beetle() {
    let mut g = game2();
    let beetle = put(&mut g, 0, "Mortician Beetle");
    let orn = put(&mut g, 0, "Ornithopter");
    let k = hand(&mut g, 0, "Kuldotha Rebirth");
    act(&mut g, Action::CastWith(k, orn));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(orn).zone, Zone::Graveyard);
    let goblins = tokens(&g, 0, "Goblin");
    assert_eq!(goblins.len(), 3);
    assert_eq!(g.def_of(goblins[0]).colors, [false, false, false, true, false]);
    assert_eq!(g.obj(beetle).counters, 1, "a player sacrificed a creature");
}

// ---- Batch 5 ----

#[test]
fn bar_the_door_gives_your_creatures_four_toughness() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let s = hand(&mut g, 0, "Bar the Door");
    cast_with(&mut g, s, first);
    assert_eq!((g.power(b), g.toughness(b)), (2, 6));
    assert_eq!(g.toughness(theirs), 2);
}

#[test]
fn ezio_draws_when_an_assassin_connects() {
    let mut g = game2();
    put(&mut g, 0, "Ezio, Blade of Vengeance");
    let a = put(&mut g, 0, "Merciless Harlequin");
    let b = put(&mut g, 0, "Grizzly Bears");
    let before = lib(&g, 0);
    attack_with(&mut g, &[a, b], 1, first);
    finish_combat(&mut g);
    assert_eq!(lib(&g, 0), before - 1, "the Assassin, not the Bear");
}

#[test]
fn flesh_burrower_lends_deathtouch() {
    let mut g = game2();
    let f = put(&mut g, 0, "Flesh Burrower");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[f], 1, pick(vec![obj(b)]));
    assert!(g.keywords(b).has(Keywords::DEATHTOUCH));
}

#[test]
fn battlegrace_angel_exalts_and_gives_the_lone_attacker_lifelink() {
    let mut g = game2();
    put(&mut g, 0, "Battlegrace Angel");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[b], 1, first);
    assert_eq!(g.power(b), 3, "exalted");
    assert!(g.keywords(b).has(Keywords::LIFELINK));
    finish_combat(&mut g);
    assert_eq!(g.players[0].life, 43);
}

#[test]
fn angelic_benediction_exalts_and_taps_a_creature() {
    let mut g = game2();
    put(&mut g, 0, "Angelic Benediction");
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    attack_with(&mut g, &[b], 1, |g: &Game| {
        let l = g.legal_actions();
        for a in [Action::Yes, Action::Target(obj(theirs))] {
            if l.contains(&a) {
                return a;
            }
        }
        l[0]
    });
    assert_eq!(g.power(b), 3, "exalted");
    assert!(g.obj(theirs).tapped);
}

#[test]
fn deafening_clarion_sweeps_and_or_gives_lifelink() {
    let mut g = game2();
    let angel = put(&mut g, 0, "Serra Angel");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Deafening Clarion");
    act(&mut g, Action::CastModal(c, 2));
    settle(&mut g);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(g.obj(angel).damage, 3);
    assert!(g.keywords(angel).has(Keywords::LIFELINK));
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Deafening Clarion");
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert_eq!(g.obj(bear).damage, 0);
    assert!(g.keywords(bear).has(Keywords::LIFELINK));
}

#[test]
fn vandalize_destroys_an_artifact_and_a_land() {
    let mut g = game2();
    let orn = put(&mut g, 1, "Ornithopter");
    let land = put(&mut g, 1, "Forest");
    let v = hand(&mut g, 0, "Vandalize");
    act(&mut g, Action::CastModal(v, 2));
    run(&mut g, pick(vec![obj(orn), obj(land)]));
    assert_eq!(g.obj(orn).zone, Zone::Graveyard);
    assert_eq!(g.obj(land).zone, Zone::Graveyard);
}

#[test]
fn long_forgotten_gohei_pumps_spirits_and_discounts_arcane() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Long-Forgotten Gohei");
    let s = put(&mut g, 0, "Silent Observer");
    assert_eq!((g.power(s), g.toughness(s)), (2, 6));
    let k = hand(&mut g, 0, "Kodama's Reach");
    put(&mut g, 0, "Forest");
    put(&mut g, 0, "Plains");
    assert!(
        g.legal_actions().contains(&Action::Cast(k)),
        "{{2}}{{G}} for {{1}}{{G}}"
    );
}

#[test]
fn gnat_miser_shrinks_opponents_hands() {
    let mut g = game2();
    put(&mut g, 0, "Gnat Miser");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.players[1].hand.len(), 6, "cleanup to six");
}

#[test]
fn knight_captain_of_eos_makes_soldiers_and_fogs_with_one() {
    let mut g = game2();
    let k = hand(&mut g, 0, "Knight-Captain of Eos");
    cast_with(&mut g, k, first);
    let soldiers = tokens(&g, 0, "Soldier");
    assert_eq!(soldiers.len(), 2);
    assert_eq!(g.def_of(soldiers[0]).colors, [true, false, false, false, false]);
    let bear = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Plains");
    let l = g.legal_actions();
    let with = Action::ActivateWith(k, 0, soldiers[0]);
    act(
        &mut g,
        if l.contains(&with) {
            with
        } else {
            Action::Activate(k, 0)
        },
    );
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(soldiers[0])) {
            Action::Pick(soldiers[0])
        } else {
            l[0]
        }
    });
    assert_eq!(tokens(&g, 0, "Soldier").len(), 1, "one sacrificed");
    attack_with(&mut g, &[bear], 1, first);
    finish_combat(&mut g);
    assert_eq!(g.players[1].life, 40, "prevented");
}

#[test]
fn you_come_to_a_river_bounces_or_sneaks() {
    let mut g = game2();
    let orn = put(&mut g, 1, "Ornithopter");
    let r = hand(&mut g, 0, "You Come to a River");
    act(&mut g, Action::CastModal(r, 0));
    run(&mut g, pick(vec![obj(orn)]));
    assert_eq!(g.obj(orn).zone, Zone::Hand);
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let r = hand(&mut g, 0, "You Come to a River");
    act(&mut g, Action::CastModal(r, 1));
    run(&mut g, pick(vec![obj(b)]));
    assert_eq!(g.power(b), 3);
    assert!(g.keywords(b).has(Keywords::UNBLOCKABLE));
}

#[test]
fn earthbending_student_animates_a_land_with_vigilance() {
    let mut g = game2();
    let land = put(&mut g, 0, "Forest");
    let s = hand(&mut g, 0, "Earthbending Student");
    cast_with(&mut g, s, pick(vec![obj(land)]));
    assert!(g.types_of(land).creature);
    assert_eq!(g.obj(land).counters, 2);
    assert_eq!(g.power(land), 2);
    assert!(g.keywords(land).has(Keywords::VIGILANCE));
}

// ---- Batch 6 ----

#[test]
fn charge_of_the_mites_counts_creatures_or_makes_mites() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Charge of the Mites");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(vec![obj(angel)]));
    assert_eq!(g.obj(angel).damage, 3);
    let mut g = game2();
    let c = hand(&mut g, 0, "Charge of the Mites");
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    let mites = tokens(&g, 0, "Phyrexian Mite");
    assert_eq!(mites.len(), 2);
    assert_eq!(g.def_of(mites[0]).toxic, 1);
}

#[test]
fn pollen_shield_hare_pumps_tokens_and_raises_a_creature() {
    let mut g = game2();
    put(&mut g, 0, "Pollen-Shield Hare // Hare Raising");
    let k = hand(&mut g, 0, "Knight-Captain of Eos");
    cast_with(&mut g, k, first);
    let soldiers = tokens(&g, 0, "Soldier");
    assert_eq!((g.power(soldiers[0]), g.toughness(soldiers[0])), (2, 2));
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    let h = hand(&mut g, 0, "Pollen-Shield Hare // Hare Raising");
    act(&mut g, Action::CastOmen(h));
    run(&mut g, pick(vec![obj(b)]));
    assert_eq!(g.obj(h).zone, Zone::Exile, "on an adventure");
    assert_eq!((g.power(b), g.toughness(b)), (4, 4));
    assert!(g.keywords(b).has(Keywords::VIGILANCE));
}

#[test]
fn pentarch_ward_draws_and_protects() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let before = lib(&g, 0);
    let w = hand(&mut g, 0, "Pentarch Ward");
    cast_with(&mut g, w, pick(vec![obj(b)]));
    assert_eq!(g.obj(w).zone, Zone::Battlefield);
    assert_eq!(lib(&g, 0), before - 1);
    assert!(g.obj(w).chosen_color.is_some());
}

#[test]
fn rat_out_shrinks_and_makes_a_rat() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let r = hand(&mut g, 0, "Rat Out");
    cast_with(&mut g, r, pick(vec![obj(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (1, 1));
    let rats = tokens(&g, 0, "Rat");
    assert_eq!(rats.len(), 1);
    assert!(g.def_of(rats[0]).cant_block);
}

#[test]
fn treasure_dredger_pays_a_life_for_treasure() {
    let mut g = game2();
    let t = put(&mut g, 0, "Treasure Dredger");
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    assert_eq!(g.players[0].life, 39);
}

#[test]
fn glassworks_burns_a_creature_and_the_yard_pings_each_opponent_at_four_seats() {
    let mut g = game_n(4);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let room = hand(&mut g, 0, "Glassworks // Shattered Yard");
    cast_with(&mut g, room, pick(vec![obj(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    turn_of(&mut g, 4, 1);
    assert_eq!(life(&g), vec![40, 40, 40, 40], "the Yard is locked");
    let mut g = game_n(4);
    let room = hand(&mut g, 0, "Glassworks // Shattered Yard");
    act(&mut g, Action::CastOmen(room));
    settle(&mut g);
    turn_of(&mut g, 4, 1);
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
}

#[test]
fn chakra_meditation_regrows_and_loots_unless_three_lessons() {
    let mut g = game2();
    let opt = graveyard(&mut g, 0, "Opt");
    let c = hand(&mut g, 0, "Chakra Meditation");
    cast_with(&mut g, c, pick(vec![obj(opt)]));
    assert_eq!(g.obj(opt).zone, Zone::Hand);
    let (cards, before) = (g.players[0].hand.len(), lib(&g, 0));
    cast_with(&mut g, opt, first);
    // Opt draws one, the Meditation draws one and discards one.
    assert_eq!(before - lib(&g, 0), 2);
    assert_eq!(g.players[0].hand.len(), cards - 1 + 2 - 1);
}

#[test]
fn mogg_maniac_sends_its_damage_to_an_opponent_at_four_seats() {
    let mut g = game_n(4);
    let m = put(&mut g, 0, "Mogg Maniac");
    let s = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(s));
    act(&mut g, Action::Target(obj(m)));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        for a in [Action::Mode(0), Action::Target(Target::Player(2))] {
            if l.contains(&a) {
                return a;
            }
        }
        l[0]
    });
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
}

#[test]
fn gluttonous_guest_bleeds_for_life() {
    let mut g = game2();
    let gg = hand(&mut g, 0, "Gluttonous Guest");
    cast_with(&mut g, gg, first);
    let blood = tokens(&g, 0, "Blood");
    assert_eq!(blood.len(), 1);
    let card = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(blood[0], 0, card));
    settle(&mut g);
    assert_ne!(g.obj(blood[0]).zone, Zone::Battlefield, "sacrificed");
    assert_eq!(g.players[0].life, 41);
}

// ---- Batch 7 ----

#[test]
fn recover_regrows_a_creature_and_draws() {
    let mut g = game2();
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    let before = lib(&g, 0);
    let r = hand(&mut g, 0, "Recover");
    cast_with(&mut g, r, pick(vec![obj(b)]));
    assert_eq!(g.obj(b).zone, Zone::Hand);
    assert_eq!(lib(&g, 0), before - 1);
}

#[test]
fn spark_harvest_sacrifices_or_pays_to_destroy() {
    let mut g = game2();
    let fodder = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let s = hand(&mut g, 0, "Spark Harvest");
    let l = g.legal_actions();
    let with = Action::CastWith(s, fodder);
    act(&mut g, if l.contains(&with) { with } else { Action::Cast(s) });
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        for a in [Action::Pick(fodder), Action::Target(obj(angel))] {
            if l.contains(&a) {
                return a;
            }
        }
        l[0]
    });
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    assert_eq!(g.obj(fodder).zone, Zone::Graveyard, "the sacrifice");
}

#[test]
fn steel_golem_stops_your_creature_spells() {
    let mut g = game2();
    put(&mut g, 0, "Steel Golem");
    let b = hand(&mut g, 0, "Grizzly Bears");
    let d = hand(&mut g, 0, "Divination");
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Cast(b)));
    assert!(l.contains(&Action::Cast(d)));
}

fn threaten(card: &str) -> (Game, ObjId) {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    let s = hand(&mut g, 0, card);
    cast_with(&mut g, s, pick(vec![obj(b)]));
    assert_eq!(g.obj(b).controller, 0, "{card}");
    assert!(!g.obj(b).tapped, "{card}");
    assert!(g.keywords(b).has(Keywords::HASTE), "{card}");
    (g, b)
}

#[test]
fn bloody_betrayal_threatens_and_bleeds() {
    let (g, _) = threaten("Bloody Betrayal");
    assert_eq!(tokens(&g, 0, "Blood").len(), 1);
}

#[test]
fn traitorous_blood_threatens_with_trample() {
    let (mut g, b) = threaten("Traitorous Blood");
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(b).controller, 1, "until end of turn");
}

#[test]
fn traitorous_greed_threatens_and_adds_two_mana() {
    let (g, _) = threaten("Traitorous Greed");
    assert_eq!(g.players[0].pool.len(), 2);
}

#[test]
fn goblinslide_pays_one_for_a_hasty_goblin() {
    let mut g = game2();
    put(&mut g, 0, "Goblinslide");
    let d = hand(&mut g, 0, "Divination");
    cast_with(&mut g, d, yes_or_first);
    let goblins = tokens(&g, 0, "Goblin");
    assert_eq!(goblins.len(), 1);
    assert!(g.keywords(goblins[0]).has(Keywords::HASTE));
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, yes_or_first);
    assert_eq!(tokens(&g, 0, "Goblin").len(), 1, "a creature spell");
}

#[test]
fn stronghold_rats_make_every_player_discard_at_four_seats() {
    let mut g = multi(4);
    let r = put(&mut g, 0, "Stronghold Rats");
    let hands: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    attack_with(&mut g, &[r], 2, first);
    finish_combat(&mut g);
    let now: Vec<usize> = (0..4).map(|p| hands[p] - g.players[p].hand.len()).collect();
    assert_eq!(now, vec![1, 1, 1, 1]);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
}

#[test]
fn drowned_secrets_mills_on_blue_spells_at_four_seats() {
    let mut g = game_n(4);
    put(&mut g, 0, "Drowned Secrets");
    let before: Vec<usize> = (0..4).map(|p| lib(&g, p)).collect();
    let o = hand(&mut g, 0, "Opt");
    cast_with(&mut g, o, pick(vec![Target::Player(2)]));
    assert_eq!(before[2] - lib(&g, 2), 2);
    assert_eq!(lib(&g, 3), before[3]);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, pick(vec![Target::Player(2)]));
    assert_eq!(before[2] - lib(&g, 2), 2, "a green spell");
}

#[test]
fn wasteland_viper_bloodrushes() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let v = hand(&mut g, 0, "Wasteland Viper");
    attack_with(&mut g, &[b], 1, first);
    act(&mut g, Action::Activate(v, 0));
    run(&mut g, pick(vec![obj(b)]));
    assert_eq!(g.obj(v).zone, Zone::Graveyard);
    assert_eq!((g.power(b), g.toughness(b)), (3, 4));
    assert!(g.keywords(b).has(Keywords::DEATHTOUCH));
}

#[test]
fn blazing_rootwalla_pumps_once_a_turn() {
    let mut g = game2();
    let r = put(&mut g, 0, "Blazing Rootwalla");
    act(&mut g, Action::Activate(r, 0));
    settle(&mut g);
    assert_eq!(g.power(r), 3);
    assert!(
        !g.legal_actions().contains(&Action::Activate(r, 0)),
        "once each turn"
    );
    assert!(g.def_of(r).mana_ext.madness.is_some());
}

#[test]
fn shepherd_of_the_cosmos_returns_a_cheap_permanent() {
    let mut g = game2();
    let cheap = graveyard(&mut g, 0, "Grizzly Bears");
    let big = graveyard(&mut g, 0, "Serra Angel");
    let s = hand(&mut g, 0, "Shepherd of the Cosmos");
    act(&mut g, Action::Cast(s));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Target(obj(big))), "mana value 5");
        if l.contains(&Action::Target(obj(cheap))) {
            Action::Target(obj(cheap))
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(cheap).zone, Zone::Battlefield);
}

#[test]
fn jaces_erasure_mills_a_chosen_player_per_draw_at_four_seats() {
    let mut g = game_n(4);
    put(&mut g, 0, "Jace's Erasure");
    let before = lib(&g, 2);
    let d = hand(&mut g, 0, "Divination");
    cast_with(&mut g, d, |g: &Game| {
        let l = g.legal_actions();
        for a in [Action::Yes, Action::Target(Target::Player(2))] {
            if l.contains(&a) {
                return a;
            }
        }
        l[0]
    });
    assert_eq!(before - lib(&g, 2), 2);
}

#[test]
fn venom_grows_on_each_death_and_draws_for_villains() {
    let mut g = game2();
    let v = put(&mut g, 0, "Venom, Eddie Brock");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let before = lib(&g, 0);
    murder(&mut g, bear, first);
    assert_eq!(g.obj(v).counters, 1);
    assert_eq!(lib(&g, 0), before, "not a Villain");
    let villain = put(&mut g, 1, "Batroc the Leaper");
    murder(&mut g, villain, first);
    assert_eq!(g.obj(v).counters, 2);
    assert_eq!(lib(&g, 0), before - 1, "a Villain");
}

// ---- Batch 8 ----

#[test]
fn tui_and_la_draw_when_tapped_and_grow_when_untapped() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tui and La, Moon and Ocean");
    let before = lib(&g, 0);
    attack_with(&mut g, &[t], 1, first);
    finish_combat(&mut g);
    assert_eq!(lib(&g, 0), before - 1, "tapped to attack");
    assert_eq!(g.obj(t).counters, 0);
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(t).counters, 1, "untapped in the untap step");
}

#[test]
fn infested_fleshcutter_makes_a_mite_per_attack() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let e = put(&mut g, 0, "Infested Fleshcutter");
    act(&mut g, Action::Activate(e, 0));
    run(&mut g, pick(vec![obj(b)]));
    assert_eq!(g.power(b), 4);
    attack_with(&mut g, &[b], 1, first);
    let mites = tokens(&g, 0, "Phyrexian Mite");
    assert_eq!(mites.len(), 1);
    assert_eq!(g.def_of(mites[0]).toxic, 1);
}

#[test]
fn succumb_to_the_cold_stuns_one_or_two_distinct_creatures() {
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Serra Angel");
    let s = hand(&mut g, 0, "Succumb to the Cold");
    act(&mut g, Action::Cast(s));
    act(&mut g, Action::Target(obj(a)));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(a))),
        "one target word: distinct"
    );
    run(&mut g, pick(vec![obj(b)]));
    assert!(g.obj(a).tapped && g.obj(b).tapped);
    turn_of(&mut g, 4, 1);
    assert!(
        g.obj(a).tapped && g.obj(b).tapped,
        "the stun counters keep them tapped"
    );
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 1, "Serra Angel");
    let s = hand(&mut g, 0, "Succumb to the Cold");
    act(&mut g, Action::Cast(s));
    act(&mut g, Action::Target(obj(a)));
    assert!(g.legal_actions().contains(&Action::No), "one target is enough");
}

#[test]
fn oji_gains_scries_and_blinks_on_the_second_spell() {
    let mut g = game2();
    let o = hand(&mut g, 0, "Oji, the Exquisite Blade");
    cast_with(&mut g, o, first);
    assert_eq!(g.players[0].life, 42);
    let mut g = game2();
    put(&mut g, 0, "Oji, the Exquisite Blade");
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    let x = hand(&mut g, 0, "Opt");
    cast_with(&mut g, x, first);
    assert!(g.obj(b).tapped, "the first spell");
    let y = hand(&mut g, 0, "Opt");
    cast_with(&mut g, y, pick(vec![obj(b)]));
    let back = named(&g, 0, "Grizzly Bears");
    assert_eq!(back.len(), 1);
    assert!(!g.obj(back[0]).tapped, "a new object");
}

#[test]
fn hypnotic_siren_bestowed_steals_and_lifts_a_creature() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Grizzly Bears");
    let h = hand(&mut g, 0, "Hypnotic Siren");
    assert!(g.legal_actions().contains(&Action::CastAlternative(h)));
    act(&mut g, Action::CastAlternative(h));
    run(&mut g, pick(vec![obj(angel)]));
    assert_eq!(g.obj(h).attached_to.map(|a| a.0), Some(angel));
    assert_eq!(g.obj(angel).controller, 0);
    assert_eq!((g.power(angel), g.toughness(angel)), (3, 3));
    assert!(g.keywords(angel).has(Keywords::FLYING));
}

#[test]
fn nemata_makes_saprolings_and_sacrifices_one_to_pump_them() {
    let mut g = game2();
    let n = put(&mut g, 0, "Nemata, Grove Guardian");
    act(&mut g, Action::Activate(n, 0));
    settle(&mut g);
    act(&mut g, Action::Activate(n, 0));
    settle(&mut g);
    let saps = tokens(&g, 0, "Saproling");
    assert_eq!(saps.len(), 2);
    let def = g.obj(saps[0]).def;
    let theirs = g.add_card(1, def, Zone::Battlefield);
    let l = g.legal_actions();
    let with = Action::ActivateWith(n, 1, saps[0]);
    act(
        &mut g,
        if l.contains(&with) {
            with
        } else {
            Action::Activate(n, 1)
        },
    );
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(saps[0])) {
            Action::Pick(saps[0])
        } else {
            l[0]
        }
    });
    assert_ne!(g.obj(saps[0]).zone, Zone::Battlefield, "sacrificed");
    assert_eq!((g.power(saps[1]), g.toughness(saps[1])), (2, 2));
    assert_eq!(g.power(theirs), 2, "every Saproling");
}

#[test]
fn jace_ingenious_mind_mage_draws_untaps_and_steals_three() {
    let mut g = game2();
    let j = put(&mut g, 0, "Jace, Ingenious Mind-Mage");
    let before = lib(&g, 0);
    act(&mut g, Action::Loyalty(j, 0));
    settle(&mut g);
    assert_eq!(lib(&g, 0), before - 1);
    let mut g = game2();
    let j = put(&mut g, 0, "Jace, Ingenious Mind-Mage");
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    act(&mut g, Action::Loyalty(j, 1));
    settle(&mut g);
    assert!(!g.obj(b).tapped);
    let mut g = game2();
    let j = put(&mut g, 0, "Jace, Ingenious Mind-Mage");
    g.objects[j.0 as usize].loyalty = 9;
    let theirs: Vec<ObjId> = (0..3).map(|_| put(&mut g, 1, "Grizzly Bears")).collect();
    act(&mut g, Action::Loyalty(j, 2));
    run(&mut g, pick(theirs.iter().map(|&x| obj(x)).collect()));
    assert!(theirs.iter().all(|&x| g.obj(x).controller == 0));
    turn_of(&mut g, 4, 1);
    assert!(
        theirs.iter().all(|&x| g.obj(x).controller == 0),
        "for as long as the game lasts"
    );
}
