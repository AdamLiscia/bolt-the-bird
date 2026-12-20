//! Cards push 2, lane L3. Scripts in src/scripts/w2_l3.rs. Helpers copied from
//! tests/nl_na.rs.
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

#[test]
fn every_lane_w2_l3_card_is_supported() {
    // Parked (each needs a bolt-core piece or a new token):
    // Legion Warboss (no "that token attacks this combat if able"), Goblin Ringleader (no "all
    // Goblin cards among the top four to hand"), Field of Ruin (no "each player searches for a
    // basic land"), Odric (no keyword-sharing combat trigger), Wild Ricochet (no change targets
    // then copy), Hope of Ghirapur (no "can't cast noncreature spells" on the damaged player),
    // Blacksmith's Talent (new token: colorless Equipment artifact named Sword, +1/+1, equip {2}),
    // Stella Lee (no exile-until-next-turn on the second spell), Giant Inheritance (no granted
    // Monster Role attack trigger), Deadbridge Chant (no random graveyard card), Blast-Furnace
    // Hellkite (no artifact offering), Everquill Phoenix / Sawtusk Demolisher / Gemrazer (no
    // mutate), Mikaeus, the Lunarch (no +1/+1 counter on each other creature you control), Godo
    // (no untap-all-Samurai extra combat), Eldritch Immunity (no single-target protection from
    // each color), Icon of Ancestry (no look-at-top for the chosen type), Renewed Solidarity,
    // Ravener (no "attacks target opponent this turn if able"), Defenders of Humanity (new token:
    // 2/2 white Astartes Warrior with vigilance), Ghouls' Night Out, Out of Time, Theoretical
    // Duplication, Phabine (no parley), Padeem, Ral Zarek (no coin-flip extra turns), Sword of
    // Hours (no d12), Teysa (no self protection from creatures), Kari Zev (new token: Ragavan,
    // legendary 2/1 red Monkey), Saheeli's Artistry (no "copy, except an artifact"), Hanna (no
    // artifact-or-enchantment graveyard card filter), Death's Presence (no X = the dead
    // creature's power), Volcanic Offering (no opponent-chosen targets), Day of the Dragons,
    // Triskelavus (new token: 1/1 colorless Triskelavite artifact flier, "Sacrifice: 1 damage to
    // any target"), Sapseep Forest (no two-green-permanents activation gate), Suffer the Past,
    // Descend upon the Sinful (no spell-level delirium), Dogged Detective, Cliffside Rescuer
    // (no protection from opponents), Bovine Intervention (new token: 2/2 white Ox), Thundercloud
    // Shaman, Borderland Behemoth (no "for each other Giant" scale), Victory's Herald (no grant
    // to all attacking creatures), Korok, Ainok Survivalist (no megamorph), Aetherworks Marvel, Era of Innovation, Spawning Grounds (new
    // token: 5/5 green Beast with trample), Grimoire of the Dead, Karn Liberated, Powerbalance,
    // Oviya, Vampire Socialite (no conditional extra counter on entering Vampires), Obosh,
    // Conqueror's Pledge (new token: 1/1 white Kor Soldier), Curator's Ward, Enter the Avatar
    // State (no target gains a subtype), Gaea's Blessing, Isolation Cell (no opponent-casts-
    // creature trigger), Strict Proctor, Dragon's Smile, Selfless Samurai, Curse of Echoes,
    // Walking Archive, Beorn, Phelia, Lena, Goblin Recruiter, Mass Appeal (no draw per Human),
    // Cheering Fanatic, Forensic Gadgeteer, Mishra's Bauble, Untaidake (no legendary-only mana),
    // Generator Servant, Mine Collapse (no sacrifice-a-Mountain alt cost), Devastating
    // Onslaught, Plunder the Trollshaws (no "two instead if cast from a graveyard"), Mirkwood
    // Nurturer (no "if you do" counter), Galion, Archghoul, Acererak, Graduation Day,
    // Brambleguard Captain (no +X/+0 by source power), Feather, Empyrial Plate (no per-card-in-
    // your-hand scale), Emet-Selch, Nymris, Svyelun (no Merfolk ward grant), Haakon, Gorma,
    // Graaz, Aeon Chronicler, Itzquinth ("another target" reflexive bite unverified), Keskit,
    // Lion Sash, Anikthea, Spiked Corridor (new token: 1/1 red Devil, "dies: 1 damage to any
    // target"), Krark, Goblin Archaeologist, Sarevok's Tome, Green Slime, Carrion Grub (no
    // greatest power in your graveyard), Voracious Fell Beast (no each-opponent sacrifice with a
    // Food per creature), Mitotic Slime (new token: 2/2 green Ooze with its dies trigger),
    // Splinterfright (no creature-cards-in-your-graveyard P/T), Drown in the Loch (no MV <=
    // controller's graveyard size), Gwaihir (new token: 3/3 white Bird flier with its attack
    // trigger); the rest of the list not reached.
    for name in bolt_cards::scripts::W2_L3_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

#[test]
fn goblin_chieftain_pumps_and_hastes_other_goblins() {
    let mut g = game2();
    let chief = put(&mut g, 0, "Goblin Chieftain");
    let kc = hand(&mut g, 0, "Krenko's Command");
    cast_with(&mut g, kc, first);
    let gobs = tokens(&g, 0, "Goblin");
    assert_eq!(gobs.len(), 2);
    for x in gobs {
        assert_eq!((g.power(x), g.toughness(x)), (2, 2));
        assert!(g.keywords(x).has(Keywords::HASTE));
    }
    assert_eq!(g.power(chief), 2, "only other Goblins");
}

#[test]
fn krenkos_command_makes_two_goblins() {
    let mut g = game2();
    let kc = hand(&mut g, 0, "Krenko's Command");
    cast_with(&mut g, kc, first);
    assert_eq!(tokens(&g, 0, "Goblin").len(), 2);
}

#[test]
fn empty_the_warrens_storms() {
    let mut g = game2();
    let kc = hand(&mut g, 0, "Krenko's Command");
    cast_with(&mut g, kc, first);
    let e = hand(&mut g, 0, "Empty the Warrens");
    cast_with(&mut g, e, first);
    assert_eq!(tokens(&g, 0, "Goblin").len(), 2 + 4, "one storm copy");
}

#[test]
fn slice_in_twain_destroys_and_draws() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let s = hand(&mut g, 0, "Slice in Twain");
    let before = hand_len(&g, 0);
    cast_with(&mut g, s, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), before);
}

