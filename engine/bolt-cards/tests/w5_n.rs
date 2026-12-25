//! Cards push 5, lane N. Scripts in src/scripts/w5_n.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

/// Puts a card on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Player 0 casts Lightning Bolt at seat `q` and holds priority with it on the stack.
fn bolt_at(g: &mut Game, q: usize) -> ObjId {
    let b = hand(g, 0, "Lightning Bolt");
    act(g, Action::Cast(b));
    act(g, Action::Target(Target::Player(q)));
    b
}

/// Seat `q` blocks `attacker` with `blocker` (seat 0 attacks seat 1 with `attacker` first).
fn block_with(g: &mut Game, attacker: ObjId, blocker: ObjId) {
    declare(g, &[attacker]);
    settle(g);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        step(g);
    }
    act(g, Action::Block { blocker, attacker });
    act(g, Action::FinishBlocks);
    while g.step != Step::Main2 {
        step(g);
    }
}

#[test]
fn every_lane_w5_n_card_is_supported() {
    // Parked:
    // Temporal Fissure: [needs:copy] storm copies keep the original's target; each copy must choose its own permanent.
    // Meekstone: [needs:other] "creatures with power 3 or greater don't untap" static (only all-creatures / own-creature untap locks exist).
    // Angel's Feather: [needs:other] "whenever a player casts a white spell" trigger (any player's, by colour).
    // Telepathy: [needs:other] opponents play with their hands revealed (no revealed-hand state).
    // Kels, Fight Fixer: [needs:other] "whenever you sacrifice a creature" trigger (only by colour / any permanent).
    // Jace, Unraveler of Secrets: [needs:other] emblem "whenever an opponent casts their first spell each turn, counter that spell".
    // Cling to Dust: [needs:branch] "if it was a creature card, you gain 3 life; otherwise draw" on the exiled card.
    // Natural Affinity: [needs:other] all lands (every player's) become 2/2 creatures; only "lands you control" exists.
    // Psychotic Fury: [needs:other] "target multicolored creature" filter.
    // Planewide Celebration: [needs:token=2/2 Citizen creature token that is all colors][needs:other] choose four with repeats (35 mode combos, one needing a target).
    // Rite of the Moth: [needs:counters] return target creature card to the battlefield with a finality counter (no targeted finality reanimate).
    // Shay Cormac: [needs:counters][needs:other] bounty counters; "permanents your opponents control lose hexproof, indestructible, protection, shroud, and ward".
    // Strangled Cemetery: [needs:other] "enters tapped unless a player has 13 or less life".
    // Vision Charm: [needs:other] the land-type mode (choose a land type and a basic land type).
    // Firesong and Sunspeaker: [needs:other] red instant/sorcery spells you control have lifelink; "a white instant or sorcery spell causes you to gain life" trigger.
    // Gale, Waterdeep Prodigy: [needs:zone-cast] cast a card of the other type from your graveyard on a cast trigger, with the exile replacement.
    // Retribution of the Ancients: [needs:counters][needs:cost] "remove X +1/+1 counters from among creatures you control" as a cost.
    // Monument to Perfection: [needs:other] basic/Sphere/Locus search; becomes a 9/9 that loses all abilities with toxic 9, gated on nine differently named basic/Sphere/Locus lands.
    // Omen Hawker: [needs:other] {C}{U} spendable only on abilities (ability-only mana exists only as one colour per power).
    // Jet, Rebel Leader: [needs:other] look at the top five and put a creature card with mana value 3 or less onto the battlefield tapped and attacking (no such LookTo).
    // Kratos, Stoic Father: [needs:counters] experience counters from God attacks and deaths; counters equal to your experience on a target.
    // Goldberry, River-Daughter: [needs:counters] move a counter of each kind / one or more counters between permanents.
    // Loot, the Key to Everything: [needs:count][needs:zone-cast] exile the top X (card types among other nonland permanents), play them this turn.
    // Galvanoth: [needs:zone-cast] look at the top card at upkeep and cast it free if it's an instant or sorcery.
    // Stigma Lasher: [needs:other] "that player can't gain life for the rest of the game".
    // Gideon Blackblade: [needs:other] a 4/4 creature during your turn with its own damage prevention; +1 grants your choice of three keywords.
    // Olivia, Mobilized for War: [needs:branch] may discard; if you do, the entering creature gets a counter, haste and becomes a Vampire.
    // Arni Metalbrow: [needs:other] "attacks or enters attacking" trigger; a creature card with lesser mana value from hand tapped and attacking.
    // Sandstone Needle: [needs:counters] depletion counters removed as a mana cost, sacrificed when none remain.
    // Sword of the Meek: [needs:zone-cast] return from the graveyard and attach when a 1/1 creature you control enters.
    // By Invitation Only: [needs:choice] choose a number between 0 and 13; each player sacrifices that many.
    // Visions of Phyrexia: [needs:branch][needs:token=tapped Powerstone] the end step "if you didn't play a card from exile this turn".
    // Dross Scorpion: [needs:other] "this creature or another artifact creature dies" (any player's artifact creatures) trigger.
    // Ivorytusk Fortress: [needs:counters] untap only creatures with a +1/+1 counter during each other player's untap step (only all-creatures exists).
    // Termination Facilitator: [needs:counters] bounty counters and their dealt-damage trigger.
    // Bioshift: [needs:counters] move any number of +1/+1 counters between two creatures with the same controller.
    // Sleeper's Robe: [needs:other] an Aura's "enchanted creature deals combat damage to an opponent" (EquippedDealsCombatDamageToPlayer also fires when it hits the Aura's controller; MpPbEnchantedHitsOpponent fires only at 3+ seats).
    // Rowan's Talent: [needs:copy] granted loyalty ability; copy each loyalty ability activated.
    // Splitskin Doll: [needs:branch] "discard a card unless you control another creature with power 2 or less" (no power-at-most condition).
    // Shaman's Trance: [needs:zone-cast] cast and play from other players' graveyards; others can't.
    // Clone Shell: [needs:other] imprint face down from the top four; on death put it onto the battlefield if it's a creature card.
    // Visions of Ruin: [needs:cost][needs:count] flashback reduced by your greatest commander mana value; a Treasure per artifact sacrificed.
    // Say Its Name: [needs:other] exile three named copies to search graveyard, hand and library for Altanak.
    // Chalice of the Void: [needs:other] counter each spell whose mana value equals the charge counters.
    // Myr Welder: [needs:other] imprint; has the activated abilities of the exiled cards.
    // Sun Quan, Lord of Wu: [needs:other] horsemanship keyword.
    // Dovin, Hand of Control: [needs:other] opponents' artifact/instant/sorcery tax; prevent damage to and by a target until your next turn.
    // Uba Mask: [needs:zone-cast] draws replaced by exile, playable this turn.
    // Descent into Madness: [needs:counters][needs:choice] despair counters; each player exiles X permanents and/or cards from hand.
    // Anzrag's Rampage: [needs:count][needs:zone-cast] X by artifacts put into graveyards this turn; put an exiled creature onto the battlefield.
    // Sensational Spider-Man: [needs:counters] remove up to three stun counters from among all permanents, draw that many.
    // Popular Entertainer: [needs:other] Background granting commanders a goad-on-combat-damage trigger.
    // Weathered Runestone: [needs:other] nonland permanent cards in graveyards and libraries can't enter (Grafdigger's Cage covers creatures only).
    // Karametra's Blessing: [needs:branch] hexproof and indestructible only if the target is enchanted or an enchantment creature.
    // Momir Vig, Simic Visionary: [needs:other] cast-by-colour creature triggers: tutor to top; reveal top, to hand if a creature.
    // Gandalf's Sanction: [needs:other] excess damage dealt to the creature's controller.
    // Seifer, Balamb Rival: [needs:other] "becomes blocked by two or more creatures" deathtouch trigger.
    // Pirated Copy: [needs:copy] copy with an added same-name combat damage draw trigger.
    // Invasion of Alara // Awaken the Maelstrom: [needs:other] exile until two nonland cards with mana value 4 or less, cast one, the other to hand.
    // Undergrowth Champion: [needs:other] prevent damage only while it has a +1/+1 counter (Phantom Nishoba's is unconditional).
    // Abandoned Campground: [needs:other] "enters tapped unless a player has 13 or less life".
    // Imperious Mindbreaker: [needs:other] soulbond granting a mill-by-toughness attack trigger.
    // Lost Jitte: [needs:other] "whenever equipped creature deals combat damage" (to anything); only the player and creature triggers exist.
    // Nightmares and Daydreams: [needs:other] until-your-next-turn cast trigger, target player mills by mana value.
    // Axis of Mortality: [needs:other] two target players exchange life totals (the slots can overlap).
    // Athreos, God of Passage: [needs:other] "return it to your hand unless target opponent pays 3 life".
    // Forging the Tyrite Sword: [needs:other] search for a card named Halvar, God of Battle or an Equipment card.
    // Aang, Airbending Master: [needs:counters] experience counters for creatures leaving without dying; Ally per experience.
    // Confounding Conundrum: [needs:other] an opponent's second land each turn makes them return a land.
    // Artificial Evolution: [needs:other] text change of creature types.
    // Rootwire Amalgam: [needs:token=X/X colorless Golem artifact creature token, X three times its power, haste until end of turn] prototype.
    // Zariel, Archduke of Avernus: [needs:other] emblem with an untap and additional combat after the first combat.
    // Dire-Strain Rampage: [needs:branch] two basics if a land was destroyed, otherwise one, for its controller.
    // Unesh, Criosphinx Sovereign: [needs:choice] an opponent separates the cards into two piles.
    // Detection Tower: [needs:other] ignore opponents' hexproof until end of turn.
    // Skirk Fire Marshal: [needs:choice] "tap five untapped Goblins you control" as a cost.
    // Portent Tracker: [needs:other] battles: add or remove a defense counter by who protects it.
    // All-Seeing Arbiter: [needs:count] -X/-0 until your next turn, X the different mana values in your graveyard.
    // Taii Wakeen, Perfect Shot: [needs:other] noncombat damage equal to toughness trigger; damage plus X replacement.
    // Splinter Twin: [needs:copy] granted "{T}: token copy with haste, exiled at the next end step".
    // Mistbind Clique: [needs:other] champion a Faerie.
    // Ballad of the Black Flag: [needs:other] mill three and take a historic card from among them; historic spells cost {2} less this turn.
    // Draugr Necromancer: [needs:counters][needs:zone-cast] ice counters; cast from exile with snow mana as any colour.
    // Epicenter: [needs:branch] threshold: each player sacrifices all lands instead.
    // Proud Wildbonder: [needs:other] assign combat damage as though it weren't blocked.
    // Baru, Fist of Krosa: [needs:other] grandeur; "whenever a Forest enters" (any player's) pump for green creatures.
    // Muerra, Trash Tactician: [needs:count] {R} or {G} per Raccoon; expend 4 and expend 8.
    // Powerstone Shard: [needs:count] {C} for each artifact you control named Powerstone Shard.
    // Rotisserie Elemental: [needs:counters] skewer counters; exile and play X.
    // Peer Pressure: [needs:choice] choose a creature type; control all of that type if you have the most.
    // Ticket Booth // Tunnel of Hate: [needs:other] Room doors with manifest dread on unlock.
    // Shanna, Purifying Blade: [needs:other] pay X up to the life gained this turn, draw X.
    // Goblin Lyre: [needs:random] coin flip.
    // Spirit of Resistance: [needs:other] prevent all damage to you while you control a permanent of each colour.
    // Desolation: [needs:other] each player who tapped a land for mana sacrifices a land; damage for a Plains.
    // Ziatora's Envoy: [needs:zone-cast] play the top card or cast it free with mana value up to the damage.
    // Public Enemy: [needs:other] all creatures attack the enchanted creature's controller.
    // Scroll of Isildur: [needs:other] control for as long as you control the Saga.
    // Sludge Strider: [needs:other] "another artifact you control enters or leaves" trigger.
    // Twisted Image: [needs:other] switch a creature's power and toughness.
    // Fury of the Horde: [needs:cost] exile two red cards from hand (the pitch cost is blue only).
    // Cloudsteel Kirin: [needs:other] "You can't lose" granted only through the equipped creature (cant_lose would also hold unattached).
    // Gríma Wormtongue: [needs:branch] amass Orcs 2 if the sacrificed creature was legendary.
    // Spell Queller: [needs:other] exile a spell; its owner may cast it free when the Queller leaves.
    // Hauntwoods Shrieker: [needs:other] manifest dread; reveal a face-down permanent.
    // Oblivious Bookworm: [needs:branch] discard unless a permanent entered face down or was turned face up this turn.
    // Ranger Class: [needs:other] level 3's top-of-library creature casting gated by class level (top_spells_creatures has no level gate).
    // Connecting the Dots: [needs:other] face-down exile per attacker, returned to hands.
    // Legolas, Master Archer: [needs:other] "cast a spell that targets a creature you don't control" trigger.
    // Fall of Gil-galad: [needs:other] chapter III grants a dies trigger, then fights up to one other target.
    // Archangel Elspeth: [needs:other] -6 returns all nonland permanent cards with mana value 3 or less; -2 makes the target an Angel with flying for good.
    // Avacyn, Guardian Angel: [needs:choice] prevent damage by sources of a chosen colour.
    // Mu Yanling, Sky Dancer: [needs:other] -2/-0 and loses flying until your next turn; Islands emblem.
    // Phyrexian Dragon Engine: [needs:other] "enters from your graveyard" trigger; meld.
    // Kroxa and Kunoros: [needs:choice] may exile five cards from your graveyard to reanimate.
    // Gather the Pack: [needs:branch] spell mastery: up to two creature cards from one look (LookAtTop takes one).
    // Geyser Drake: [needs:cost] spells you cast cost {1} less during turns other than yours.
    // Vengevine: [needs:zone-cast] return from the graveyard when you cast your second creature spell each turn.
    // Extus, Oriq Overlord // Awaken the Blood Avatar: [needs:cost][needs:token=3/6 black and red Avatar creature token with haste and "Whenever this token attacks, it deals 3 damage to each opponent."] the back face's sacrifice-any-number discount.
    // Twisted Riddlekeeper: [needs:cost] emerge.
    // Coordinated Clobbering: [needs:other] "target untapped creatures you control" (no untapped-only filter), tapped by the effect.
    // Thrasta, Tempest's Roar: [needs:cost] {3} less for each other spell cast this turn; trample over planeswalkers.
    // Hope Tender: [needs:cost] exert as an activation cost.
    // Bower Passage: [needs:other] "creatures with flying can't block creatures you control".
    // Horned Loch-Whale // Lagoon Breach: [needs:other] "enters tapped unless it's your turn"; the adventure's owner-chooses top or bottom.
    // Conflux: [needs:other] search for five cards, one of each colour.
    // Gleeful Demolition: [needs:branch][needs:token=1/1 red Phyrexian Goblin creature token] "if you controlled that artifact".
    // Uglúk of the White Hand: [needs:branch] two counters instead if the creature was a Goblin or Orc.
    // Goblin Assault: [needs:other] "Goblin creatures attack each combat if able" (every player's Goblins).
    // Slobad, Iron Goblin: [needs:other] {R} equal to the sacrificed artifact's mana value, spendable only on artifact spells and abilities.
    // Belligerent Yearling: [needs:other] base power becomes another creature's power until end of turn.
    // Nightveil Specter: [needs:zone-cast] play lands and cast spells exiled with it from the damaged player's library.
    // Kiora, Sovereign of the Deep: [needs:zone-cast] look at the top X on a Kraken/Leviathan/Octopus/Serpent cast, cast one free with lesser mana value.
    // O-Naginata: [needs:other] "can be attached only to a creature with power 3 or greater".
    // Itazura, Lingering Wick: [needs:choice] opponents secretly choose numbers.
    // Star Compass: [needs:other] one mana of any colour a basic land you control could produce.
    // Bandit's Talent: [needs:choice] "each opponent discards two cards unless they discard a nonland card"; extra draws per opponent at level 3.
    // Carnivorous Canopy: [needs:branch] proliferate if the destroyed permanent's mana value was 3 or less.
    // Toggo, Goblin Weaponsmith: [needs:token=colorless Equipment artifact token named Rock with "Equipped creature has '{1}, {T}, Sacrifice Rock: This creature deals 2 damage to any target'" and equip {1}].
    // Jolene, Plundering Pugilist: [needs:other] "whenever you attack with one or more creatures with power 4 or greater" trigger.
    // Huskburster Swarm: [needs:cost] {1} less per creature card you own in exile and in your graveyard (graveyard-only exists).
    // Dying Wish: [needs:other] "when enchanted creature dies, target player ..." (EnchantedCreatureDies fixes slot 0 to that creature's controller; EquippedDies carries no `extra` for its power).
    // Transmogrant Altar: [needs:token=3/3 colorless Zombie artifact creature token].
    // Mercurial Spelldancer: [needs:counters] remove two oil counters for a delayed copy of the next instant or sorcery.
    // Slitherwisp: [needs:other] "whenever you cast another spell that has flash" trigger.
    // Drizzt Do'Urden: [needs:count][needs:token=Guenhwyvar, a legendary 4/1 green Cat creature token with trample] counters equal to a dying creature's power difference.
    // Wheel of Potential: [needs:other] pay any amount of energy; each player may wheel; play the exiled cards with seven or more.
    // Winds of Qal Sisma: [needs:branch] ferocious: prevent only combat damage dealt by opponents' creatures.
    // Fork: [needs:copy] the copy is red.
    // Fang, Roku's Companion: [needs:other] return if he wasn't a Spirit, as a Spirit.
    // Queen Kayla bin-Kroog: [needs:choice] wheel, then return a 1-, 2- and 3-mana-value artifact or creature discarded.
    // Smoke: [needs:other] players untap at most one creature during their untap steps.
    // Sanguine Sacrament: [needs:other] put the resolving spell on the bottom of its owner's library.
    // Bubble Matrix: [needs:other] prevent all damage that would be dealt to creatures.
    // Bumi, Eclectic Earthbender: [needs:counters] two +1/+1 counters on each land creature you control (W3cA types are any-of; no counters mass act).
    // Black Panther, Wakandan King: [needs:counters] move all +1/+1 counters from a land onto a creature, gain that much and draw.
    // Soltari Guerrillas: [needs:other] redirect the next combat damage to an opponent onto target creature.
    // Visions of Dominance: [needs:cost] flashback reduced by your greatest commander mana value.
    // Nessian Wilds Ravager: [needs:choice] tribute (an opponent of your choice may put counters on it).
    // Black Tom Cassidy: [needs:branch] a mana ability with an "if you control another Mutant, you gain 1 life" rider.
    // Irreverent Gremlin: [needs:other] "another creature you control with power 2 or less enters" trigger, once each turn.
    // Capricious Hellraiser: [needs:random][needs:cost] exile three at random and cast a copy; {3} less with nine or more cards in your graveyard.
    // Primal Command: [needs:other] the "target player shuffles their graveyard into their library" mode.
    // Great Goblin, Foul-Hearted: [needs:token=0/0 black Goblin Army creature token] amass Goblins.
    // Surrounded by Orcs: [needs:count] mill X, the amassed Army's power.
    // Saruman of Many Colors: [needs:copy][needs:cost] ward—discard; exile and cast a copy of an opponent's card.
    // Thousand-Faced Shadow: [needs:copy] "enters from your hand attacking" trigger making a tapped and attacking copy of another attacker.
    // Noctis, Heir Apparent: [needs:other] attach on a creature entering during combat; warp-strike returns attacking and unblockable.
    // Ratonhnhaké꞉ton: [needs:other] hexproof and unblockable until it has dealt damage; reflexive Equipment return attached to the token.
    // Defiler of Flesh: [needs:cost] pay 2 life for {B} on black permanent spells; a "black permanent spell" cast trigger.
    // Karona, False God: [needs:other] control passes each upkeep; chosen-type +3/+3.
    // Ayara, Widow of the Realm // Ayara, Furnace Queen: [needs:other] the transformed face's combat reanimation with haste and exile; Phyrexian-mana transform.
    // Phyrexian Tribute: [needs:cost] sacrifice two creatures as an additional cost.
    // Dorothea, Vengeful Victim // Dorothea's Retribution: [needs:other] disturb Aura back face granting an attack token trigger; sacrificed at end of combat after attacking or blocking.
    // Xanathar, Guild Kingpin: [needs:other] target opponent can't cast spells; play their top card with any mana.
    // Bond of Insight: [needs:choice] return up to two instant and/or sorcery cards after the mill (not targets).
    // Tameshi, Reality Architect: [needs:other] "noncreature permanents returned to hand" trigger; return a land as a cost.
    // Tribute to Horobi // Echo of Death's Wail: [needs:other] Saga that exiles and returns transformed; back face gains control of Rat tokens.
    // Abundant Harvest: [needs:choice] choose land or nonland, reveal until one.
    // Hulking Metamorph: [needs:copy] copy that keeps the prototype's P/T and is an artifact.
    // Retrofitted Transmogrant: [needs:counters] return this card tapped from graveyard, entering with two +1/+1 counters (only a target-slot untapped ReanimateWithCounters exists)
    for name in bolt_cards::scripts::W5_N_SCRIPTED {
        supported(name);
    }
}

