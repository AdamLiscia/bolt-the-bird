//! Cards push 5, lane J. Scripts in src/scripts/w5_j.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

/// Answers with the first of `want` that is legal, else Yes, else the first legal action.
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .copied()
            .find(|a| l.contains(a))
            .unwrap_or_else(|| yes_or_first(g))
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.def_of(x).types.land && g.obj(x).tapped)
        .count()
}

/// Passes and answers until the stack is empty, casting `card` whenever that's offered.
fn run_casting(g: &mut Game, card: ObjId) {
    for _ in 0..300 {
        let l = g.legal_actions();
        if l.contains(&Action::Cast(card)) {
            act(g, Action::Cast(card));
        } else if g.items.is_empty() && g.triggered.is_empty() && matches!(g.pending, Pending::Priority(_)) {
            return;
        } else if matches!(g.pending, Pending::Priority(_)) {
            act(g, Action::PassPriority);
        } else {
            act(g, yes_or_first(g));
        }
    }
    panic!("stuck at {:?}", g.pending);
}

#[test]
fn every_lane_w5_j_card_is_supported() {
    // Parked, one line per card:
    // Twitch: [needs:other] GrowPcEffect::MayTapOrUntap is only answered while the round-11 gate (`grpc.on`) is on, which only a card with a gr_pc piece opens; Twitch has none, so its "you may" is never asked (core TapOrUntap would force the toggle)
    // Poppet Stitcher // Poppet Factory: [needs:other] the back's "creature tokens you control lose all abilities and have base power and toughness 3/3"; the upkeep transform needs a three-or-more-creature-tokens condition
    // Kura, the Boundless Sky: [needs:token=X/X green Spirit creature] X the lands you control (only the colorless endure Spirit exists)
    // Final Showdown: [needs:choice] choose a creature you control without targeting as it resolves, for spree's second mode
    // Oltec Matterweaver: [needs:token=1/1 colorless Gnome artifact creature][needs:copy] a token copy of target artifact token you control
    // Harald Unites the Elves: [needs:zone-cast][needs:keyword-trigger] put an Elf or Tyvar card from your graveyard onto the battlefield; chapter III's "whenever an Elf you control attacks this turn"
    // Éomer, Marshal of Rohan: [needs:keyword-trigger] "one or more other attacking legendary creatures you control die", once each turn, with an extra combat after this phase
    // Glorious Sunrise: [needs:branch] a mode granting a land "{T}: Add {G}{G}{G}" until end of turn, and a draw only if you control a creature with power 3 or greater
    // Angel of Jubilation: [needs:cost] players can't pay life or sacrifice creatures to cast spells or activate abilities
    // Akroma, Vision of Ixidor: [needs:count] +1/+1 per keyword among fifteen named ones, per creature, each combat
    // Lurrus of the Dream-Den: [needs:zone-cast] once each turn, cast a permanent spell with mana value 2 or less from your graveyard; companion
    // The Lord of the Eagles: [needs:cost] cost reduction by total power of your creatures with flying
    // Cut // Ribbons: [needs:zone-cast] Ribbons' {X} on an aftermath half ("each opponent loses X life")
    // Tithing Blade // Consuming Sepulcher: [needs:cost] craft with exactly one creature (only "one or more creatures" exists)
    // Zirilan of the Claw: [needs:other] the searched-for Dragon gains haste and is exiled at the beginning of the next end step
    // Inquisitive Glimmer: [needs:cost] unlock costs you pay cost {1} less
    // Myra the Magnificent: [needs:other] Attractions
    // Mana Short: [needs:other] tap all lands target player controls and that player loses all unspent mana
    // Thawing Glaciers: [needs:other] return this land to its owner's hand at the beginning of the next cleanup step
    // Grievous Wound: [needs:other] enchanted player can't gain life; when dealt damage, they lose half their life
    // Rushed Rebirth: [needs:other] a delayed "when that creature dies this turn" trigger searching by lesser mana value
    // Jiang Yanggu, Wildcrafter: [needs:counters] creatures you control with a +1/+1 counter have "{T}: Add one mana of any color"
    // Construct a Cosmic Cube: [needs:other] "When you do" only if it was sacrificed; controlling an opponent's turn
    // Green Goblin, Nemesis: [needs:keyword-trigger] "whenever you discard a nonland card" / "a land card", each one
    // Kefka, Court Mage // Kefka, Ruler of Ruin: [needs:count] draw a card for each card type among the cards discarded this way
    // Shadow of Mortality: [needs:cost] costs {X} less, X the life below your starting life total
    // See the Truth: [needs:branch][needs:zone-cast] all three to hand if cast from anywhere other than your hand
    // Rocket-Powered Goblin Glider: [needs:zone-cast][needs:branch] an "if it was cast from your graveyard" condition for an enters trigger
    // Ashling, Flame Dancer: [needs:other] red mana kept between steps; magecraft on copies; second- and third-resolution riders
    // Frenzied Saddlebrute: [needs:other] all creatures can attack your opponents as though they had haste
    // Seifer Almasy: [needs:zone-cast] free graveyard cast of a targeted instant or sorcery on combat damage; double strike for any creature attacking alone
    // Calix, Guided by Fate: [needs:copy][needs:keyword-trigger] a token copy of a nonlegendary enchantment you control when Calix or an enchanted creature deals combat damage, once each turn
    // Earthquake Dragon: [needs:cost] costs {X} less, X the total mana value of Dragons you control
    // Ancient Adamantoise: [needs:other] damage redirection to this creature, and damage that stays through cleanup
    // Kingpin, Wilson Fisk: [needs:keyword-trigger] "whenever you sacrifice Kingpin or another creature", once each turn
    // Another Round: [needs:choice] exile any number of creatures you control and return them, X more times
    // Catharsis: [needs:cost] colours-spent choice — castable only from a single-colour pool, so {W}{W}{R}{R} can't be paid to get both effects
    // Goro-Goro, Disciple of Ryusei: [needs:token=5/5 red Dragon Spirit creature with flying][needs:branch] activate only if you control an attacking modified creature
    // Mishra's Workshop: [needs:other] mana spendable only on artifact spells (not abilities; the Powerstone restriction allows abilities)
    // Clear the Mind: [needs:other] target player shuffles their graveyard into their library
    // Dowsing Device // Geode Grotto: [needs:branch] transform if you control four or more artifacts, inside the trigger; the back's +X/+0 by artifacts
    // Eden, Seat of the Sanctum: [needs:branch] "you may sacrifice this land. When you do" reflexive trigger
    // Bonny Pall, Clearcutter: [needs:token=Beau, legendary blue Ox creature, P/T each equal to the lands you control] and a land from hand or graveyard on attack
    // Iridescent Hornbeetle: [needs:count] +1/+1 counters you've put on creatures this turn
    // Shadow of the Second Sun: [needs:other] an additional beginning phase after enchanted player's postcombat main
    // Aloy, Savior of Meridian: [needs:count] discover X, X the greatest power among the attacking artifact creatures
    // Preston, the Vanisher: [needs:copy][needs:cost] a token copy that's a 0/1 white Illusion; sacrifice five Illusions
    // Roxanne, Starfall Savant: [needs:token=Meteorite, colorless artifact with "When this token enters, it deals 2 damage to any target" and "{T}: Add one mana of any color."] and mana doubling for artifact tokens
    // Heartwood Crafter // Soul Tether: [needs:other] mana that can't be spent to cast spells from your hand
    // Headliner Scarlett: [needs:multiplayer] creatures target player controls can't block this turn; upkeep exile face down, playable this turn
    // Dr. Joseph M'Benga: [needs:counters] doubling every kind of counter put on creatures you control
    // Court of Garenbrig: [needs:counters] distribute two +1/+1 counters among up to two targets, then double counters if monarch
    // Sandman's Quicksand: [needs:branch] another effect if the mayhem cost was paid
    // Danitha, Benalia's Hope: [needs:zone-cast] put an Aura or Equipment card from your hand or graveyard onto the battlefield attached to it
    // Loot, the Nexus: [needs:count] one chosen colour, amount by different powers among your creatures
    // Tamiyo, Collector of Tales: [needs:choice] choose a nonland card name; opponents can't make you discard or sacrifice
    // Sakashima's Protege: [needs:copy] enter as a copy of any permanent that entered this turn
    // Sorin, Grim Nemesis: [needs:count] each opponent loses life equal to the revealed card's mana value (no gain); tokens equal to the highest life total
    // General Kudro of Drannith: [needs:choice] "Sacrifice two Humans" (the engine picks the second)
    // Rush of Dread: [needs:count] target opponent sacrifices / discards half, rounded up
    // Elspeth, Knight-Errant: [needs:other] the −8 emblem "Artifacts, creatures, enchantments, and lands you control have indestructible"
    // Prophesied End: [needs:branch] if it wasn't attacking, its controller draws a card
    // Heroic Feast: [needs:count] up to that many targets — a target count from the life gained
    // Zaffai and the Tempests: [needs:zone-cast] once each of your turns, an instant or sorcery from hand free
    // Rydia, Summoner of Mist: [needs:counters] return a target Saga card with a finality counter
    // Emeritus of Conflict // Lightning Bolt: [needs:keyword-trigger] "whenever you cast your third spell each turn"
    // Louisoix's Sacrifice: [needs:choice][needs:cost] a target choice among abilities on the stack; sacrifice-a-legendary-or-pay-{2} cost
    // Trinisphere: [needs:cost] spells that would cost less than three cost three while it's untapped
    // Brush Off: [needs:cost] {1}{U} less if it targets an instant or sorcery spell
    // Together as One: [needs:count] converge: draw, damage and life by colors spent
    // Elixir: [needs:count] shuffle all nonland cards from your graveyard and gain that much life
    // Requiem Monolith: [needs:other] granted dealt-damage trigger; that creature's controller's may choice
    // The Black Arrow: [needs:branch] destroy it if a Dragon is dealt damage this way
    // Vow to Erebor: [needs:branch] may attach an Equipment you control if it's a Dwarf
    // Tellah, Great Sage: [needs:branch] riders on the mana spent to cast the triggering spell (four or more, eight or more)
    for name in bolt_cards::scripts::W5_J_SCRIPTED {
        supported(name);
    }
}