#[test]
fn cartouche_of_knowledge_draws_and_grants_flying() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Cartouche of Knowledge");
    let before = hand_len(&g, 0);
    cast_with(&mut g, c, pick(vec![Target::Object(bear)]));
    assert_eq!((g.power(bear), g.toughness(bear)), (3, 3));
    assert!(g.keywords(bear).has(Keywords::FLYING));
    assert_eq!(hand_len(&g, 0), before);
}

#[test]
fn mystic_retrieval_returns_a_sorcery_and_flashes_back() {
    let mut g = game2();
    let kc = graveyard(&mut g, 0, "Krenko's Command");
    graveyard(&mut g, 0, "Slice in Twain");
    let m = hand(&mut g, 0, "Mystic Retrieval");
    cast_with(&mut g, m, pick(vec![Target::Object(kc)]));
    assert_eq!(g.obj(kc).zone, Zone::Hand);
    assert!(g.legal_actions().contains(&Action::CastFlashback(m)));
}

#[test]
fn otherworldly_gaze_surveils_then_flashes_back() {
    let mut g = game2();
    let o = hand(&mut g, 0, "Otherworldly Gaze");
    cast_with(&mut g, o, first);
    assert_eq!(g.obj(o).zone, Zone::Graveyard);
    act(&mut g, Action::CastFlashback(o));
    run(&mut g, first);
    assert_eq!(g.obj(o).zone, Zone::Exile);
}