#[test]
fn llanowar_scout_puts_a_land_from_hand() {
    let mut g = game2();
    let scout = put(&mut g, 0, "Llanowar Scout");
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::Activate(scout, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(land)) {
            Action::Pick(land)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(land).zone, Zone::Battlefield);
    assert!(g.obj(scout).tapped);
}

#[test]
fn ironpaw_aspirant_counters_a_creature() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Ironpaw Aspirant");
    cast_with(&mut g, a, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).counters, 1);
}

#[test]
fn rendclaw_trow_withers_its_blocker_and_persists() {
    let mut g = game2();
    let trow = put(&mut g, 0, "Rendclaw Trow");
    let angel = put(&mut g, 1, "Serra Angel");
    block_with(&mut g, trow, angel);
    assert_eq!(g.obj(angel).counters, -2, "wither: -1/-1 counters, not damage");
    assert_eq!(g.obj(angel).damage, 0);
    let back = named(&g, 0, "Rendclaw Trow");
    assert_eq!(back.len(), 1, "persist returned it");
    assert_eq!(g.obj(back[0]).counters, -1);
    assert_eq!(g.power(back[0]), 1);
}

#[test]
fn illusionists_stratagem_blinks_two_and_draws() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Cloudkin Seer");
    let st = hand(&mut g, 0, "Illusionist's Stratagem");
    let before = hand_len(&g, 0);
    let zcc = g.obj(a).zcc;
    cast_with(&mut g, st, pick(vec![Target::Object(a), Target::Object(b)]));
    assert!(g.obj(a).zcc > zcc, "it left and came back");
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
    assert_eq!(named(&g, 0, "Cloudkin Seer").len(), 1);
    // The spell's draw plus Cloudkin Seer's enters draw, minus the spell.
    assert_eq!(hand_len(&g, 0), before - 1 + 2);
}