#[test]
fn disrupt_counters_an_instant_unless_its_controller_pays_and_draws() {
    let mut g = game2();
    let shock = hand(&mut g, 0, "Shock");
    let d = hand(&mut g, 1, "Disrupt");
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::PassPriority);
    let before = hand_len(&g, 1);
    act(&mut g, Action::Cast(d));
    act(&mut g, Action::Target(Target::Object(shock)));
    run(&mut g, no_or_first);
    assert_eq!(life(&g), vec![40, 40], "countered");
    assert_eq!(g.obj(shock).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 1), before, "Disrupt left, a card came in");
}

#[test]
fn wispmare_destroys_an_enchantment_and_is_sacrificed_when_evoked() {
    let mut g = game2();
    let study = put(&mut g, 1, "Rhystic Study");
    let w = hand(&mut g, 0, "Wispmare");
    act(&mut g, Action::CastAlternative(w));
    run(&mut g, pick(vec![obj(study)]));
    assert_eq!(g.obj(study).zone, Zone::Graveyard);
    assert_eq!(g.obj(w).zone, Zone::Graveyard, "evoked");
}

#[test]
fn boarding_party_cascades_into_a_cheaper_spell() {
    let mut g = game2();
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let b = hand(&mut g, 0, "Boarding Party");
    act(&mut g, Action::Cast(b));
    run_casting(&mut g, bears);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "cascaded into");
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
}