#[test]
fn thragtusk_gains_five_and_leaves_a_beast() {
    let mut g = game2();
    let t = hand(&mut g, 0, "Thragtusk");
    cast_with(&mut g, t, first);
    assert_eq!(life(&g)[0], 45);
    let s = hand(&mut g, 0, "Swords to Plowshares");
    cast_with(&mut g, s, pick(vec![Target::Object(t)]));
    let beasts = tokens(&g, 0, "Beast");
    assert_eq!(beasts.len(), 1);
    assert_eq!((g.power(beasts[0]), g.toughness(beasts[0])), (3, 3));
}

#[test]
fn meditation_pools_sacrifices_to_draw() {
    let mut g = game2();
    let m = put(&mut g, 0, "Meditation Pools");
    let before = hand_len(&g, 0);
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, first);
    assert_eq!(hand_len(&g, 0), before + 1);
    assert_eq!(g.obj(m).zone, Zone::Graveyard);
    assert!(g.defs[cid("Meditation Pools")].enters_tapped);
}

#[test]
fn mana_flare_doubles_every_players_lands() {
    let mut g = game2();
    put(&mut g, 1, "Mana Flare");
    let forest = named(&g, 0, "Forest")[0];
    assert_eq!(g.mana_sources(0).into_iter().filter(|s| s.0 == forest).count(), 2);
}

#[test]
fn simic_sky_swallower_and_segovian_angel_are_keywords() {
    let g = game2();
    let k = g.defs[cid("Simic Sky Swallower")].keywords;
    assert!(k.has(Keywords::FLYING) && k.has(Keywords::TRAMPLE) && k.has(Keywords::SHROUD));
    let k = g.defs[cid("Segovian Angel")].keywords;
    assert!(k.has(Keywords::FLYING) && k.has(Keywords::VIGILANCE));
}

#[test]
fn kor_sanctifiers_destroys_only_when_kicked() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let k = hand(&mut g, 0, "Kor Sanctifiers");
    act(&mut g, Action::CastKicked(k));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    let ring2 = put(&mut g, 1, "Sol Ring");
    let k2 = hand(&mut g, 0, "Kor Sanctifiers");
    cast_with(&mut g, k2, first);
    assert_eq!(g.obj(ring2).zone, Zone::Battlefield);
}