#[test]
fn light_of_hope_each_mode() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Light of Hope");
    act(&mut g, Action::CastModal(l, 0));
    settle(&mut g);
    assert_eq!(life(&g)[0], 44);
    let ench = put(&mut g, 1, "Contemplation");
    let l = hand(&mut g, 0, "Light of Hope");
    act(&mut g, Action::CastModal(l, 1));
    run(&mut g, pick(vec![Target::Object(ench)]));
    assert_eq!(g.obj(ench).zone, Zone::Graveyard);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let l = hand(&mut g, 0, "Light of Hope");
    act(&mut g, Action::CastModal(l, 2));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).counters, 1);
}

#[test]
fn dragon_hatchling_firebreathes() {
    let mut g = game2();
    let h = put(&mut g, 0, "Dragon Hatchling");
    act(&mut g, Action::Activate(h, 0));
    settle(&mut g);
    act(&mut g, Action::Activate(h, 0));
    settle(&mut g);
    assert_eq!(g.power(h), 2);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(h), 0);
}

#[test]
fn clash_of_wills_counters_unless_x_is_paid() {
    let mut g = game_n(4);
    // Seat 0's Bolt at seat 2; seat 0 then taps out on the counter so it can't pay.
    let b = bolt_at(&mut g, 2);
    let c = hand(&mut g, 0, "Clash of Wills");
    act(&mut g, Action::CastX(c, 20));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(b))) {
            Action::Target(Target::Object(b))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 40, 40], "countered");
}

#[test]
fn cloudkin_seer_draws_on_entering() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Cloudkin Seer");
    let before = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), before);
    assert!(g.keywords(c).has(Keywords::FLYING));
}

#[test]
fn fear_of_surveillance_surveils_on_attack() {
    let mut g = game2();
    let f = put(&mut g, 0, "Fear of Surveillance");
    let top = on_top(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[f]);
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(top).zone, Zone::Graveyard);
}

#[test]
fn basilica_guards_extorts_every_opponent() {
    let mut g = game_n(4);
    put(&mut g, 0, "Basilica Guards");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, yes_or_first);
    assert_eq!(life(&g), vec![43, 39, 39, 39]);
}

#[test]
fn soured_springs_enters_tapped_and_pings_a_far_opponent() {
    let mut g = game_n(4);
    let land = hand(&mut g, 0, "Soured Springs");
    act(&mut g, Action::PlayLand(land));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert!(g.obj(land).tapped);
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
}

#[test]
fn battered_golem_stays_tapped_until_an_artifact_enters() {
    let mut g = game2();
    let golem = put(&mut g, 0, "Battered Golem");
    g.objects[golem.0 as usize].tapped = true;
    turn_of(&mut g, 4, 1);
    turn_of(&mut g, 5, 0);
    assert!(g.obj(golem).tapped, "doesn't untap");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, yes_or_first);
    assert!(!g.obj(golem).tapped);
}

#[test]
fn bloodbriar_grows_when_you_sacrifice() {
    let mut g = game2();
    let bb = put(&mut g, 0, "Bloodbriar");
    let fetch = put(&mut g, 0, "Evolving Wilds");
    act(&mut g, Action::Activate(fetch, 0));
    settle(&mut g);
    assert_eq!(g.obj(fetch).zone, Zone::Graveyard);
    assert_eq!(g.obj(bb).counters, 1);
}

#[test]
fn gurmag_angler_delves() {
    let mut g = game_with(2, 1);
    for _ in 0..6 {
        graveyard(&mut g, 0, "Plains");
    }
    let a = hand(&mut g, 0, "Gurmag Angler");
    assert!(
        g.legal_actions().contains(&Action::Cast(a)),
        "delve pays the {{6}}"
    );
    cast_with(&mut g, a, first);
    assert_eq!(g.obj(a).zone, Zone::Battlefield);
    assert!(g.players[0].graveyard.len() < 6);
}

#[test]
fn highland_weald_enters_tapped_for_red_or_green() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Highland Weald");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    let m = g.def_of(l).mana.unwrap();
    assert!(m.colors[3] && m.colors[4] && !m.colors[0]);
}

#[test]
fn primal_druid_fetches_a_basic_tapped_when_it_dies() {
    let mut g = game2();
    let d = put(&mut g, 0, "Primal Druid");
    let lands = g.permanents(0).count();
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(d))) {
            Action::Target(Target::Object(d))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(d).zone, Zone::Graveyard);
    let new: Vec<ObjId> = g
        .permanents(0)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .collect();
    assert_eq!(g.permanents(0).count(), lands, "druid gone, land in");
    assert!(!new.is_empty());
}

#[test]
fn warden_of_geometries_taps_for_colorless() {
    let mut g = game2();
    let w = put(&mut g, 0, "Warden of Geometries");
    assert!(g.def_of(w).mana.unwrap().colorless);
    assert!(g.keywords(w).has(Keywords::VIGILANCE));
}

#[test]
fn demon_of_catastrophes_needs_a_sacrifice() {
    let mut g = game2();
    let demon = hand(&mut g, 0, "Demon of Catastrophes");
    assert!(!g.legal_actions().contains(&Action::Cast(demon)), "no plain cast");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::CastWith(demon, bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(demon).zone, Zone::Battlefield);
}

#[test]
fn basal_thrull_sacrifices_for_two_black() {
    let mut g = game2();
    let t = put(&mut g, 0, "Basal Thrull");
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(g.obj(t).zone, Zone::Graveyard);
    let pool = &g.players[0].pool;
    assert_eq!(pool.len(), 2);
    assert!(pool.iter().all(|m| m.colors[2]));
}

#[test]
fn prizefight_fights_and_makes_a_treasure() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Serra Angel");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let p = hand(&mut g, 0, "Prizefight");
    cast_with(
        &mut g,
        p,
        pick(vec![Target::Object(mine), Target::Object(theirs)]),
    );
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(mine).damage, 2);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn prey_upon_fights() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Serra Angel");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let p = hand(&mut g, 0, "Prey Upon");
    assert_eq!(object_targets_after_cast(&mut g, p), vec![mine]);
    run(&mut g, pick(vec![Target::Object(mine), Target::Object(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
}

/// Casts `card` and returns the first slot's offered objects (still choosing).
fn object_targets_after_cast(g: &mut Game, card: ObjId) -> Vec<ObjId> {
    act(g, Action::Cast(card));
    object_targets(g)
}

#[test]
fn dusk_rose_reliquary_exiles_until_it_leaves() {
    let mut g = game2();
    let fodder = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Serra Angel");
    let r = hand(&mut g, 0, "Dusk Rose Reliquary");
    assert!(
        !g.legal_actions().contains(&Action::Cast(r)),
        "needs the sacrifice"
    );
    act(&mut g, Action::CastWith(r, fodder));
    run(&mut g, pick(vec![Target::Object(theirs)]));
    assert_eq!(g.obj(fodder).zone, Zone::Graveyard);
    assert_eq!(g.obj(theirs).zone, Zone::Exile);
    // Sacrifice the Reliquary: the Angel comes back.
    let dispute = hand(&mut g, 0, "Deadly Dispute");
    act(&mut g, Action::CastWith(dispute, r));
    settle(&mut g);
    assert_eq!(g.obj(r).zone, Zone::Graveyard);
    assert_eq!(named(&g, 1, "Serra Angel").len(), 1);
}

#[test]
fn territorial_scythecat_grows_on_landfall() {
    let mut g = game2();
    let c = put(&mut g, 0, "Territorial Scythecat");
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    assert_eq!(g.obj(c).counters, 1);
    assert!(g.keywords(c).has(Keywords::TRAMPLE));
}

#[test]
fn blink_of_an_eye_bounces_and_draws_when_kicked() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let b = hand(&mut g, 0, "Blink of an Eye");
    let before = hand_len(&g, 0);
    act(&mut g, Action::Cast(b));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    assert_eq!(hand_len(&g, 0), before - 1, "unkicked: no draw");
    let angel = put(&mut g, 1, "Serra Angel");
    let b = hand(&mut g, 0, "Blink of an Eye");
    let before = hand_len(&g, 0);
    act(&mut g, Action::CastKicked(b));
    run(&mut g, pick(vec![Target::Object(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Hand);
    assert_eq!(hand_len(&g, 0), before);
}

#[test]
fn samite_herbalist_gains_and_scries_when_tapped() {
    let mut g = game2();
    let h = put(&mut g, 0, "Samite Herbalist");
    declare(&mut g, &[h]);
    run(&mut g, yes_or_first);
    assert_eq!(life(&g)[0], 41);
}

#[test]
fn witching_well_scries_then_sacrifices_for_two() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Witching Well");
    let top = on_top(&mut g, 0, "Grizzly Bears");
    let mut saw = false;
    act(&mut g, Action::Cast(w));
    run(&mut g, |g: &Game| {
        saw = true;
        no_or_first(g)
    });
    assert!(saw, "scry asked");
    assert_eq!(g.obj(top).zone, Zone::Library);
    let before = hand_len(&g, 0);
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!(g.obj(w).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), before + 2);
}

#[test]
fn skewer_the_critics_spectacle_after_damage() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Skewer the Critics");
    assert!(
        !g.legal_actions().contains(&Action::CastAlternative(s)),
        "no spectacle yet"
    );
    let b = bolt_at(&mut g, 1);
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert!(g.legal_actions().contains(&Action::CastAlternative(s)));
    act(&mut g, Action::CastAlternative(s));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 34);
}

#[test]
fn scythe_leopard_pumps_on_landfall() {
    let mut g = game2();
    let c = put(&mut g, 0, "Scythe Leopard");
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    assert_eq!(g.power(c), 2);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(c), 1);
}