#[test]
fn traitorous_instinct_steals_untaps_and_pumps() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    g.objects[bears.0 as usize].tapped = true;
    let t = hand(&mut g, 0, "Traitorous Instinct");
    cast_with(&mut g, t, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).controller, 0);
    assert!(!g.obj(bears).tapped);
    assert_eq!(g.power(bears), 4);
}

#[test]
fn yahennis_expertise_shrinks_everything_then_casts_free() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let free = hand(&mut g, 0, "Grizzly Bears");
    let y = hand(&mut g, 0, "Yahenni's Expertise");
    act(&mut g, Action::Cast(y));
    run_casting(&mut g, free);
    assert_eq!(g.obj(mine).zone, Zone::Graveyard);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(free).zone, Zone::Battlefield, "cast free after the -3/-3");
}

#[test]
fn ring_of_three_wishes_tutors_with_wish_counters() {
    let mut g = game2();
    let target = g.add_card(0, cid("Sol Ring"), Zone::Library);
    let r = hand(&mut g, 0, "Ring of Three Wishes");
    cast_with(&mut g, r, first);
    assert_eq!(g.obj(r).kind_counters, 3);
    act(&mut g, Action::Activate(r, 0));
    run(&mut g, prefer(vec![Action::Pick(target)]));
    assert_eq!(g.obj(target).zone, Zone::Hand);
    assert_eq!(g.obj(r).kind_counters, 2);
}