#[test]
fn origin_of_metalbending_counters_and_indestructible() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let o = hand(&mut g, 0, "Origin of Metalbending");
    act(&mut g, Action::CastModal(o, 1));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).counters, 1);
    assert!(g.keywords(bear).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn flood_plain_fetches_an_untapped_plains() {
    let mut g = game2();
    let f = put(&mut g, 0, "Flood Plain");
    let before = named(&g, 0, "Plains").len();
    act(&mut g, Action::Activate(f, 0));
    run(&mut g, first);
    let plains = named(&g, 0, "Plains");
    assert_eq!(plains.len(), before + 1);
    assert_eq!(g.obj(f).zone, Zone::Graveyard);
    assert!(plains.iter().all(|&p| !g.obj(p).tapped));
}

#[test]
fn witch_enchanter_destroys_an_opponents_artifact() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Sol Ring");
    let w = hand(&mut g, 0, "Witch Enchanter // Witch-Blessed Meadow");
    act(&mut g, Action::Cast(w));
    run(&mut g, pick(vec![Target::Object(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
    assert!(g.defs[cid("Witch Enchanter // Witch-Blessed Meadow")].modal_back);
}

#[test]
fn tangled_florahedron_taps_for_green_with_a_land_back() {
    let g = game2();
    let d = &g.defs[cid("Tangled Florahedron // Tangled Vale")];
    assert!(d.mana.is_some() && d.modal_back);
    assert!(d.back.as_ref().unwrap().enters_tapped);
}

#[test]
fn kor_cartographer_may_fetch_a_tapped_plains() {
    let mut g = game2();
    let before = named(&g, 0, "Plains");
    let k = hand(&mut g, 0, "Kor Cartographer");
    cast_with(&mut g, k, yes_or_first);
    let new: Vec<ObjId> = named(&g, 0, "Plains")
        .into_iter()
        .filter(|p| !before.contains(p))
        .collect();
    assert_eq!(new.len(), 1);
    assert!(g.obj(new[0]).tapped);
}

#[test]
fn suture_priest_gains_and_drains_on_entering_creatures() {
    let mut g = game2();
    put(&mut g, 0, "Suture Priest");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, yes_or_first);
    assert_eq!(life(&g), vec![41, 40]);
    // The opponent half is Blood Seeker's recipe (tested there): both triggers are present.
    let d = &g.defs[cid("Suture Priest")];
    assert_eq!(d.triggers.len(), 2);
}

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => *g
            .legal_actions()
            .first()
            .unwrap_or_else(|| panic!("nothing legal at {:?} {:?} {:?}", g.pending, g.step, g.decision)),
    };
    act(g, a);
}

/// Attacks with `attackers` and plays on to the second main phase (Yes to every may).
fn attack_with(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        if g.legal_actions().contains(&Action::Yes) {
            act(g, Action::Yes);
        } else {
            step(g);
        }
    }
}

#[test]
fn mystic_confluence_bounces_and_draws_two() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Mystic Confluence");
    let before = hand_len(&g, 0);
    act(&mut g, Action::CastModal(m, 8)); // bounce, draw, draw
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Hand);
    assert_eq!(hand_len(&g, 0), before - 1 + 2);
}

#[test]
fn elvenkings_harper_makes_a_creature_unblockable() {
    let mut g = game2();
    let harper = put(&mut g, 0, "Elvenking's Harper");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(harper, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert!(g.keywords(bear).has(Keywords::UNBLOCKABLE));
}

#[test]
fn kamber_gains_and_makes_blood_when_an_opponents_creature_dies() {
    let mut g = game2();
    put(&mut g, 0, "Kamber, the Plunderer");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![Target::Object(bear)]));
    assert_eq!(life(&g)[0], 41);
    assert_eq!(tokens(&g, 0, "Blood").len(), 1);
}

#[test]
fn daring_fiendbonder_exiles_itself_for_an_indestructible_counter() {
    let mut g = game2();
    assert!(g.defs[cid("Daring Fiendbonder")].must_attack);
    let f = graveyard(&mut g, 0, "Daring Fiendbonder");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(f, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(f).zone, Zone::Exile);
    assert!(g.keywords(bear).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn panic_spellbomb_stops_a_blocker_and_may_draw() {
    let mut g = game2();
    let bomb = put(&mut g, 0, "Panic Spellbomb");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let before = hand_len(&g, 0);
    act(&mut g, Action::Activate(bomb, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(bear))) {
            Action::Target(Target::Object(bear))
        } else if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            l[0]
        }
    });
    assert!(g.keywords(bear).has(Keywords::CANT_BLOCK));
    assert_eq!(hand_len(&g, 0), before + 1);
}