#[test]
fn serras_blessing_gives_your_creatures_vigilance() {
    let mut g = game2();
    put(&mut g, 0, "Serra's Blessing");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(g.keywords(mine).has(Keywords::VIGILANCE));
    assert!(!g.keywords(theirs).has(Keywords::VIGILANCE));
}

#[test]
fn dimir_infiltrator_is_unblockable_and_transmutes() {
    let mut g = game2();
    let d = put(&mut g, 0, "Dimir Infiltrator");
    assert!(g.keywords(d).has(Keywords::UNBLOCKABLE));
    let card = hand(&mut g, 0, "Dimir Infiltrator");
    let bears = on_top(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(card, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(bears)) {
            Action::Pick(bears)
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
    assert_eq!(g.obj(bears).zone, Zone::Hand);
}

/// Passes priority until seat `q` has it, with whatever is on the stack still there.
fn priority_to(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 20, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// Answers `Pick(x)` / `Mode(m)` / targets in `want` when offered, else Yes, else the first action.
fn answer(picks: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        picks
            .iter()
            .find(|a| l.contains(a))
            .copied()
            .unwrap_or_else(|| yes_or_first(g))
    }
}

#[test]
fn ministrant_of_obligation_leaves_two_spirits() {
    let mut g = game2();
    let m = put(&mut g, 0, "Ministrant of Obligation");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(m)]));
    let spirits = tokens(&g, 0, "Spirit");
    assert_eq!(spirits.len(), 2);
    assert!(g.keywords(spirits[0]).has(Keywords::FLYING));
}

#[test]
fn dragonlair_spider_makes_an_insect_per_opponent_spell() {
    let mut g = game_n(4);
    put(&mut g, 0, "Dragonlair Spider");
    let mine = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(mine));
    act(&mut g, Action::Target(Target::Player(1)));
    priority_to(&mut g, 2);
    let theirs = hand(&mut g, 2, "Lightning Bolt");
    act(&mut g, Action::Cast(theirs));
    act(&mut g, Action::Target(Target::Player(3)));
    settle(&mut g);
    let insects = tokens(&g, 0, "Insect");
    assert_eq!(insects.len(), 1, "seat 2's spell only");
    assert!(g.def_of(insects[0]).colors[4]);
    assert!(tokens(&g, 2, "Insect").is_empty());
}

#[test]
fn golgari_germination_makes_a_saproling_for_a_nontoken_death() {
    let mut g = game2();
    put(&mut g, 0, "Golgari Germination");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(bears)]));
    let saps = tokens(&g, 0, "Saproling");
    assert_eq!(saps.len(), 1);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(saps[0])]));
    assert!(
        tokens(&g, 0, "Saproling").is_empty(),
        "a token's death makes none"
    );
}

#[test]
fn trostani_grants_each_keyword() {
    let mut g = game2();
    let t = put(&mut g, 0, "Trostani, Three Whispers");
    let bears = put(&mut g, 0, "Grizzly Bears");
    for (n, k) in [
        (0, Keywords::DEATHTOUCH),
        (1, Keywords::VIGILANCE),
        (2, Keywords::DOUBLE_STRIKE),
    ] {
        act(&mut g, Action::Activate(t, n));
        run(&mut g, pick(vec![Target::Object(bears)]));
        assert!(g.keywords(bears).has(k));
    }
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(bears).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn enter_the_unknown_explores_and_gives_a_land_drop() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let top = on_top(&mut g, 0, "Grizzly Bears");
    let e = hand(&mut g, 0, "Enter the Unknown");
    cast_with(
        &mut g,
        e,
        answer(vec![Action::Target(Target::Object(bears)), Action::No]),
    );
    assert_eq!(g.obj(bears).counters, 1, "a nonland revealed: a counter");
    assert_eq!(g.obj(top).zone, Zone::Library);
    let a = hand(&mut g, 0, "Forest");
    let b = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(a));
    assert!(
        g.legal_actions().contains(&Action::PlayLand(b)),
        "a second land drop"
    );
}

#[test]
fn enter_the_unknown_yes_puts_the_explored_card_into_the_graveyard() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let under = on_top(&mut g, 0, "Lightning Bolt");
    let top = on_top(&mut g, 0, "Grizzly Bears");
    let e = hand(&mut g, 0, "Enter the Unknown");
    cast_with(
        &mut g,
        e,
        answer(vec![Action::Target(Target::Object(bears)), Action::Yes]),
    );
    assert_eq!(g.obj(bears).counters, 1, "a nonland revealed: a counter");
    assert_eq!(g.obj(top).zone, Zone::Graveyard, "Yes: into the graveyard");
    assert_eq!(g.obj(under).zone, Zone::Library, "only the explored card");
}

#[test]
fn thunderous_snapper_draws_on_a_big_spell() {
    let mut g = game2();
    put(&mut g, 0, "Thunderous Snapper");
    let small = hand(&mut g, 0, "Grizzly Bears");
    let before = hand_len(&g, 0);
    cast_with(&mut g, small, first);
    assert_eq!(hand_len(&g, 0), before - 1);
    let big = hand(&mut g, 0, "Serra Angel");
    let before = hand_len(&g, 0);
    cast_with(&mut g, big, first);
    assert_eq!(hand_len(&g, 0), before);
}

#[test]
fn leonin_elder_may_gain_on_any_artifact() {
    let mut g = game2();
    put(&mut g, 0, "Leonin Elder");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, yes_or_first);
    assert_eq!(life(&g)[0], 41);
}

#[test]
fn staff_of_the_death_magus_gains_on_black_spells_and_swamps() {
    let mut g = game2();
    put(&mut g, 0, "Staff of the Death Magus");
    let r = hand(&mut g, 0, "Dark Ritual");
    cast_with(&mut g, r, first);
    assert_eq!(life(&g)[0], 41);
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[0], 41, "not black");
    let s = hand(&mut g, 0, "Swamp");
    act(&mut g, Action::PlayLand(s));
    settle(&mut g);
    assert_eq!(life(&g)[0], 42);
}

#[test]
fn plundering_barbarian_smashes_or_pries() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let b = hand(&mut g, 0, "Plundering Barbarian");
    cast_with(
        &mut g,
        b,
        answer(vec![Action::Mode(0), Action::Target(Target::Object(ring))]),
    );
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    let b = hand(&mut g, 0, "Plundering Barbarian");
    cast_with(&mut g, b, answer(vec![Action::Mode(1)]));
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn rabbit_battery_reconfigures_onto_a_creature() {
    let mut g = game2();
    let rb = put(&mut g, 0, "Rabbit Battery");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].since_turn = g.turn;
    act(&mut g, Action::Activate(rb, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 3));
    assert!(g.keywords(bears).has(Keywords::HASTE));
    assert!(!g.types_of(rb).creature, "attached: not a creature");
}

#[test]
fn haunted_crossroads_tops_a_creature_card() {
    let mut g = game2();
    let hc = put(&mut g, 0, "Haunted Crossroads");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(hc, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.players[0].library.last(), Some(&bears));
}

#[test]
fn board_the_weatherlight_finds_a_historic_card() {
    let mut g = game2();
    let ring = on_top(&mut g, 0, "Sol Ring");
    let b = hand(&mut g, 0, "Board the Weatherlight");
    cast_with(&mut g, b, answer(vec![Action::Pick(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Hand);
}

#[test]
fn denethor_drains_each_opponent_and_makes_a_soldier_after_a_death() {
    let mut g = game_n(4);
    let den = put(&mut g, 0, "Denethor, Ruling Steward");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(den, 0, bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![41, 39, 39, 39]);
    turn_of(&mut g, 4, 1);
    assert_eq!(tokens(&g, 0, "Human Soldier").len(), 1);
}

#[test]
fn werefox_bodyguard_exiles_until_it_leaves() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let w = hand(&mut g, 0, "Werefox Bodyguard");
    cast_with(&mut g, w, pick(vec![Target::Object(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Exile);
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!(g.obj(w).zone, Zone::Graveyard);
    assert_eq!(life(&g)[0], 42);
    assert_eq!(named(&g, 1, "Serra Angel").len(), 1);
}

#[test]
fn court_street_denizen_taps_on_another_white_creature() {
    let mut g = game2();
    put(&mut g, 0, "Court Street Denizen");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let green = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, green, first);
    assert!(!g.obj(theirs).tapped, "not white");
    let white = hand(&mut g, 0, "Serra Angel");
    cast_with(&mut g, white, pick(vec![Target::Object(theirs)]));
    assert!(g.obj(theirs).tapped);
}

#[test]
fn kederekt_leviathan_bounces_every_other_nonland_permanent() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let l = hand(&mut g, 0, "Kederekt Leviathan");
    let lands = g.permanents(1).count() - 1;
    cast_with(&mut g, l, first);
    assert_eq!(g.obj(theirs).zone, Zone::Hand);
    assert_eq!(g.obj(ring).zone, Zone::Hand);
    assert_eq!(g.obj(l).zone, Zone::Battlefield);
    assert_eq!(g.permanents(1).count(), lands, "lands stay");
    // Unearth from the graveyard.
    let dead = graveyard(&mut g, 0, "Kederekt Leviathan");
    act(&mut g, Action::Activate(dead, 0));
    settle(&mut g);
    assert_eq!(g.obj(dead).zone, Zone::Battlefield);
}

#[test]
fn captains_call_makes_three_white_soldiers() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Captain's Call");
    cast_with(&mut g, c, first);
    let s = tokens(&g, 0, "Soldier");
    assert_eq!(s.len(), 3);
    assert!(g.def_of(s[0]).colors[0]);
    assert_eq!((g.power(s[0]), g.toughness(s[0])), (1, 1));
}

/// Counts the scry decisions answered while resolving everything (keeping every card on top).
fn scry_count(g: &mut Game) -> usize {
    let mut n = 0;
    run(g, |g: &Game| {
        if matches!(g.decision, Some(Decision::Scry { .. })) {
            n += 1;
        }
        no_or_first(g)
    });
    n
}

#[test]
fn augury_owl_scries_three() {
    let mut g = game2();
    let o = hand(&mut g, 0, "Augury Owl");
    let top = on_top(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(o));
    assert!(scry_count(&mut g) >= 1);
    assert_eq!(g.obj(top).zone, Zone::Library);
}

#[test]
fn omen_of_the_sea_scries_draws_and_sacrifices_to_scry() {
    let mut g = game2();
    let o = hand(&mut g, 0, "Omen of the Sea");
    let before = hand_len(&g, 0);
    act(&mut g, Action::Cast(o));
    assert!(scry_count(&mut g) >= 1);
    assert_eq!(hand_len(&g, 0), before, "cast one, drew one");
    act(&mut g, Action::Activate(o, 0));
    assert!(scry_count(&mut g) >= 1);
    assert_eq!(g.obj(o).zone, Zone::Graveyard);
}

#[test]
fn ulcerate_shrinks_and_costs_three_life() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Serra Angel");
    let u = hand(&mut g, 0, "Ulcerate");
    cast_with(&mut g, u, pick(vec![Target::Object(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (1, 1));
    assert_eq!(life(&g)[0], 37);
}

#[test]
fn condescend_counters_unless_paid_then_scries() {
    let mut g = game2();
    let b = bolt_at(&mut g, 1);
    let c = hand(&mut g, 0, "Condescend");
    act(&mut g, Action::CastX(c, 20));
    act(&mut g, Action::Target(Target::Object(b)));
    assert!(scry_count(&mut g) >= 1);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40]);
}

#[test]
fn cryptic_annelid_scries_one_two_three() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Cryptic Annelid");
    act(&mut g, Action::Cast(c));
    assert!(scry_count(&mut g) >= 3, "three scries");
}

#[test]
fn goblin_lookout_pumps_every_goblin() {
    let mut g = game2();
    let lookout = put(&mut g, 0, "Goblin Lookout");
    let fodder = put(&mut g, 0, "Goblin Lookout");
    let theirs = put(&mut g, 1, "Goblin Lookout");
    act(&mut g, Action::ActivateWith(lookout, 0, fodder));
    settle(&mut g);
    assert_eq!(g.obj(fodder).zone, Zone::Graveyard);
    assert_eq!(g.power(lookout), 3);
    assert_eq!(g.power(theirs), 3, "Goblin creatures: everyone's");
}

#[test]
fn mangara_exiles_itself_and_a_permanent() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mangara of Corondor");
    let ring = put(&mut g, 1, "Sol Ring");
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Exile);
    assert_eq!(g.obj(m).zone, Zone::Exile);
}