#[test]
fn spaceshift_blinks_to_its_owner_with_a_counter() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let s = hand(&mut g, 0, "Spaceshift");
    cast_with(&mut g, s, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears).controller, 1);
    assert_eq!(g.obj(bears).counters, 1);
}

#[test]
fn lilysplash_mentor_blinks_another_creature_with_a_counter() {
    let mut g = game2();
    let m = put(&mut g, 0, "Lilysplash Mentor");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(m, 0));
    assert!(!object_targets(&g).contains(&m), "another");
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears).counters, 1);
}

#[test]
fn sol_talisman_suspends_and_taps_for_two() {
    let mut g = game2();
    let st = hand(&mut g, 0, "Sol Talisman");
    act(&mut g, Action::Activate(st, 0));
    settle(&mut g);
    assert_eq!((g.obj(st).zone, g.obj(st).time_counters), (Zone::Exile, 3));
    let on = put(&mut g, 0, "Sol Talisman");
    assert!(g.mana_sources(0).iter().any(|&(x, m)| x == on && m.colorless));
    assert_eq!(g.def_of(on).mana_amount, 2);
}

#[test]
fn longshot_discounts_noncreature_spells_and_pings_every_opponent() {
    let mut g = game_n(4);
    put(&mut g, 0, "Longshot, Rebel Bowman");
    let stone = hand(&mut g, 0, "Mind Stone");
    cast_with(&mut g, stone, first);
    assert_eq!(tapped_lands(&g, 0), 1, "{{2}} for {{1}}");
    assert_eq!(life(&g), vec![40, 38, 38, 38], "seat 2 too");
}

/// Picks every pick offered (untapping, finding), then Yes / the first legal action.
fn pick_all(g: &Game) -> Action {
    let l = g.legal_actions();
    l.iter()
        .copied()
        .find(|a| matches!(a, Action::Pick(_)))
        .unwrap_or_else(|| yes_or_first(g))
}

/// Seat `q`'s upkeep on turn `turn`, with priority.
fn upkeep_of(g: &mut Game, turn: u32, q: usize) {
    advance(g, |g| {
        (g.turn, g.active, g.step) == (turn, q, Step::Upkeep)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// Attacks seat `who` with `attacker` on seat 0's turn and plays through to the second main phase.
fn attack_seat(g: &mut Game, attacker: ObjId, who: usize) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    act(g, Action::AttackPlayer(attacker, who));
    act(g, Action::FinishAttacks);
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
    });
}

#[test]
fn moggcatcher_finds_a_goblin_permanent() {
    let mut g = game2();
    let m = put(&mut g, 0, "Moggcatcher");
    let krenko = g.add_card(0, cid("Krenko, Mob Boss"), Zone::Library);
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, prefer(vec![Action::Pick(krenko)]));
    assert_eq!(g.obj(krenko).zone, Zone::Battlefield);
}

#[test]
fn tendrils_of_agony_storms_and_the_copy_takes_a_new_target() {
    let mut g = game_n(4);
    let opt = hand(&mut g, 0, "Opt");
    cast_with(&mut g, opt, first);
    let t = hand(&mut g, 0, "Tendrils of Agony");
    // The original at seat 2 (chosen on cast), then the storm copy at seat 3.
    let mut aims = vec![Target::Player(3), Target::Player(2)];
    let mut asked = 0;
    cast_with(&mut g, t, |g: &Game| {
        let l = g.legal_actions();
        if l.iter().any(|a| matches!(a, Action::Target(Target::Player(_)))) {
            asked += 1;
            let aim = aims.pop().expect("two target choices");
            assert!(l.contains(&Action::Target(aim)));
            return Action::Target(aim);
        }
        l[0]
    });
    assert_eq!(asked, 2, "the copy chose its own target");
    assert_eq!(
        life(&g),
        vec![44, 40, 38, 38],
        "the original at seat 2, the copy at seat 3"
    );
}