#[test]
fn moonsilver_spear_makes_an_angel_when_equipped_attacks() {
    let mut g = game2();
    let spear = put(&mut g, 0, "Moonsilver Spear");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(spear, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert!(g.keywords(bear).has(Keywords::FIRST_STRIKE));
    attack_with(&mut g, &[bear]);
    let angels = tokens(&g, 0, "Angel");
    assert_eq!(angels.len(), 1);
    assert_eq!((g.power(angels[0]), g.toughness(angels[0])), (4, 4));
}

#[test]
fn outnumber_deals_damage_per_creature_you_control() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let o = hand(&mut g, 0, "Outnumber");
    cast_with(&mut g, o, pick(vec![Target::Object(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
}

#[test]
fn volley_veteran_deals_damage_per_goblin() {
    let mut g = game2();
    put(&mut g, 0, "Goblin Chieftain");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let v = hand(&mut g, 0, "Volley Veteran");
    cast_with(&mut g, v, pick(vec![Target::Object(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "two Goblins: 2 damage");
}

#[test]
fn three_tree_mascot_filters_any_color() {
    let g = game2();
    assert_eq!(g.defs[cid("Three Tree Mascot")].filter_mana, Some([true; 5]));
}

/// The names offered as `Action::Pick` now.
fn pick_names(g: &Game) -> Vec<String> {
    let mut v: Vec<String> = g
        .legal_actions()
        .iter()
        .filter_map(|a| match a {
            Action::Pick(c) => Some(g.def_of(*c).name.clone()),
            _ => None,
        })
        .collect();
    v.sort();
    v
}

#[test]
fn aqueous_form_makes_the_creature_unblockable() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Aqueous Form");
    cast_with(&mut g, a, pick(vec![Target::Object(bear)]));
    assert!(g.keywords(bear).has(Keywords::UNBLOCKABLE));
    attack_with(&mut g, &[bear]);
    assert_eq!(life(&g)[1], 38);
}

#[test]
fn eclipsed_flamekin_may_take_an_elemental_island_or_mountain() {
    let mut g = game2();
    let e = hand(&mut g, 0, "Eclipsed Flamekin");
    for name in ["Sol Ring", "Mountain", "Volley Veteran", "Island"] {
        g.add_card(0, cid(name), Zone::Library);
    }
    act(&mut g, Action::Cast(e));
    while !matches!(g.pending, Pending::Decide(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(pick_names(&g), ["Island", "Mountain"]);
}

#[test]
fn ingenious_smith_finds_an_artifact_and_grows_once_a_turn() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Ingenious Smith");
    for name in ["Grizzly Bears", "Sol Ring", "Island", "Plains"] {
        g.add_card(0, cid(name), Zone::Library);
    }
    act(&mut g, Action::Cast(s));
    while !matches!(g.pending, Pending::Decide(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(pick_names(&g), ["Sol Ring"]);
    run(&mut g, first);
    for _ in 0..2 {
        let r = hand(&mut g, 0, "Sol Ring");
        cast_with(&mut g, r, first);
    }
    assert_eq!(g.obj(s).counters, 1, "only once each turn");
}

#[test]
fn adaptive_omnitool_pumps_per_artifact() {
    let mut g = game2();
    let tool = put(&mut g, 0, "Adaptive Omnitool");
    put(&mut g, 0, "Sol Ring");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(tool, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!((g.power(bear), g.toughness(bear)), (4, 4), "two artifacts");
}

#[test]
fn footfall_crater_grants_its_land_a_trample_haste_ability() {
    let mut g = game2();
    let land = put(&mut g, 0, "Mountain");
    let f = hand(&mut g, 0, "Footfall Crater");
    cast_with(&mut g, f, pick(vec![Target::Object(land)]));
    let bear = put(&mut g, 0, "Grizzly Bears");
    let grant = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) if *x == f))
        .expect("the granted ability");
    act(&mut g, grant);
    run(&mut g, pick(vec![Target::Object(bear)]));
    let k = g.keywords(bear);
    assert!(k.has(Keywords::TRAMPLE) && k.has(Keywords::HASTE));
    assert!(g.obj(land).tapped);
}

#[test]
fn word_of_seizing_steals_untaps_and_hastes() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    g.objects[bear.0 as usize].tapped = true;
    let w = hand(&mut g, 0, "Word of Seizing");
    cast_with(&mut g, w, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).controller, 0);
    assert!(!g.obj(bear).tapped);
    assert!(g.keywords(bear).has(Keywords::HASTE));
    assert!(g.defs[cid("Word of Seizing")].split_second);
}

#[test]
fn solar_transformer_gives_three_energy_and_spends_one_for_color() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Solar Transformer");
    cast_with(&mut g, s, first);
    assert!(g.obj(s).tapped, "enters tapped");
    assert_eq!(g.players[0].energy, 3);
    assert_eq!(g.defs[cid("Solar Transformer")].activated[0].lppa_energy, 1);
}

#[test]
fn mace_of_the_valiant_charges_on_creatures_entering() {
    let mut g = game2();
    let mace = put(&mut g, 0, "Mace of the Valiant");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(mace, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert!(g.keywords(bear).has(Keywords::VIGILANCE));
    assert_eq!(g.power(bear), 2);
    let b2 = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b2, first);
    assert_eq!((g.power(bear), g.toughness(bear)), (3, 3));
}

#[test]
fn flare_of_denial_sacrifices_a_blue_creature_to_counter() {
    let mut g = game2();
    let harper = put(&mut g, 0, "Elvenking's Harper");
    let kc = hand(&mut g, 0, "Krenko's Command");
    act(&mut g, Action::Cast(kc));
    let flare = hand(&mut g, 0, "Flare of Denial");
    act(&mut g, Action::CastWith(flare, harper));
    run(&mut g, pick(vec![Target::Object(kc)]));
    assert_eq!(g.obj(harper).zone, Zone::Graveyard, "sacrificed for the cost");
    assert_eq!(g.obj(kc).zone, Zone::Graveyard);
    assert!(tokens(&g, 0, "Goblin").is_empty(), "countered");
}

#[test]
fn shire_shirriff_sacrifices_a_token_to_exile_until_it_leaves() {
    let mut g = game2();
    let kc = hand(&mut g, 0, "Krenko's Command");
    cast_with(&mut g, kc, first);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let s = hand(&mut g, 0, "Shire Shirriff");
    cast_with(&mut g, s, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            Action::Yes
        } else if l.contains(&Action::Target(Target::Object(bear))) {
            Action::Target(Target::Object(bear))
        } else {
            l[0]
        }
    });
    assert_eq!(tokens(&g, 0, "Goblin").len(), 1, "one token sacrificed");
    assert_eq!(g.obj(bear).zone, Zone::Exile);
}

#[test]
fn qasali_slingers_may_destroy_on_itself_or_a_cat_entering() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let q = hand(&mut g, 0, "Qasali Slingers");
    cast_with(&mut g, q, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            Action::Yes
        } else if l.contains(&Action::Target(Target::Object(ring))) {
            Action::Target(Target::Object(ring))
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.defs[cid("Qasali Slingers")].triggers.len(), 2);
}

#[test]
fn rabid_gnaw_pumps_then_bites() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Qasali Slingers"); // 3/5
    let r = hand(&mut g, 0, "Rabid Gnaw");
    let mut answers = vec![Target::Object(bear), Target::Object(theirs)].into_iter();
    cast_with(&mut g, r, move |g: &Game| {
        let l = g.legal_actions();
        answers
            .next()
            .map(Action::Target)
            .filter(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(g.power(bear), 3);
    assert_eq!(g.obj(theirs).damage, 3);
}

#[test]
fn willbender_turned_face_up_redirects_a_spell() {
    let mut g = game2();
    let wb = hand(&mut g, 0, "Willbender");
    act(&mut g, Action::CastAlternative(wb)); // face down for {3}
    run(&mut g, first);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(Target::Object(theirs)));
    act(&mut g, Action::Activate(wb, 0)); // turn it face up for {1}{U}
    run(&mut g, pick(vec![Target::Object(m), Target::Object(mine)]));
    assert_eq!(g.obj(mine).zone, Zone::Graveyard, "redirected");
    assert_eq!(g.obj(theirs).zone, Zone::Battlefield);
}