#[test]
fn doomed_dissenter_leaves_a_zombie() {
    let mut g = game2();
    let d = put(&mut g, 0, "Doomed Dissenter");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(d)]));
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 1);
    assert_eq!((g.power(z[0]), g.toughness(z[0])), (2, 2));
    assert!(g.def_of(z[0]).colors[2]);
}

#[test]
fn ray_of_revelation_destroys_and_flashes_back() {
    let mut g = game2();
    let e1 = put(&mut g, 1, "Contemplation");
    let e2 = put(&mut g, 1, "Contemplation");
    let r = hand(&mut g, 0, "Ray of Revelation");
    cast_with(&mut g, r, pick(vec![Target::Object(e1)]));
    assert_eq!(g.obj(e1).zone, Zone::Graveyard);
    act(&mut g, Action::CastFlashback(r));
    run(&mut g, pick(vec![Target::Object(e2)]));
    assert_eq!(g.obj(e2).zone, Zone::Graveyard);
    assert_eq!(g.obj(r).zone, Zone::Exile);
}

#[test]
fn hell_mongrel_pumps_by_discarding() {
    let mut g = game2();
    let h = put(&mut g, 0, "Hell Mongrel");
    let card = hand(&mut g, 0, "Plains");
    act(&mut g, Action::ActivateWith(h, 0, card));
    settle(&mut g);
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
    assert_eq!(g.power(h), 5);
}

#[test]
fn seller_of_songbirds_makes_a_white_bird() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Seller of Songbirds");
    cast_with(&mut g, s, first);
    let b = tokens(&g, 0, "Bird");
    assert_eq!(b.len(), 1);
    assert!(g.keywords(b[0]).has(Keywords::FLYING));
    assert!(g.def_of(b[0]).colors[0]);
}

#[test]
fn obsessive_search_draws_and_can_be_cast_for_madness() {
    let mut g = game2();
    let o = hand(&mut g, 0, "Obsessive Search");
    let before = hand_len(&g, 0);
    cast_with(&mut g, o, first);
    assert_eq!(hand_len(&g, 0), before);
    // Discarded to Hell Mongrel: exiled, cast for {U}.
    let h = put(&mut g, 0, "Hell Mongrel");
    let o = hand(&mut g, 0, "Obsessive Search");
    act(&mut g, Action::ActivateWith(h, 0, o));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(o).zone, Zone::Graveyard, "cast with madness, resolved");
}

#[test]
fn glimmerburst_draws_two_and_makes_a_glimmer() {
    let mut g = game2();
    let gb = hand(&mut g, 0, "Glimmerburst");
    let before = hand_len(&g, 0);
    cast_with(&mut g, gb, first);
    assert_eq!(hand_len(&g, 0), before + 1);
    let gl = tokens(&g, 0, "Glimmer");
    assert_eq!(gl.len(), 1);
    assert!(g.types_of(gl[0]).enchantment && g.types_of(gl[0]).creature);
}

#[test]
fn gleaming_geardrake_investigates_and_grows_on_artifact_sacrifice() {
    let mut g = game2();
    let gd = hand(&mut g, 0, "Gleaming Geardrake");
    cast_with(&mut g, gd, first);
    let clue = tokens(&g, 0, "Clue");
    assert_eq!(clue.len(), 1);
    act(&mut g, Action::Activate(clue[0], 0));
    settle(&mut g);
    assert_eq!(g.obj(gd).counters, 1);
}

#[test]
fn bronzeplate_boar_reconfigures() {
    let mut g = game2();
    let b = put(&mut g, 0, "Bronzeplate Boar");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(b, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (5, 4));
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
}

#[test]
fn pillar_of_flame_exiles_what_it_kills() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let p = hand(&mut g, 0, "Pillar of Flame");
    cast_with(&mut g, p, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    let p = hand(&mut g, 0, "Pillar of Flame");
    cast_with(&mut g, p, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 38);
}

#[test]
fn birthday_escape_draws_and_tempts() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Birthday Escape");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let before = hand_len(&g, 0);
    cast_with(&mut g, b, first);
    assert_eq!(hand_len(&g, 0), before);
    assert_eq!(g.ring_level(0), 1);
    assert_eq!(g.ring_bearer(0), Some(bears));
}

#[test]
fn dinosaur_stampede_pumps_attackers() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[bears]);
    settle(&mut g);
    let s = hand(&mut g, 0, "Dinosaur Stampede");
    cast_with(&mut g, s, first);
    assert_eq!(g.power(bears), 4);
    assert!(!g.keywords(bears).has(Keywords::TRAMPLE), "not a Dinosaur");
}

#[test]
fn elite_guardmage_gains_and_draws() {
    let mut g = game2();
    let e = hand(&mut g, 0, "Elite Guardmage");
    let before = hand_len(&g, 0);
    cast_with(&mut g, e, first);
    assert_eq!(life(&g)[0], 43);
    assert_eq!(hand_len(&g, 0), before);
}

#[test]
fn rangers_guile_pumps_and_grants_hexproof() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let r = hand(&mut g, 0, "Ranger's Guile");
    cast_with(&mut g, r, pick(vec![Target::Object(bears)]));
    assert_eq!(g.power(bears), 3);
    assert!(g.keywords(bears).has(Keywords::HEXPROOF));
}

#[test]
fn faithless_salvaging_loots_and_rebounds() {
    let mut g = game2();
    let f = hand(&mut g, 0, "Faithless Salvaging");
    hand(&mut g, 0, "Plains");
    let before = hand_len(&g, 0);
    cast_with(&mut g, f, first);
    assert_eq!(hand_len(&g, 0), before - 1, "cast, discard one, draw one");
    assert_eq!(g.obj(f).zone, Zone::Exile, "rebound");
}

#[test]
fn deaths_shadow_shrinks_by_your_life() {
    let mut g = game2();
    g.players[0].life = 10;
    let d = put(&mut g, 0, "Death's Shadow");
    assert_eq!((g.power(d), g.toughness(d)), (3, 3));
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Player(0)]));
    assert_eq!((g.power(d), g.toughness(d)), (6, 6));
    g.players[0].life = 13;
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Player(1)]));
    assert_eq!(g.obj(d).zone, Zone::Graveyard, "0/0 at 13 life");
}

#[test]
fn aerie_ouphes_shoots_a_flier_and_persists() {
    let mut g = game2();
    let o = put(&mut g, 0, "Aerie Ouphes");
    let angel = put(&mut g, 1, "Serra Angel");
    act(&mut g, Action::Activate(o, 0));
    run(&mut g, pick(vec![Target::Object(angel)]));
    assert_eq!(g.obj(angel).damage, 3, "its last-known power");
    let back = named(&g, 0, "Aerie Ouphes");
    assert_eq!(back.len(), 1);
    assert_eq!(g.power(back[0]), 2);
}

#[test]
fn hulk_counters_each_other_creature_on_attack() {
    let mut g = game2();
    let h = put(&mut g, 0, "Hulk, Brutal Brawler");
    let bears = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[h]);
    settle(&mut g);
    assert_eq!(g.obj(bears).counters, 1);
    assert_eq!(g.obj(h).counters, 0);
}

#[test]
fn ghoulcallers_chant_returns_two_zombies() {
    let mut g = game2();
    let a = graveyard(&mut g, 0, "Gurmag Angler");
    let b = graveyard(&mut g, 0, "Gurmag Angler");
    let c = hand(&mut g, 0, "Ghoulcaller's Chant");
    act(&mut g, Action::CastModal(c, 1));
    let offered = object_targets(&g);
    assert!(offered.contains(&a) && offered.contains(&b));
    run(&mut g, pick(vec![Target::Object(a), Target::Object(b)]));
    assert_eq!((g.obj(a).zone, g.obj(b).zone), (Zone::Hand, Zone::Hand));
}

#[test]
fn haunt_of_the_dead_marshes_returns_with_a_legend() {
    let mut g = game2();
    let h = graveyard(&mut g, 0, "Haunt of the Dead Marshes");
    assert!(
        !g.legal_actions().contains(&Action::Activate(h, 0)),
        "no legendary creature"
    );
    put(&mut g, 0, "Hulk, Brutal Brawler");
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, no_or_first);
    assert_eq!(g.obj(h).zone, Zone::Battlefield);
    assert!(g.obj(h).tapped);
}