#[test]
fn time_spiral_wheels_everyone_untaps_and_exiles_itself() {
    let mut g = game2();
    graveyard(&mut g, 1, "Grizzly Bears");
    let ts = hand(&mut g, 0, "Time Spiral");
    cast_with(&mut g, ts, pick_all);
    assert_eq!((hand_len(&g, 0), hand_len(&g, 1)), (7, 7));
    assert!(g.players[1].graveyard.is_empty());
    assert_eq!(g.obj(ts).zone, Zone::Exile);
    assert_eq!(tapped_lands(&g, 0), 0, "six lands untapped");
}

#[test]
fn graf_harvest_gives_zombies_menace_and_makes_them() {
    let mut g = game2();
    let gh = put(&mut g, 0, "Graf Harvest");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(gh, 0, bear));
    settle(&mut g);
    assert_eq!(g.obj(bear).zone, Zone::Exile);
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 1);
    assert!(g.keywords(z[0]).has(Keywords::MENACE));
    assert_eq!((g.power(z[0]), g.colors_of(z[0])[2]), (2, true));
}

#[test]
fn gate_to_phyrexia_only_in_your_upkeep() {
    let mut g = game2();
    let gate = put(&mut g, 0, "Gate to Phyrexia");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(gate, 0, bears)),
        "main phase"
    );
    upkeep_of(&mut g, 5, 0);
    act(&mut g, Action::ActivateWith(gate, 0, bears));
    run(&mut g, pick(vec![obj(ring)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
}

#[test]
fn etherium_spinner_makes_thopters_off_big_spells() {
    let mut g = game2();
    put(&mut g, 0, "Etherium Spinner");
    let small = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, small, first);
    assert!(tokens(&g, 0, "Thopter").is_empty());
    let big = hand(&mut g, 0, "Shivan Dragon");
    cast_with(&mut g, big, first);
    let t = tokens(&g, 0, "Thopter");
    assert_eq!(t.len(), 1);
    assert!(g.keywords(t[0]).has(Keywords::FLYING));
}

#[test]
fn sword_of_war_and_peace_hits_the_far_player_by_their_hand() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let sword = put(&mut g, 0, "Sword of War and Peace");
    act(&mut g, Action::Activate(sword, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!(g.power(bears), 4);
    for _ in 0..3 {
        hand(&mut g, 2, "Plains");
    }
    let (h0, h2) = (hand_len(&g, 0) as i32, hand_len(&g, 2) as i32);
    assert!(h2 >= 3);
    attack_seat(&mut g, bears, 2);
    assert_eq!(life(&g), vec![40 + h0, 40, 40 - 4 - h2, 40]);
}

#[test]
fn hive_of_the_eye_tyrant_exiles_from_the_defending_players_graveyard() {
    let mut g = multi(4);
    let hive = put(&mut g, 0, "Hive of the Eye Tyrant");
    let c1 = graveyard(&mut g, 1, "Grizzly Bears");
    let c2 = graveyard(&mut g, 2, "Grizzly Bears");
    let c3 = graveyard(&mut g, 3, "Grizzly Bears");
    act(&mut g, Action::Activate(hive, 0));
    settle(&mut g);
    // The test's payment may have tapped the Hive itself for {B}; it attacks here either way.
    g.objects[hive.0 as usize].tapped = false;
    assert!(g.keywords(hive).has(Keywords::MENACE));
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::AttackPlayer(hive, 2));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, pick(vec![obj(c2)]));
    assert_eq!(g.obj(c2).zone, Zone::Exile);
    assert_eq!(
        (g.obj(c1).zone, g.obj(c3).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
}

#[test]
fn ranger_of_eos_finds_two_one_drops() {
    let mut g = game2();
    let elves = g.add_card(0, cid("Llanowar Elves"), Zone::Library);
    let thopter = g.add_card(0, cid("Ornithopter"), Zone::Library);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let r = hand(&mut g, 0, "Ranger of Eos");
    cast_with(
        &mut g,
        r,
        prefer(vec![Action::Yes, Action::Pick(elves), Action::Pick(thopter)]),
    );
    assert_eq!((g.obj(elves).zone, g.obj(thopter).zone), (Zone::Hand, Zone::Hand));
    assert_eq!(g.obj(bears).zone, Zone::Library, "mana value 2");
}

#[test]
fn spawn_gang_commander_makes_spawn_on_cast_and_flings_eldrazi() {
    let mut g = game2();
    put(&mut g, 0, "Sol Ring");
    let sgc = hand(&mut g, 0, "Spawn-Gang Commander");
    cast_with(&mut g, sgc, first);
    let spawn = tokens(&g, 0, "Eldrazi Spawn");
    assert_eq!(spawn.len(), 3);
    assert_eq!(g.colors_of(sgc), [false; 5], "devoid");
    act(&mut g, Action::ActivateWith(sgc, 0, spawn[0]));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 38]);
    assert_ne!(g.obj(spawn[0]).zone, Zone::Battlefield);
}