#[test]
fn tamiyos_epiphany_scries_four_and_draws_two() {
    let mut g = game2();
    let t = hand(&mut g, 0, "Tamiyo's Epiphany");
    let before = hand_len(&g, 0);
    act(&mut g, Action::Cast(t));
    assert!(scry_count(&mut g) >= 1);
    assert_eq!(hand_len(&g, 0), before + 1);
}

#[test]
fn omen_of_the_dead_returns_a_creature_card() {
    let mut g = game2();
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let o = hand(&mut g, 0, "Omen of the Dead");
    cast_with(&mut g, o, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    act(&mut g, Action::Activate(o, 0));
    assert!(scry_count(&mut g) >= 1);
    assert_eq!(g.obj(o).zone, Zone::Graveyard);
}

#[test]
fn ionize_counters_and_burns_the_far_caster() {
    let mut g = game_n(4);
    let mine = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(mine));
    act(&mut g, Action::Target(Target::Player(1)));
    priority_to(&mut g, 2);
    let theirs = hand(&mut g, 2, "Lightning Bolt");
    act(&mut g, Action::Cast(theirs));
    act(&mut g, Action::Target(Target::Player(3)));
    priority_to(&mut g, 0);
    let ion = hand(&mut g, 0, "Ionize");
    act(&mut g, Action::Cast(ion));
    act(&mut g, Action::Target(Target::Object(theirs)));
    settle(&mut g);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 37, 38, 40]);
}

#[test]
fn clarion_spirit_makes_a_spirit_on_the_second_spell() {
    let mut g = game2();
    put(&mut g, 0, "Clarion Spirit");
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Player(1)]));
    assert!(tokens(&g, 0, "Spirit").is_empty());
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Player(1)]));
    let s = tokens(&g, 0, "Spirit");
    assert_eq!(s.len(), 1);
    assert!(g.keywords(s[0]).has(Keywords::FLYING) && g.def_of(s[0]).colors[0]);
}

#[test]
fn thud_flings_the_sacrificed_power() {
    let mut g = game_n(4);
    let angel = put(&mut g, 0, "Serra Angel");
    let t = hand(&mut g, 0, "Thud");
    act(&mut g, Action::CastWith(t, angel));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
}

#[test]
fn morbid_curiosity_draws_the_sacrificed_mana_value() {
    let mut g = game2();
    let angel = put(&mut g, 0, "Serra Angel");
    let m = hand(&mut g, 0, "Morbid Curiosity");
    let before = hand_len(&g, 0);
    act(&mut g, Action::CastWith(m, angel));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), before - 1 + 5);
}

#[test]
fn inner_fire_adds_red_per_card_in_hand() {
    let mut g = game2();
    for _ in 0..3 {
        hand(&mut g, 0, "Plains");
    }
    let f = hand(&mut g, 0, "Inner Fire");
    let n = hand_len(&g, 0) - 1;
    cast_with(&mut g, f, first);
    let reds = g.players[0].pool.iter().filter(|m| m.colors[3]).count();
    assert_eq!(reds, n);
}

#[test]
fn price_of_progress_hits_each_player_for_their_nonbasics() {
    let mut g = game_n(4);
    put(&mut g, 2, "Soured Springs");
    put(&mut g, 2, "Highland Weald");
    put(&mut g, 3, "Soured Springs");
    let p = hand(&mut g, 0, "Price of Progress");
    cast_with(&mut g, p, first);
    assert_eq!(life(&g), vec![40, 40, 36, 38]);
}

#[test]
fn wing_storm_hits_each_player_for_their_fliers() {
    let mut g = game_n(4);
    put(&mut g, 2, "Serra Angel");
    put(&mut g, 2, "Cloudkin Seer");
    put(&mut g, 1, "Grizzly Bears");
    let w = hand(&mut g, 0, "Wing Storm");
    cast_with(&mut g, w, first);
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
}

#[test]
fn spider_man_miles_morales_counters_and_tramples_the_others() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let s = hand(&mut g, 0, "Spider-Man, Miles Morales");
    cast_with(&mut g, s, first);
    assert_eq!(g.obj(bears).counters, 1);
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
    assert_eq!(g.obj(s).counters, 0);
}

#[test]
fn frantic_confrontation_pumps_by_x() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let f = hand(&mut g, 0, "Frantic Confrontation");
    act(&mut g, Action::CastX(f, 3));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (5, 2));
    assert!(g.keywords(bears).has(Keywords::FIRST_STRIKE) && g.keywords(bears).has(Keywords::TRAMPLE));
}

#[test]
fn terra_eternal_makes_every_land_indestructible() {
    let mut g = game2();
    put(&mut g, 0, "Terra Eternal");
    let theirs = put(&mut g, 1, "Soured Springs");
    assert!(g.keywords(theirs).has(Keywords::INDESTRUCTIBLE));
    let mine = put(&mut g, 0, "Highland Weald");
    assert!(g.keywords(mine).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn stormclaw_rager_sacrifices_another_to_grow_and_draw() {
    let mut g = game2();
    let r = put(&mut g, 0, "Stormclaw Rager");
    let ring = put(&mut g, 0, "Sol Ring");
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(r, 0, r)),
        "another"
    );
    let before = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(r, 0, ring));
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(r).counters, 1);
    assert_eq!(hand_len(&g, 0), before + 1);
}

#[test]
fn extruder_sacrifices_artifacts_for_counters() {
    let mut g = game2();
    let e = put(&mut g, 0, "Extruder");
    let ring = put(&mut g, 0, "Sol Ring");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(e, 0, ring));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(bears).counters, 1);
}

#[test]
fn vilespawn_spider_mills_and_makes_insects_per_creature_card() {
    let mut g = game2();
    let s = put(&mut g, 0, "Vilespawn Spider");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Serra Angel");
    graveyard(&mut g, 0, "Plains");
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    // The Spider itself is a creature card in the graveyard by then.
    assert_eq!(tokens(&g, 0, "Insect").len(), 3);
    let lib = g.players[0].library.len();
    turn_of(&mut g, 4, 1);
    let s2 = put(&mut g, 0, "Vilespawn Spider");
    let _ = s2;
    turn_of(&mut g, 5, 0);
    assert_eq!(g.players[0].library.len(), lib - 2, "drew one, milled one");
}

#[test]
fn drannith_ruins_counters_a_fresh_non_human() {
    let mut g = game2();
    let r = put(&mut g, 0, "Drannith Ruins");
    let old = put(&mut g, 0, "Grizzly Bears");
    let fresh = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, fresh, first);
    act(&mut g, Action::Activate(r, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&fresh) && !offered.contains(&old));
    run(&mut g, pick(vec![Target::Object(fresh)]));
    assert_eq!(g.obj(fresh).counters, 2);
}

#[test]
fn furyborn_hellkite_bloodthirst_after_a_far_opponent_is_hit() {
    let mut g = game_n(4);
    let h = hand(&mut g, 0, "Furyborn Hellkite");
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Player(2)]));
    cast_with(&mut g, h, first);
    assert_eq!(g.obj(h).counters, 6);
}

#[test]
fn wildfire_elemental_pumps_the_team_when_a_far_opponent_is_burned() {
    let mut g = game_n(4);
    let w = put(&mut g, 0, "Wildfire Elemental");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Player(2)]));
    assert_eq!((g.power(w), g.power(bears)), (4, 3));
    assert_eq!(g.power(theirs), 2);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(bears), 2);
}

#[test]
fn captain_america_battalion_counters_attackers_and_makes_them_indestructible() {
    let mut g = game2();
    let cap = put(&mut g, 0, "Captain America, Skybound");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[cap, a, b]);
    settle(&mut g);
    for x in [cap, a, b] {
        assert_eq!(g.obj(x).counters, 1);
        assert!(g.keywords(x).has(Keywords::INDESTRUCTIBLE));
    }
    assert_eq!(g.obj(home).counters, 0);
}

#[test]
fn captain_america_needs_two_other_attackers() {
    let mut g = game2();
    let cap = put(&mut g, 0, "Captain America, Skybound");
    let a = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[cap, a]);
    settle(&mut g);
    assert_eq!(g.obj(a).counters, 0);
}

#[test]
fn cerebral_vortex_draws_then_burns_the_far_target() {
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Cerebral Vortex");
    let before = hand_len(&g, 2);
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(hand_len(&g, 2), before + 2);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
}

#[test]
fn archangels_light_gains_per_card_then_shuffles_the_graveyard_in() {
    let mut g = game2();
    for _ in 0..3 {
        graveyard(&mut g, 0, "Plains");
    }
    let lib = g.players[0].library.len();
    let a = hand(&mut g, 0, "Archangel's Light");
    cast_with(&mut g, a, first);
    assert_eq!(life(&g)[0], 46);
    assert_eq!(
        g.players[0].graveyard,
        vec![a],
        "the Light goes there after resolving"
    );
    assert_eq!(g.players[0].library.len(), lib + 3);
}

#[test]
fn aspect_of_hydra_pumps_by_green_devotion() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Scythe Leopard");
    let a = hand(&mut g, 0, "Aspect of Hydra");
    cast_with(&mut g, a, pick(vec![Target::Object(bears)]));
    // Grizzly Bears {1}{G} and Scythe Leopard {G}: devotion 2.
    assert_eq!(g.power(bears), 4);
}

#[test]
fn higure_tutors_a_ninja_on_combat_damage_to_a_far_opponent() {
    let mut g = multi(4);
    let h = put(&mut g, 0, "Higure, the Still Wind");
    let ninja = on_top(&mut g, 0, "Higure, the Still Wind");
    for _ in 0..3 {
        on_top(&mut g, 0, "Plains");
    }
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::AttackPlayer(h, 2));
    act(&mut g, Action::FinishAttacks);
    let mut guard = 0;
    let mut asked = false;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 200);
        let l = g.legal_actions();
        if l.contains(&Action::Pick(ninja)) {
            act(&mut g, Action::Pick(ninja));
        } else if l.contains(&Action::Yes) {
            asked = true;
            act(&mut g, Action::Yes);
        } else {
            step(&mut g);
        }
    }
    assert!(asked, "you may search");
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
    assert_eq!(g.obj(ninja).zone, Zone::Hand);
}

#[test]
fn higure_may_decline_the_search() {
    let mut g = multi(4);
    let h = put(&mut g, 0, "Higure, the Still Wind");
    let ninja = on_top(&mut g, 0, "Higure, the Still Wind");
    for _ in 0..3 {
        on_top(&mut g, 0, "Plains");
    }
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::AttackPlayer(h, 2));
    act(&mut g, Action::FinishAttacks);
    let library = g.players[0].library.clone();
    let mut declined = false;
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 200);
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Pick(ninja)), "declined: no search");
        if l.contains(&Action::No) {
            declined = true;
            act(&mut g, Action::No);
        } else {
            step(&mut g);
        }
    }
    assert!(declined, "you may search");
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
    assert_eq!(g.obj(ninja).zone, Zone::Library);
    assert_eq!(g.players[0].library, library, "no search, no shuffle");
}

#[test]
fn higure_makes_a_ninja_unblockable() {
    let mut g = game2();
    let h = put(&mut g, 0, "Higure, the Still Wind");
    act(&mut g, Action::Activate(h, 1));
    run(&mut g, pick(vec![Target::Object(h)]));
    assert!(g.keywords(h).has(Keywords::UNBLOCKABLE));
}

#[test]
fn otherworldly_journey_returns_it_with_a_counter_at_end_step() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let o = hand(&mut g, 0, "Otherworldly Journey");
    cast_with(&mut g, o, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    turn_of(&mut g, 4, 1);
    let back = named(&g, 1, "Grizzly Bears");
    assert_eq!(back.len(), 1);
    assert_eq!(g.obj(back[0]).counters, 1);
}

/// Steps to `done`, answering every choice with Yes (else the first legal action).
fn advance_yes(g: &mut Game, done: impl Fn(&Game) -> bool) {
    advance_with(g, done, yes_or_first);
}

/// Steps to `done`, answering every choice with `f`.
fn advance_with(g: &mut Game, done: impl Fn(&Game) -> bool, f: impl Fn(&Game) -> Action) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

#[test]
fn katilda_and_lier_flashback_on_a_human_spell() {
    let mut g = game2();
    put(&mut g, 0, "Katilda and Lier");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    assert!(!g.legal_actions().contains(&Action::CastFlashback(bolt)));
    let h = hand(&mut g, 0, "Samite Herbalist");
    cast_with(&mut g, h, pick(vec![Target::Object(bolt)]));
    assert!(g.legal_actions().contains(&Action::CastFlashback(bolt)));
}

#[test]
fn black_widow_both_draw_two_with_a_far_opponent() {
    let mut g = multi(4);
    let w = put(&mut g, 0, "Black Widow, Intel Expert");
    let before: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    attack_seat(&mut g, &[w], 2);
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(after, vec![before[0] + 2, before[1], before[2] + 2, before[3]]);
}

#[test]
fn green_goblin_discard_makes_each_opponent_discard() {
    let mut g = multi(4);
    put(&mut g, 0, "Green Goblin, Back for More");
    for p in 0..4 {
        hand(&mut g, p, "Plains");
    }
    let before: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    advance_yes(&mut g, |g| g.step == Step::Main2);
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(after, before.iter().map(|n| n - 1).collect::<Vec<_>>());
}

#[test]
fn green_goblin_declined_discard_does_nothing() {
    let mut g = multi(4);
    put(&mut g, 0, "Green Goblin, Back for More");
    for p in 0..4 {
        hand(&mut g, p, "Plains");
    }
    let before: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    advance_with(&mut g, |g| g.step == Step::Main2, no_or_first);
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(after, before);
}

#[test]
fn meteoric_mace_cascades_and_equips() {
    let mut g = game_with(2, 6);
    let bears = on_top(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Meteoric Mace");
    act(&mut g, Action::Cast(m));
    while !matches!(g.pending, Pending::FreeCast(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "cascaded into");
    g.objects[bears.0 as usize].since_turn = 0;
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.power(bears), 6);
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
}

#[test]
fn clout_of_the_dominus_by_colour() {
    let mut g = game2();
    let owl = put(&mut g, 0, "Augury Owl");
    let c = hand(&mut g, 0, "Clout of the Dominus");
    cast_with(&mut g, c, pick(vec![Target::Object(owl)]));
    assert_eq!(g.power(owl), 2);
    assert!(g.keywords(owl).has(Keywords::SHROUD));
    assert!(!g.keywords(owl).has(Keywords::HASTE));
    let hatch = put(&mut g, 0, "Dragon Hatchling");
    let c = hand(&mut g, 0, "Clout of the Dominus");
    cast_with(&mut g, c, pick(vec![Target::Object(hatch)]));
    assert_eq!(g.power(hatch), 1);
    assert!(g.keywords(hatch).has(Keywords::HASTE));
    assert!(!g.keywords(hatch).has(Keywords::SHROUD));
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Clout of the Dominus");
    cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
    assert_eq!(g.power(bears), 2, "green: nothing");
}

#[test]
fn wondrous_revival_returns_hero_cards() {
    let mut g = game_with(2, 6);
    let a = graveyard(&mut g, 0, "Black Widow, Intel Expert");
    let b = graveyard(&mut g, 0, "Captain America, Skybound");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    assert!(!targets_for(&g, "Wondrous Revival").contains(&bears));
    let w = hand(&mut g, 0, "Wondrous Revival");
    cast_with(
        &mut g,
        w,
        answer(vec![
            Action::Target(Target::Object(a)),
            Action::Target(Target::Object(b)),
        ]),
    );
    assert_eq!(g.obj(a).zone, Zone::Battlefield);
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
}

/// The objects first offered as targets for `name` cast from hand, on a copy of the game.
fn targets_for(g: &Game, name: &str) -> Vec<ObjId> {
    let mut probe = g.clone();
    let c = hand(&mut probe, 0, name);
    act(&mut probe, Action::Cast(c));
    object_targets(&probe)
}

#[test]
fn bohn_grants_foretell_and_goads_on_the_second_spell() {
    let mut g = multi(4);
    put(&mut g, 0, "Bohn, Beguiling Balladeer");
    let far = put(&mut g, 2, "Grizzly Bears");
    let near = put(&mut g, 1, "Grizzly Bears");
    let card = hand(&mut g, 0, "Lightning Bolt");
    assert!(
        g.legal_actions().contains(&Action::Activate(card, 0)),
        "foretell from hand"
    );
    let b1 = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b1, pick(vec![Target::Player(3)]));
    assert!(!g.is_goaded(far));
    let b2 = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b2));
    act(&mut g, Action::Target(Target::Player(3)));
    run(&mut g, pick(vec![Target::Object(far)]));
    assert!(g.is_goaded(far));
    assert!(!g.is_goaded(near));
}

#[test]
fn wiccan_exiles_the_top_card_playable_on_a_noncreature_spell() {
    let mut g = game2();
    put(&mut g, 0, "Wiccan, Young Avenger");
    let top = on_top(&mut g, 0, "Lightning Bolt");
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Player(1)]));
    assert_eq!(g.obj(top).zone, Zone::Exile);
    assert!(g.legal_actions().contains(&Action::Cast(top)));
    let h = hand(&mut g, 0, "Samite Herbalist");
    let top2 = on_top(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, h, first);
    assert_eq!(g.obj(top2).zone, Zone::Library, "a creature spell: nothing");
}

#[test]
fn brutalizer_exarch_bottoms_a_noncreature_permanent_or_tutors() {
    let mut g = game_with(2, 6);
    let ring = put(&mut g, 1, "Sol Ring");
    let e = hand(&mut g, 0, "Brutalizer Exarch");
    cast_with(
        &mut g,
        e,
        answer(vec![Action::Mode(1), Action::Target(Target::Object(ring))]),
    );
    assert_eq!(g.obj(ring).zone, Zone::Library);
    assert_eq!(g.players[1].library[0], ring, "the bottom");
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    g.players[0].library.retain(|&x| x != bears);
    g.players[0].library.insert(0, bears);
    let e = hand(&mut g, 0, "Brutalizer Exarch");
    cast_with(&mut g, e, answer(vec![Action::Mode(0), Action::Pick(bears)]));
    assert_eq!(*g.players[0].library.last().unwrap(), bears, "on top");
}

#[test]
fn the_duke_moves_a_counter_and_grants_hexproof() {
    let mut g = game2();
    let d = hand(&mut g, 0, "The Duke, Rebel Sentry");
    cast_with(&mut g, d, first);
    assert_eq!(g.obj(d).counters, 1);
    g.objects[d.0 as usize].since_turn = 0;
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(d, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(d).counters, 0);
    assert_eq!(g.obj(bears).counters, 1);
    assert!(g.keywords(bears).has(Keywords::HEXPROOF));
    assert!(g.obj(d).tapped);
}

#[test]
fn silverclad_ferocidons_makes_each_opponent_sacrifice_when_damaged() {
    let mut g = multi(4);
    let f = put(&mut g, 0, "Silverclad Ferocidons");
    let counts: Vec<usize> = (0..4).map(|p| g.permanents(p).count()).collect();
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Object(f)]));
    let after: Vec<usize> = (0..4).map(|p| g.permanents(p).count()).collect();
    assert_eq!(
        after,
        vec![counts[0], counts[1] - 1, counts[2] - 1, counts[3] - 1]
    );
}

#[test]
fn might_of_old_krosa_is_bigger_in_your_main_phase() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Might of Old Krosa");
    cast_with(&mut g, m, pick(vec![Target::Object(bears)]));
    assert_eq!(g.power(bears), 6, "+4/+4 in the main phase");
    // On the opponent's turn: +2/+2.
    turn_of(&mut g, 4, 1);
    let m = hand(&mut g, 0, "Might of Old Krosa");
    act(&mut g, Action::PassPriority);
    while g.pending != Pending::Priority(0) {
        step(&mut g);
    }
    act(&mut g, Action::Cast(m));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.power(bears), 4);
}

#[test]
fn seton_taps_a_druid_for_green() {
    let mut g = game2();
    let s = put(&mut g, 0, "Seton, Krosan Protector");
    let druid = put(&mut g, 0, "Primal Druid");
    let pool = g.players[0].pool.len();
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::ActivateWith(x, 0, y) if *x == s && *y == druid))
        .expect("tap another Druid");
    act(&mut g, a);
    settle(&mut g);
    assert!(g.obj(druid).tapped);
    assert!(!g.obj(s).tapped);
    assert_eq!(g.players[0].pool.len(), pool + 1);
}

#[test]
fn howl_of_the_horde_copies_once_or_twice_with_raid() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Howl of the Horde");
    cast_with(&mut g, h, first);
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 34, "the Bolt and one copy");
    // Raid: two copies.
    let mut g = game_with(2, 6);
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[bears]);
    assert_eq!(life(&g)[1], 38);
    let h = hand(&mut g, 0, "Howl of the Horde");
    cast_with(&mut g, h, first);
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 29, "the Bolt and two copies");
}