#[test]
fn pitiless_carnage_sacrifices_any_number_then_draws_that_many_or_plots() {
    let mut g = game2();
    let b1 = put(&mut g, 0, "Grizzly Bears");
    let b2 = put(&mut g, 0, "Grizzly Bears");
    let kept = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Pitiless Carnage");
    let before = hand_len(&g, 0);
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        [Action::Pick(b1), Action::Pick(b2)]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or_else(|| no_or_first(g))
    });
    assert_eq!(
        (g.obj(b1).zone, g.obj(b2).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(g.obj(kept).zone, Zone::Battlefield);
    assert_eq!(hand_len(&g, 0), before - 1 + 2);
    let plotted = hand(&mut g, 0, "Pitiless Carnage");
    act(&mut g, Action::Activate(plotted, 0));
    settle(&mut g);
    assert_eq!(g.obj(plotted).zone, Zone::Exile, "plotted");
}

#[test]
fn sarinth_greatwurm_makes_a_powerstone_for_anyones_land() {
    let mut g = game2();
    put(&mut g, 0, "Sarinth Greatwurm");
    let mine = hand(&mut g, 0, "Plains");
    act(&mut g, Action::PlayLand(mine));
    settle(&mut g);
    let p = tokens(&g, 0, "Powerstone");
    assert_eq!(p.len(), 1);
    assert!(g.obj(p[0]).tapped);
    turn_of(&mut g, 4, 1);
    let theirs = hand(&mut g, 1, "Plains");
    act(&mut g, Action::PlayLand(theirs));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Powerstone").len(), 2, "an opponent's land too");
    assert!(tokens(&g, 1, "Powerstone").is_empty());
}

#[test]
fn glasswing_grace_pumps_with_flying_and_lifelink_and_has_a_land_back() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Glasswing Grace // Age-Graced Chapel");
    cast_with(&mut g, a, pick(vec![obj(bears)]));
    assert_eq!(g.power(bears), 4);
    let k = g.keywords(bears);
    assert!(k.has(Keywords::FLYING) && k.has(Keywords::LIFELINK));
    let d = &g.defs[cid("Glasswing Grace // Age-Graced Chapel")];
    assert!(d.modal_back && d.back.as_ref().unwrap().enters_tapped);
}

#[test]
fn god_eternal_rhonas_doubles_other_creatures_power_and_grants_vigilance() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let dragon = put(&mut g, 0, "Shivan Dragon");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let r = hand(&mut g, 0, "God-Eternal Rhonas");
    cast_with(&mut g, r, first);
    assert_eq!((g.power(bears), g.power(dragon), g.power(r)), (4, 10, 5));
    assert_eq!(g.power(theirs), 2);
    assert!(g.keywords(bears).has(Keywords::VIGILANCE));
    assert!(!g.keywords(theirs).has(Keywords::VIGILANCE));
}

#[test]
fn storm_the_vault_makes_treasure_on_a_hit_and_transforms_with_five_artifacts() {
    let mut g = multi(4);
    let s = put(&mut g, 0, "Storm the Vault // Vault of Catlacan");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack_seat(&mut g, bears, 2);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    for _ in 0..4 {
        put(&mut g, 0, "Sol Ring");
    }
    advance(&mut g, |g| {
        g.step == Step::End
            && g.pending == Pending::Priority(0)
            && g.items.is_empty()
            && g.triggered.is_empty()
    });
    assert_eq!(g.def_of(s).name, "Vault of Catlacan");
}