#[test]
fn fervent_champion_pumps_another_attacking_knight() {
    let mut g = game2();
    let f = put(&mut g, 0, "Fervent Champion");
    let k = put(&mut g, 0, "Fervent Champion");
    declare(&mut g, &[f, k]);
    run(&mut g, first);
    assert_eq!(g.power(f) + g.power(k), 4, "each pumps the other");
}

#[test]
fn fervent_champion_cuts_equip_costs_by_three() {
    let mut g = game_with(2, 0);
    let f = put(&mut g, 0, "Fervent Champion");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let m = put(&mut g, 0, "Meteoric Mace");
    put(&mut g, 0, "Mountain");
    act(&mut g, Action::Activate(m, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&f));
    assert!(!offered.contains(&bears), "{{4}} can't be paid for the Bears");
    act(&mut g, Action::Target(Target::Object(f)));
    settle(&mut g);
    assert_eq!(g.power(f), 5);
}

#[test]
fn flensing_raptor_pumps_another_toxic_creature() {
    let mut g = game2();
    let other = put(&mut g, 0, "Flensing Raptor");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let r = hand(&mut g, 0, "Flensing Raptor");
    assert!(!targets_for(&g, "Flensing Raptor").contains(&bears));
    cast_with(&mut g, r, pick(vec![Target::Object(other)]));
    assert_eq!(g.power(other), 3);
    attack(&mut g, &[other]);
    assert_eq!(g.players[1].poison, 1, "toxic 1");
}

#[test]
fn visage_bandit_copies_your_creature_or_plots() {
    let mut g = game2();
    let owl = put(&mut g, 0, "Augury Owl");
    let theirs = put(&mut g, 1, "Serra Angel");
    let v = hand(&mut g, 0, "Visage Bandit");
    act(&mut g, Action::Cast(v));
    while !matches!(g.pending, Pending::Decide(_)) {
        act(&mut g, Action::PassPriority);
    }
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Pick(owl)));
    assert!(!legal.contains(&Action::Pick(theirs)));
    act(&mut g, Action::Pick(owl));
    settle(&mut g);
    assert_eq!(g.def_of(v).name, "Augury Owl");
    assert!(g.has_subtype(v, "Rogue"));
    let v2 = hand(&mut g, 0, "Visage Bandit");
    act(&mut g, Action::Activate(v2, 0));
    settle(&mut g);
    assert_eq!(g.obj(v2).zone, Zone::Exile, "plotted");
}

#[test]
fn culling_dais_stores_charge_and_draws_for_it() {
    let mut g = game2();
    let d = put(&mut g, 0, "Culling Dais");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(d, 0, bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    turn_of(&mut g, 5, 0);
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(d, 0, bears));
    settle(&mut g);
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(d, 1));
    settle(&mut g);
    assert_eq!(g.obj(d).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n + 2);
}

#[test]
fn skyblades_boon_returns_from_the_battlefield_or_graveyard() {
    let mut g = game_with(2, 6);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let b = hand(&mut g, 0, "Skyblade's Boon");
    cast_with(&mut g, b, pick(vec![Target::Object(bears)]));
    assert_eq!(g.power(bears), 3);
    assert!(g.keywords(bears).has(Keywords::FLYING));
    act(&mut g, Action::Activate(b, 0));
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Hand);
    let dead = graveyard(&mut g, 0, "Skyblade's Boon");
    assert!(g.legal_actions().contains(&Action::Activate(dead, 1)));
    assert!(!g.legal_actions().contains(&Action::Activate(dead, 0)));
    act(&mut g, Action::Activate(dead, 1));
    settle(&mut g);
    assert_eq!(g.obj(dead).zone, Zone::Hand);
}

#[test]
fn shreds_of_sanity_returns_an_instant_and_a_sorcery() {
    let mut g = game2();
    let i = graveyard(&mut g, 0, "Lightning Bolt");
    let i2 = graveyard(&mut g, 0, "Lightning Bolt");
    let s = graveyard(&mut g, 0, "Tamiyo's Epiphany");
    let sh = hand(&mut g, 0, "Shreds of Sanity");
    act(&mut g, Action::Cast(sh));
    act(&mut g, Action::Target(Target::Object(i)));
    let offered = object_targets(&g);
    assert!(offered.contains(&s));
    assert!(!offered.contains(&i2), "one instant only");
    act(&mut g, Action::Target(Target::Object(s)));
    settle(&mut g);
    assert_eq!(g.obj(sh).zone, Zone::Exile);
    let back = [i, s].iter().filter(|&&x| g.obj(x).zone == Zone::Hand).count();
    assert!(back >= 1, "both returned, then one card discarded");
    assert_eq!(g.players[0].graveyard.len(), 2, "the other Bolt and the discard");
}

#[test]
fn divining_witch_digs_for_a_named_card() {
    let mut g = game2();
    let w = put(&mut g, 0, "Divining Witch");
    let target = g.add_card(0, cid("Sol Ring"), Zone::Library);
    {
        let lib = &mut g.players[0].library;
        let c = lib.pop().expect("the card");
        let n = lib.len();
        lib.insert(n - 9, c);
    }
    let card = hand(&mut g, 0, "Plains");
    act(&mut g, Action::ActivateWith(w, 0, card));
    while !matches!(g.pending, Pending::Decide(_)) {
        act(&mut g, Action::PassPriority);
    }
    let named = |a: &Action| matches!(a, Action::Pick(c) if g.def_of(*c).name == "Sol Ring");
    let ring = g.legal_actions().into_iter().find(named).expect("the name");
    act(&mut g, ring);
    settle(&mut g);
    assert_eq!(g.obj(target).zone, Zone::Hand);
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
}

#[test]
fn drowner_of_truth_makes_spawn_only_if_colorless_was_spent() {
    let mut g = game_with(2, 0);
    for land in ["Forest", "Forest", "Forest", "Island", "Island"] {
        put(&mut g, 0, land);
    }
    put(&mut g, 0, "Sol Ring");
    let d = hand(&mut g, 0, "Drowner of Truth // Drowned Jungle");
    cast_with(&mut g, d, first);
    assert_eq!(g.obj(d).zone, Zone::Battlefield);
    assert_eq!(tokens(&g, 0, "Eldrazi Spawn").len(), 2);
    let mut g = game_with(2, 0);
    for land in [
        "Forest", "Forest", "Forest", "Forest", "Island", "Island", "Island",
    ] {
        put(&mut g, 0, land);
    }
    let d = hand(&mut g, 0, "Drowner of Truth // Drowned Jungle");
    cast_with(&mut g, d, first);
    assert_eq!(g.obj(d).zone, Zone::Battlefield);
    assert!(tokens(&g, 0, "Eldrazi Spawn").is_empty(), "no {{C}} spent");
    let j = hand(&mut g, 0, "Drowner of Truth // Drowned Jungle");
    act(&mut g, Action::PlayLand(j));
    settle(&mut g);
    assert_eq!(g.def_of(j).name, "Drowned Jungle");
    assert!(g.obj(j).tapped);
}

#[test]
fn mr_orfeo_doubles_a_creatures_power_on_attack() {
    let mut g = game2();
    put(&mut g, 0, "Mr. Orfeo, the Boulder");
    let bears = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[bears]);
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.power(bears), 4);
}

#[test]
fn time_to_feed_fights_and_gains_when_it_dies() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let owl = put(&mut g, 1, "Augury Owl");
    let t = hand(&mut g, 0, "Time to Feed");
    assert!(!targets_for(&g, "Time to Feed").contains(&bears), "theirs first");
    cast_with(
        &mut g,
        t,
        answer(vec![
            Action::Target(Target::Object(owl)),
            Action::Target(Target::Object(bears)),
        ]),
    );
    assert_eq!(g.obj(owl).zone, Zone::Graveyard);
    assert_eq!(g.obj(bears).damage, 1);
    assert_eq!(life(&g)[0], 43);
}

#[test]
fn archetype_of_finality_gives_yours_deathtouch_and_strips_theirs() {
    let mut g = game2();
    put(&mut g, 0, "Archetype of Finality");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(g.keywords(mine).has(Keywords::DEATHTOUCH));
    let t = put(&mut g, 0, "Trostani, Three Whispers");
    act(&mut g, Action::Activate(t, 0));
    run(&mut g, pick(vec![Target::Object(theirs)]));
    assert!(!g.keywords(theirs).has(Keywords::DEATHTOUCH));
}

#[test]
fn bilbos_burglaring_takes_an_artifact_from_each_opponent() {
    let mut g = multi(4);
    let rings: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Sol Ring")).collect();
    let b = hand(&mut g, 0, "Bilbo's Burglaring");
    let picks = rings.iter().map(|&r| Action::Target(Target::Object(r))).collect();
    cast_with(&mut g, b, answer(picks));
    for r in rings {
        assert_eq!(g.obj(r).controller, 0);
    }
}

#[test]
fn crumb_and_get_it_gifts_a_food_for_indestructible() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Crumb and Get It");
    act(&mut g, Action::CastKicked(c));
    run(
        &mut g,
        answer(vec![
            Action::Target(Target::Object(bears)),
            Action::ChoosePlayer(2),
        ]),
    );
    assert_eq!(g.power(bears), 4);
    assert!(g.keywords(bears).has(Keywords::INDESTRUCTIBLE));
    assert_eq!(tokens(&g, 2, "Food").len(), 1, "the chosen opponent");
    assert!(tokens(&g, 1, "Food").is_empty());
    let c = hand(&mut g, 0, "Crumb and Get It");
    let other = put(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, c, pick(vec![Target::Object(other)]));
    assert_eq!(g.power(other), 4);
    assert!(!g.keywords(other).has(Keywords::INDESTRUCTIBLE), "no gift");
}

#[test]
fn assault_on_osgiliath_amasses_and_arms_goblins_and_orcs() {
    let mut g = game_with(2, 6);
    let goblin = put(&mut g, 0, "Goblin Lookout");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Assault on Osgiliath");
    act(&mut g, Action::CastX(a, 2));
    settle(&mut g);
    let army = tokens(&g, 0, "Orc Army");
    assert_eq!(army.len(), 1);
    assert_eq!(g.power(army[0]), 2);
    for x in [goblin, army[0]] {
        assert!(g.keywords(x).has(Keywords::DOUBLE_STRIKE.with(Keywords::HASTE)));
    }
    assert!(!g.keywords(bears).has(Keywords::HASTE));
}

#[test]
fn demonic_gifts_returns_the_creature_when_it_dies() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let d = hand(&mut g, 0, "Demonic Gifts");
    cast_with(&mut g, d, pick(vec![Target::Object(bears)]));
    assert_eq!(g.power(bears), 4);
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Object(bears)]));
    let back = named(&g, 0, "Grizzly Bears");
    assert_eq!(back.len(), 1, "returned");
    assert!(!g.obj(back[0]).tapped);
    assert_eq!(g.power(back[0]), 2);
}
