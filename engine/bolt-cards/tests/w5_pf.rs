//! Cards push 5, lane PF: Commander precon cards. Scripts in src/scripts/w5_pf.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn lands(g: &Game, p: usize) -> i32 {
    g.permanents(p).filter(|&x| g.types_of(x).land).count() as i32
}

/// A game with no lands, then `names` on the battlefield for player 0.
fn bare(n: usize, names: &[&str]) -> Game {
    let mut g = game_with(n, 0);
    for name in names {
        put(&mut g, 0, name);
    }
    g
}

#[test]
fn every_lane_w5_pf_card_is_supported() {
    // Parked (card-only isn't enough):
    // Forge of Heroes: [needs:other] no "target commander" filter (commander that entered this turn), nor a creature-or-planeswalker counter choice
    // Collective Effort: [needs:cost][needs:choice] escalate paid by tapping an untapped creature you control, chosen per extra mode
    // Explorer's Scope: [needs:branch] look at the top card; if it's a land you may put it onto the battlefield tapped (no reveal)
    // Brawn: [needs:other] a static ability that works from your graveyard (while you control a Forest)
    // Ichor Elixir: [needs:other] replacement: roll one more planar die and ignore one
    // Compulsive Research: [needs:choice] target player discards two cards unless they discard a land card
    // Death by Dragons: [needs:other][needs:multiplayer] each player other than the target player creates a token
    // Masked Admirers: [needs:keyword-trigger][needs:zone-cast] a graveyard trigger on casting a creature spell (pay {G}{G}: return it to hand)
    // Dire Fleet Daredevil: [needs:zone-cast] exile an instant/sorcery from an opponent's graveyard, cast it this turn with mana of any type, exile it instead of the graveyard
    // Conqueror's Flail: [needs:count][needs:other] +1/+1 per colour among your permanents; opponents can't cast spells on your turn while attached
    // Inscription of Abundance: [needs:branch] kicked: choose any number of modes; X = greatest power among the target player's creatures
    // Disaster Radius: [needs:cost][needs:count] reveal a creature card from hand as a cost; X = its mana value
    // Unexpectedly Absent: [needs:other] put a permanent into its owner's library just beneath the top X cards
    // Korozda Guildmage: [needs:cost] "Sacrifice a nontoken creature" (no nontoken sacrifice cost; X = its toughness exists)
    // Synthetic Destiny: [needs:count][needs:other] delayed: reveal until that many creature cards, put them onto the battlefield, shuffle the rest
    // Leadership Vacuum: [needs:other] target player returns each commander they control to the command zone
    // Dearly Departed: [needs:other] graveyard static: your Humans enter with an additional +1/+1 counter
    // Fain, the Broker: [needs:cost] "Remove a counter from a creature you control" (Fain included; the cost piece only offers another creature)
    // Aerial Extortionist: [needs:zone-cast][needs:keyword-trigger] exile until its owner casts it; "enters or deals combat damage to a player"; another player casts from anywhere but hand
    // Gallifrey Council Chamber: [needs:other] mana only for Time Lord or Alien spells and abilities (two subtypes)
    // Yuna's Decision: [needs:branch][needs:choice] sacrifice a creature; if you do, draw, then put a creature and/or land card from hand onto the battlefield
    // O'aka, Traveling Merchant: [needs:cost] "Remove a counter from a nonland permanent you control" (the cost piece allows lands)
    // Professor Hojo: [needs:cost][needs:keyword-trigger] first activated ability targeting your creature costs {2} less; becomes-the-target-of-an-activated-ability trigger
    // Gogo, Mysterious Mime: [needs:other] Gogo and the copied creature each attack this turn if able (per creature)
    // Summon: Good King Mog XII: [needs:copy][needs:choice] token copy of a non-Saga token you control (chosen), per noncreature spell this turn
    // Eye of Nidhogg: [needs:other] Aura sets colour (black), creature type (Dragon only), base 4/2, and goads; returns to hand when put into a graveyard
    // Tempt with Vengeance: [needs:count][needs:multiplayer] X Elementals for each opponent who accepts (tempt_expand has no X count)
    // Parapet Thrasher: [needs:keyword-trigger][needs:choice] one or more Dragons deal combat damage to an opponent; a mode not chosen this turn
    // Primordial Mist: [needs:other][needs:zone-cast] manifest; exile a face-down permanent face up as a cost to play it this turn
    // Triskelavus: [needs:token=1/1 colorless Triskelavite artifact creature with flying and "Sacrifice this token: This token deals 1 damage to any target."]
    // Angelic Arbiter: [needs:other][needs:multiplayer] per opponent: cast a spell this turn -> can't attack; attacked this turn -> can't cast
    // Voice of All: [needs:other] protection from the colour chosen as it enters (itself, not an Aura's creature)
    // Thopter Foundry: [needs:cost][needs:token=1/1 blue Thopter artifact creature with flying] "Sacrifice a nontoken artifact" (base Thopter is colourless)
    // Lu Xun, Scholar General: [needs:other] horsemanship isn't a keyword
    // Druidic Satchel: [needs:branch] reveal the top card: creature -> Saproling, land -> onto the battlefield, else gain 2 life
    // Scrap Mastery: [needs:other][needs:multiplayer] each player exiles artifact cards from graveyard, sacrifices artifacts, returns the exiled ones
    // Stitcher Geralf: [needs:choice][needs:count] each player mills three; exile up to two creature cards milled; X/X Zombie of their total power
    // Round 2 parks:
    // Cloudshredder Sliver: [needs:other] a self-inclusive "Sliver creatures you control" scope (kept from lane RB)
    // Rukarumel, Biologist: [needs:choice][needs:other] chosen type added to Slivers, nontoken creatures, spells and cards everywhere
    // Risen Reef: [needs:branch] look at the top card: a land may go onto the battlefield tapped, else into your hand
    // Harper Recruiter: [needs:choice] reveal any of a Cleric, Rogue, Warrior and/or Wizard from the top four; rest to the bottom in a random order
    // Kirri, Talented Sprout: [needs:other] other Plants and Treefolk lord (two subtypes); a Plant, Treefolk or land card target
    // Feline Sovereign: [needs:other][needs:keyword-trigger] protection from Dogs; one or more Cats deal combat damage, an artifact/enchantment "that player" controls
    // Sphinx of the Second Sun: [needs:other] an additional beginning phase after your postcombat main phase
    // Wandering Fumarole: [needs:other] land becomes a creature with "{0}: switch power and toughness"
    // Phabine, Boss's Confidant: [needs:count][needs:multiplayer] parley: each player reveals; Citizens per land, pump per nonland
    // Keeper of Fables: [needs:keyword-trigger] one or more non-Human creatures you control deal combat damage to a player
    // Twinning Staff: [needs:copy] copy-a-spell replacement (one more copy)
    // Zaxara, the Exemplary: [needs:count] a 0/0 Hydra with X +1/+1 counters, X the cast spell's X
    // Garna, the Bloodflame: [needs:other] return all creature cards put into your graveyard this turn; other creatures you control have haste
    // Titan Hunter: [needs:branch] each end step, if no creatures died this turn (no negated trigger condition), damage to that player
    // Nahiri, the Harbinger: [needs:other] -8 search: it gains haste and returns to hand at the next end step; "tapped artifact or tapped creature" target
    // General's Enforcer: [needs:other] legendary Humans you control have indestructible; token only if the exiled card was a creature card
    // Riders of Gavony: [needs:choice][needs:other] Humans have protection from creatures of a chosen type
    // Slippery Bogbonder: [needs:counters][needs:choice] hexproof counter; move any number of counters from among your creatures
    // Ajani Unyielding: [needs:other] +2 reveal three, nonland permanent cards to hand, rest on the bottom in any order; -9 loyalty counters on other planeswalkers
    // Hostile Desert: [needs:cost] exile a land card from your graveyard as a cost (kept)
    // Descend upon the Sinful: [needs:branch] delirium checked as the spell resolves (no delirium condition for effects)
    // Struggle // Survive: [needs:other] Survive: each player shuffles their graveyard into their library
    // Price of Fame: [needs:cost] costs {2} less if it targets a legendary creature
    // Oona, Queen of the Fae: [needs:choice][needs:count] choose a colour; tokens per exiled card of that colour
    // Replicating Ring: [needs:counters][needs:token=Replicated Ring, colorless snow artifact with "{T}: Add one mana of any color."] night counters
    // Audacious Reshapers: [needs:count] reveal until an artifact; damage equal to cards revealed; rest on the bottom in a random order
    // Scrap Trawler: [needs:keyword-trigger] another artifact you control to a graveyard; target with lesser mana value
    // Elementalist's Palette: [needs:other] mana spendable only on costs that contain {X}
    // Apex of Power: [needs:zone-cast] cast spells from among the exiled cards; ten mana if cast from hand
    // Sly Instigator: [needs:multiplayer] can't be blocked and goaded until your next turn
    // Inspiring Refrain: [needs:zone-cast] exile itself with three time counters as it resolves; suspend 3
    // Surge to Victory: [needs:copy][needs:zone-cast] copy the exiled card on each combat-damage hit, cast free
    // Fractal Harness: [needs:other] create a Fractal with X counters and attach this Equipment to it; double counters on attack
    // Guardian Augmenter: [needs:other] commander creatures you control scope; commanders hexproof
    // Esix, Fractal Bloom: [needs:copy][needs:choice] replace the first token creation each turn with copies of a chosen creature
    // Deekah, Fractal Theorist: [needs:count] a Fractal with counters equal to the cast or copied spell's mana value
    // Keen Duelist: [needs:multiplayer][needs:count] you and the target opponent each reveal and lose life by the other's card
    // Combat Calligrapher: [needs:multiplayer] Inklings can't attack you; tapped attacking Inkling for the attacking player
    // Nils, Discipline Enforcer: [needs:multiplayer][needs:cost] per-player up-to-one targets; attack tax per counter
    // Felisa, Fang of Silverquill: [needs:counters] X Inklings, X the counters the dying creature had
    // Gyome, Master Chef: [needs:count] nontoken creatures that entered under your control this turn (the count piece includes tokens)
    // Mortality Spear: [needs:cost] costs {2} less if you gained life this turn
    // Blight Mound: [needs:other] attacking-Pests scope (kept)
    // Marshland Bloodcaster: [needs:cost] pay life instead of the next spell's mana cost (kept)
    // Clay Golem: [needs:random] monstrosity X from a d8 roll as a cost
    // Ebony Fly: [needs:branch] you may have the source become an X/X Insect artifact creature with flying, X the roll (kept)
    // Sword of Hours: [needs:keyword-trigger] equipped creature deals combat damage (to anything), with the amount (kept)
    // Verdant Embrace: [needs:other] an Aura-granted triggered ability (kept)
    // Indomitable Might: [needs:other] assign combat damage as though it weren't blocked, granted by an Aura (kept)
    // Component Pouch: [needs:random][needs:counters] d20 component counters; two mana of different colours
    // Skyline Despot: [needs:branch] intervening "if you're the monarch" upkeep trigger (only a resolution check exists)
    // Extract Brain: [needs:choice][needs:zone-cast] the opponent chooses X cards from hand; cast one free
    // Spark Reaper: [needs:cost] "Sacrifice a creature or planeswalker" (kept)
    // Bygone Bishop: [needs:keyword-trigger] you cast a creature spell with mana value 3 or less
    // Occult Epiphany: [needs:count] Spirits per card type among the cards discarded
    // Disorder in the Court: [needs:other] exile X targets, return them tapped at the next end step
    // Round 3 parks:
    // Broadside Bombardiers: [needs:keyword-trigger][needs:cost] boast; sacrifice another creature or artifact, damage 2 plus its mana value
    // Thieving Skydiver: [needs:cost] kicker {X} (X can't be 0); artifact with mana value X or less; attach if Equipment
    // Quandrix Command: [needs:other] "target player shuffles up to three target cards from their graveyard" mode (kept)
    // Progenitor's Icon: [needs:choice][needs:zone-cast] chosen type; next spell of that type has flash
    // Vizier of Many Faces: [needs:copy] embalm token copy that's white, a Zombie, no mana cost
    // Perpetual Timepiece: [needs:other] shuffle any number of target cards from your graveyard into your library
    // Conversion Apparatus: [needs:counters] energy-paid mana in any combination of colors (kept)
    // Mutated Cultist: [needs:counters][needs:cost] remove all counters from a permanent or opponent; next spell costs less per counter
    // Selective Obliteration: [needs:choice][needs:multiplayer] each player chooses a color
    // Eldrazi Confluence: [needs:choice] choose three, the same mode more than once
    // Eldritch Immunity: [needs:other] protection from each color for one target; overload (kept)
    // Azlask, the Swelling Scourge: [needs:keyword-trigger][needs:other] another colorless creature dies; annihilator grant
    // Exterminator Magmarch: [needs:copy][needs:multiplayer] copy for another opponent's permanent
    // Garruk, Apex Predator: [needs:other] -8 emblem on target opponent (kept)
    // Infested Thrinax: [needs:other] delayed until-end-of-turn trigger: Saprolings per the dying creature's power
    // Pyrogoyf: [needs:keyword-trigger] this or another Lhurgoyf enters: that creature deals damage equal to its power (kept)
    // Altar of the Goyf: [needs:keyword-trigger] a creature you control attacks alone (kept)
    // Mana Reflection: [needs:other] mana doubling (kept)
    // Restless Spire: [needs:other] land becomes a creature with first strike during your turn; attack trigger (kept)
    // Ambassador K'Ehleyr: [needs:count][needs:multiplayer] parley: counters per nonland card revealed
    // Seven of Nine, Tertiary Adjunct: [needs:branch][needs:counters] reflexive on a nonland discard; charge counters on up to one artifact
    // Merciful Mandate: [needs:other] end the combat phase
    // Tip the Scales: [needs:count] reflexive -X/-X, X the sacrificed creature's toughness, for all creatures
    // Behind the Scenes: [needs:other] skulk isn't a keyword
    // Wingmantle Chaplain: [needs:keyword-trigger] another creature with defender you control enters (kept)
    // Rampart Architect: [needs:token=1/3 white Wall creature with defender][needs:keyword-trigger] a creature with defender you control dies
    // Betor, Ancestor's Voice: [needs:count] counters equal to life gained this turn; reanimate up to mana value of life lost
    // Colfenor's Urn: [needs:other] exiled-with-this tracking; return them when sacrificed
    // Reunion of the House: [needs:other] any number of targets with total power 10 or less
    // Wakestone Gargoyle: [needs:other] creatures with defender attack as though they didn't have it (kept)
    // Towering Titan: [needs:count] enters with counters equal to other creatures' total toughness; sacrifice a creature with defender cost
    // Tempest Technique: [needs:copy] storm on an Aura
    // Velomachus Lorehold: [needs:zone-cast] cast from the top seven free
    // Baral and Kari Zev: [needs:zone-cast][needs:token=First Mate Ragavan, legendary 2/1 red Monkey Pirate] free cast of lesser mana value sharing a type
    // Transcendent Dragon: [needs:zone-cast] counter, exile, then may cast it free
    // Aligned Heart: [needs:counters] rally counters; Monks per counter
    // Voracious Bibliophile: [needs:count] draw per target of the cast spell
    // Adaptive Training Post: [needs:copy][needs:counters] delayed copy of the next instant or sorcery
    // Ironwill Forger: [needs:keyword-trigger][needs:multiplayer] lieutenant granting myriad
    // Infantry Shield: [needs:other] equipment grants mobilize X, X its power
    // Eliminate the Competition: [needs:cost] sacrifice X creatures as a cost (kept)
    // Welcome the Dead: [needs:count] cards put into your graveyard from hand or library this turn
    // Afterlife from the Loam: [needs:multiplayer][needs:other] per-player graveyard targets; they're Zombies in addition
    // Will of the Sultai: [needs:branch] both modes if you control a commander as you cast it
    // Teval's Judgment: [needs:choice] a mode not chosen this turn
    // Diviner of Mist: [needs:zone-cast] cast from graveyard free, exile instead
    // Lord of the Forsaken: [needs:other] mana spendable only on spells cast from a graveyard
    // Necropolis Fiend: [needs:cost] exile X cards from your graveyard as a cost
    // Stormbreath Dragon: [needs:other] fixed monstrosity N (only Monstrosity X exists) (kept)
    // Glorybringer: [needs:keyword-trigger] exert as it attacks (kept)
    // Hammerhead Tyrant: [needs:count] target with mana value at most the cast spell's
    // Will of the Temur: [needs:branch][needs:copy] both modes with a commander; copy except a 4/4 Dragon
    // Demolisher Spawn: [needs:branch] delirium attack trigger condition
    // Obsessive Skinner: [needs:branch] delirium condition on an opponent's-upkeep trigger
    // Skola Grovedancer: [needs:keyword-trigger] a per-card land-to-graveyard trigger (kept)
    // Polluted Cistern // Dim Oubliette: [needs:other] Room doors
    // Séance Board: [needs:counters][needs:other] soul counters; X mana for instant, sorcery, Demon and Spirit spells
    // Round 4 parks:
    // Happily Ever After: [needs:count] five colors among permanents, six card types among permanents and graveyard, life at least starting
    // Liliana's Contract: [needs:count] four or more Demons with different names (no name-count condition)
    // Biovisionary: [needs:count] four or more creatures named Biovisionary (the same-name filter works only on targets)
    // The Eternal Wanderer: [needs:choice][needs:multiplayer] one creature per player chosen to keep; one attacker limit; exile until that player's next end step
    // Tazri, Beacon of Unity: [needs:cost][needs:choice] party discount; reveal up to two of five types from six
    // Shields of Velis Vel: [needs:other] gain all creature types until end of turn
    // Arcane Adaptation: [needs:choice][needs:other] chosen type added to creatures everywhere (kept)
    // Amoeboid Changeling: [needs:other] gain or lose all creature types until end of turn
    // Fire-Belly Changeling: [needs:other] "activate no more than twice each turn"
    // The Bears of Littjara: [needs:other] base power and toughness 4/4 on any number of targets; damage from each power-4 creature
    // Kinsbaile Cavalier: [needs:other] a self-inclusive "Knight creatures you control" scope (kept)
    // Unsettled Mariner: [needs:keyword-trigger] you or your permanent targeted by an opponent: counter unless they pay {1}
    // Shaile, Dean of Radiance: [needs:count] creatures that entered under your control this turn (entered-this-turn ignores who controlled them)
    // Dennick, Pious Apprentice: [needs:other][needs:zone-cast] cards in graveyards can't be targeted; disturb
    // Jace, Vryn's Prodigy: [needs:other] exile and return transformed
    // Dowsing Dagger: [needs:other][needs:token=0/2 green Plant creature with defender] transform; target opponent creates the tokens
    // Valki, God of Lies: [needs:choice][needs:multiplayer] exile a creature card from each opponent's hand; become a copy of one
    // Azor's Gateway: [needs:count] five different mana values exiled with it; transform
    // Kolvori, God of Kinship: [needs:count][needs:choice] three or more legendary creatures; reveal a legendary creature from six
    // Arlinn, the Pack's Hope: [needs:other] daybound; flash and extra counters until your next turn
    // Garruk Relentless: [needs:other] transforms at two or fewer loyalty; fight-like damage back
    // Hadana's Climb: [needs:other] transform
    // Frenetic Sliver: [needs:random] all Slivers have a coin-flip ability (kept)
    // Goblin Kaboomist: [needs:random][needs:token=Land Mine, colorless artifact with "{R}, Sacrifice this token: 2 damage to target attacking creature without flying."]
    // Kitt Kanto, Mayhem Diva: [needs:cost][needs:multiplayer] optional tap-two payment on another player's combat trigger, reflexive; goad
    // Pack Leader: [needs:other] prevent combat damage to Dogs you control this turn
    // Lion Sash: [needs:other] reconfigure; +1/+1 per counter on the Equipment
    // Decoy Gambit: [needs:multiplayer][needs:choice] per-opponent targets; return unless its controller has you draw
    // Nascent Metamorph: [needs:copy] becomes a copy of a revealed card until end of turn
    // Ravenous Gigantotherium: [needs:other] devour 3; divided damage among X targets that each bite back
    // Cavern Whisperer: [needs:other] mutate
    // Sawtusk Demolisher: [needs:other] mutate
    // Auspicious Starrix: [needs:other] mutate
    // Mindleecher: [needs:other][needs:zone-cast] mutate; play exiled opponents' cards
    // Sanctuary Blade: [needs:choice] protection from a colour chosen as it becomes attached
    // Kelsien, the Plague: [needs:keyword-trigger] delayed "when that creature dies this turn"; experience scale
    // Majestic Myriarch: [needs:other] gains each keyword a creature you control has, at each combat
    // Soulflayer: [needs:other] keywords from creature cards exiled with delve
    // Nikara, Lair Scavenger: [needs:keyword-trigger] another creature with counters leaves the battlefield
    // Netherborn Altar: [needs:choice] with two commanders in the command zone the engine would pick (Command Beacon's piece)
    // Astral Drift: [needs:keyword-trigger] whenever you cycle another card, exile until the next end step
    // Chandra, Flamecaller: [needs:other] 0: discard your hand, then draw that many plus one; tokens exiled at the next end step
    // Crystalline Resonance: [needs:copy] becomes a copy until your next turn on cycling
    // Cryptic Trilobite: [needs:other] mana spendable only to activate abilities
    // Savai Thundermane: [needs:branch] whenever you cycle, may pay {2}; reflexive damage and life
    // Hour of Revelation: [needs:cost] costs {3} less with ten or more nonland permanents
    // Notorious Throng: [needs:cost][needs:count] prowl; X damage dealt to opponents this turn; extra turn
    // Soaring Thought-Thief: [needs:count][needs:keyword-trigger] an opponent with eight cards in graveyard; one or more Rogues attack
    // Tiana, Ship's Caretaker: [needs:keyword-trigger] Aura or Equipment to a graveyard; return at the next end step
    // Trench Behemoth: [needs:cost][needs:multiplayer] return a land as a cost; target attacks during its controller's next combat
    // Tromokratis: [needs:other] hexproof unless attacking or blocking; can't be blocked unless all creatures block it
    // Stumpsquall Hydra: [needs:choice] distribute X counters among it and any number of commanders
    // Stormtide Leviathan: [needs:other] all lands are Islands; creatures without flying or islandwalk can't attack
    // Shipbreaker Kraken: [needs:other] fixed monstrosity 4; doesn't untap while you control it
    // Miara, Thorn of the Glade: [needs:cost] may pay {1} and 1 life on another Elf dying
    // Round 5 parks:
    // Leonardo, the Balance: [needs:keyword-trigger] a token you control enters, once each turn, optional
    // Shellshock: [needs:multiplayer][needs:count] per-opponent targets; Mutagens per creature dealt damage
    // Donatello, the Brains: [needs:other] token replacement adding a Mutagen
    // High Score: [needs:branch] draw if you control a creature with the greatest power on the battlefield
    // Conspiracy Theorist: [needs:zone-cast][needs:cost] pay {1} and discard; exile a discarded nonland card and cast it this turn
    // Lorehold Archivist: [needs:other] prepared
    // Balefire Liege: [needs:other] "other red/white creatures you control" lords (no other-by-colour scope)
    // Leitmotif Composer: [needs:copy][needs:other] token copy of itself; creatures named Leitmotif Composer unblockable
    // Furygale Flocking: [needs:multiplayer][needs:token=3/3 blue and red Elemental creature with flying] tokens per opponent that attack that opponent
    // Yavimaya Bloomsage: [needs:other] prepared
    // Open the Way: [needs:count] X capped by players; reveal until X lands
    // Primo, the Unbounded: [needs:keyword-trigger][needs:count] base-power-0 creatures deal combat damage; Fractal with that much
    // Troyan, Gutsy Explorer: [needs:other] mana only for mana value 5+ or {X} spells
    // Zimone, All-Questioning: [needs:count][needs:token=Primo, the Indivisible, legendary 0/0 green and blue Fractal] prime number of lands
    // Unbound Flourishing: [needs:copy] double X; copy X spells and abilities
    // Killian, Ink Duelist: [needs:cost] spells that target a creature cost {2} less
    // Pearl-Ear, Imperial Advisor: [needs:cost][needs:keyword-trigger] affinity for Auras on enchantment spells; Aura targeting a modified permanent
    // Eriette of the Charmed Apple: [needs:multiplayer] creatures enchanted by your Auras can't attack you
    // Hateful Eidolon: [needs:count] cards per Aura you controlled attached to the dying creature
    // Changing Loyalty: [needs:copy] replicate an Aura; return the dead creature under your control
    // Screams from Within: [needs:zone-cast] return this Aura from the graveyard when the enchanted creature dies
    // Feral Appetite: [needs:other] attacking-Pests scope (kept)
    // Ominous Harvest: [needs:copy] gravestorm
    // Merchant of Venom: [needs:keyword-trigger] whenever a player sacrifices a permanent
    // Ribtruss Roaster: [needs:other] devour
    // Eccentric Pestfinder: [needs:other] prepared
    // Pest Rescuer: [needs:branch] intervening "if you don't control a Pest creature token" each upkeep
    // Witherbloom Command: [needs:choice] choose two; "return a land card from your graveyard" (untargeted pick)
    // Captain Marvel, Apex Avenger: [needs:counters] same number and kind of counters
    // Hercules, Olympian Hero: [needs:keyword-trigger] dealt damage for the first time each turn
    // Photon, Mighty Marvel: [needs:other] mana that doesn't empty until end of turn
    // Jocasta, Automaton Avenger: [needs:keyword-trigger][needs:zone-cast] your commander deals combat damage; return from graveyard attacking
    // Avengers Quinjet: [needs:choice] modal enters-or-attacks trigger; put a Hero from hand
    // Mister Fantastic: [needs:copy] copy target triggered ability twice
    // Ultimate Nullification: [needs:cost] sacrifice a legendary creature as an additional cost; exile all graveyards
    // Human Torch: [needs:keyword-trigger] delayed combat damage to an opponent copied to each other opponent
    // Annie Joins Up: [needs:other] legendary-creature trigger doubler
    // Power Pack: [needs:random][needs:zone-cast] random graveyard card cast free next upkeep
    // The Thing: [needs:counters] double each kind of counter on any number of targets (reflexive)
    // Galactus, Devourer of Worlds: [needs:multiplayer] attacks an opponent with the most life each combat
    // Dora Milaje Elite: [needs:token=Vibranium, colorless artifact with indestructible and "{T}: Add {C}. This mana can't be spent to cast a nonartifact spell."]
    // Panther Habit: [needs:other] prevent damage to the equipped creature and put that many counters
    // Wakanda Forever!: [needs:choice] a permanent onto the battlefield with an indestructible counter, one to hand, rest to graveyard
    // King Solomon's Frogs: [needs:multiplayer] per-opponent targets; each controller draws
    // Stilt-Man, Towering Terror: [needs:keyword-trigger] one or more Villains deal combat damage
    // Extract Power: [needs:zone-cast] play each player's top card free
    // Doom's Time Platform: [needs:zone-cast] give suspend to a graveyard card
    // Loki's Scepter: [needs:other] threaten that also adds the Villain type
    // Molecule Man: [needs:zone-cast] miracle {0}
    // Kang Prime: [needs:zone-cast] give suspend to an exiled card
    // Batroc the Leaper: [needs:count] damage to each of up to X targets, X times kicked
    // Darksteel Angel: [needs:other] you can't lose and opponents can't win; no -1/-1 counters on your creatures
    // Mass Polymorph: [needs:count] reveal until that many creature cards
    // Tamiyo, Upriser Crowned: [needs:keyword-trigger][needs:counters] creatures deal combat damage to you while you're the monarch; stun counters
    // Dack Fayden, Helping Hand: [needs:multiplayer][needs:choice] creatures per opponent, each given to a different opponent
    // Proteus Staff: [needs:other] its controller reveals until a creature; rest on the bottom in any order
    // Omnath, Locus of the Void: [needs:other] unspent mana scale and conversion
    let missing: Vec<&&str> = bolt_cards::scripts::W5_PF_SCRIPTED
        .iter()
        .filter(|n| !set("CMD").unwrap().supported[cid(n)])
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

// 4 seats: each opponent takes damage equal to the lands THEY control (seat 2 has three more).
#[test]
fn treacherous_terrain_hits_each_opponent_by_their_lands() {
    let mut g = multi(4);
    for _ in 0..3 {
        put(&mut g, 2, "Mountain");
    }
    let want: Vec<i32> = (0..4)
        .map(|p| if p == 0 { 40 } else { 40 - lands(&g, p) })
        .collect();
    assert_eq!(lands(&g, 2), lands(&g, 1) + 3);
    let c = hand(&mut g, 0, "Treacherous Terrain");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), want);
}

#[test]
fn treacherous_terrain_landcycles() {
    let mut g = game2();
    let forest = g.add_card(0, cid("Forest"), Zone::Library);
    let c = hand(&mut g, 0, "Treacherous Terrain");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| format!("{a:?}").contains(&format!("{}", forest.0)))
            .unwrap_or(l[0])
    });
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert_eq!(zone(&g, forest), Zone::Hand);
}

// Undaunted at 4 seats: {5}{B} less {3} = {2}{B}, paid with three lands.
#[test]
fn curtains_call_destroys_two_different_creatures_and_costs_less_per_opponent() {
    let mut g = bare(4, &["Swamp", "Swamp", "Swamp"]);
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 3, "Grizzly Bears");
    let c = hand(&mut g, 0, "Curtains' Call");
    assert!(
        g.legal_actions().contains(&Action::Cast(c)),
        "{:?}",
        g.legal_actions()
    );
    act(&mut g, Action::Cast(c));
    assert!(object_targets(&g).contains(&a));
    act(&mut g, Action::Target(Target::Object(a)));
    assert!(
        !object_targets(&g).contains(&a),
        "the second target is another creature"
    );
    act(&mut g, Action::Target(Target::Object(b)));
    settle(&mut g);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Graveyard, Zone::Graveyard));
}

#[test]
fn curtains_call_needs_two_creatures() {
    let mut g = game2();
    put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Curtains' Call");
    assert!(!g.legal_actions().contains(&Action::Cast(c)));
}

// 4 seats: extort drains every opponent (you gain 3); two nontoken creatures die: lose 2, two Treasures.
#[test]
fn life_insurance_extorts_and_pays_out_on_nontoken_deaths() {
    let mut g = multi(4);
    put(&mut g, 0, "Life Insurance");
    let a = put(&mut g, 2, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Curtains' Call");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(a)));
    act(&mut g, Action::Target(Target::Object(b)));
    run(&mut g, yes_or_first);
    assert_eq!(life(&g), vec![40 + 3 - 2, 39, 39, 39]);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
}

#[test]
fn life_insurance_ignores_tokens_and_extort_is_optional() {
    let mut g = game2();
    put(&mut g, 0, "Life Insurance");
    let h = hand(&mut g, 0, "Hunting Triad");
    cast_with(&mut g, h, no_or_first);
    assert_eq!(life(&g), vec![40, 40], "extort declined");
    let elves = tokens(&g, 0, "Elf Warrior");
    assert_eq!(elves.len(), 3);
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(elves[0]))) {
            Action::Target(Target::Object(elves[0]))
        } else {
            no_or_first(g)
        }
    });
    assert!(tokens(&g, 0, "Elf Warrior").len() == 2);
    assert_eq!(life(&g), vec![40, 40], "a token died: nothing");
    assert!(tokens(&g, 0, "Treasure").is_empty());
}

#[test]
fn selesnya_evangel_taps_a_creature_the_player_names() {
    let mut g = game2();
    let e = put(&mut g, 0, "Selesnya Evangel");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let elves = put(&mut g, 0, "Llanowar Elves");
    let l = g.legal_actions();
    assert!(l.contains(&Action::ActivateWith(e, 0, bears)));
    assert!(l.contains(&Action::ActivateWith(e, 0, elves)));
    assert!(!l.contains(&Action::ActivateWith(e, 0, e)), "not itself");
    act(&mut g, Action::ActivateWith(e, 0, elves));
    settle(&mut g);
    assert!(g.obj(e).tapped && g.obj(elves).tapped && !g.obj(bears).tapped);
    let saps = tokens(&g, 0, "Saproling");
    assert_eq!(saps.len(), 1);
    assert_eq!(g.colors_of(saps[0]), [false, false, false, false, true]);
    assert_eq!((g.power(saps[0]), g.toughness(saps[0])), (1, 1));
}

#[test]
fn deathbringer_regent_wipes_with_five_others_when_cast() {
    let mut g = game2();
    let others: Vec<ObjId> = (0..5).map(|i| put(&mut g, i % 2, "Grizzly Bears")).collect();
    let r = hand(&mut g, 0, "Deathbringer Regent");
    cast_with(&mut g, r, first);
    assert!(others.iter().all(|&x| zone(&g, x) == Zone::Graveyard));
    assert_eq!(zone(&g, r), Zone::Battlefield);
}

#[test]
fn deathbringer_regent_needs_five_others() {
    let mut g = game2();
    let others: Vec<ObjId> = (0..4).map(|i| put(&mut g, i % 2, "Grizzly Bears")).collect();
    let r = hand(&mut g, 0, "Deathbringer Regent");
    cast_with(&mut g, r, first);
    assert!(
        others.iter().all(|&x| zone(&g, x) == Zone::Battlefield),
        "only four others"
    );
}

#[test]
fn deadwood_treefolk_returns_another_creature_card_on_entering_and_leaving() {
    let mut g = game2();
    let b1 = graveyard(&mut g, 0, "Grizzly Bears");
    let t = hand(&mut g, 0, "Deadwood Treefolk");
    cast_with(&mut g, t, pick(vec![Target::Object(b1)]));
    assert_eq!(zone(&g, b1), Zone::Hand);
    assert_eq!(g.obj(t).time_counters, 3);
    let b2 = graveyard(&mut g, 0, "Llanowar Elves");
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(Target::Object(t)));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered = object_targets(g);
        }
        pick(vec![Target::Object(b2)])(g)
    });
    assert_eq!(zone(&g, t), Zone::Graveyard);
    assert!(!offered.contains(&t), "another: not the Treefolk itself");
    assert_eq!(zone(&g, b2), Zone::Hand);
}

// 4 seats: chapter III's reflexive damage hits every opponent for the discarded card's mana value.
#[test]
fn summon_kujata_chapters() {
    let mut g = multi(4);
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 2, "Grizzly Bears");
    let k = hand(&mut g, 0, "Summon: Kujata");
    act(&mut g, Action::Cast(k));
    run(&mut g, pick(vec![Target::Object(a), Target::Object(b)]));
    assert_eq!(
        (zone(&g, a), zone(&g, b)),
        (Zone::Graveyard, Zone::Graveyard),
        "I: 3 to each of two"
    );
    assert!(g.keywords(k).has(Keywords::HASTE) && g.keywords(k).has(Keywords::TRAMPLE));
    // II on seat 0's next turn (turn 7): up to three can't block.
    let c = put(&mut g, 3, "Grizzly Bears");
    advance(&mut g, |g| {
        g.turn == 7 && matches!(g.pending, Pending::ChooseTarget(_))
    });
    run(&mut g, pick(vec![Target::Object(c)]));
    assert!(g.keywords(c).has(Keywords::CANT_BLOCK));
    // III on turn 11: discard Curtains' Call (mana value 6), then draw two.
    advance(&mut g, |g| g.turn == 11 && !g.items.is_empty());
    let cc = hand(&mut g, 0, "Curtains' Call");
    advance(&mut g, |g| matches!(g.decision, Some(Decision::Discard { .. })));
    let before = g.players[0].hand.len();
    let start = life(&g);
    act(&mut g, Action::Discard(cc));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), before + 1);
    assert_eq!(life(&g), vec![start[0], start[1] - 6, start[2] - 6, start[3] - 6]);
}

#[test]
fn hunting_triad_makes_three_green_elf_warriors_or_reinforces() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Hunting Triad");
    cast_with(&mut g, h, first);
    let elves = tokens(&g, 0, "Elf Warrior");
    assert_eq!(elves.len(), 3);
    assert!(elves
        .iter()
        .all(|&x| g.colors_of(x) == [false, false, false, false, true]));
    assert!(elves.iter().all(|&x| (g.power(x), g.toughness(x)) == (1, 1)));
    let bears = put(&mut g, 1, "Grizzly Bears");
    let h2 = hand(&mut g, 0, "Hunting Triad");
    act(&mut g, Action::Activate(h2, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(zone(&g, h2), Zone::Graveyard);
    assert_eq!((g.power(bears), g.toughness(bears)), (5, 5));
}

// ---- Round 2 ----

/// Answers each decision with `want` when offered (targets, picks, taps), else the first action.
fn prefer(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| {
                want.iter()
                    .any(|&x| format!("{a:?}").contains(&format!("ObjId({})", x.0)))
            })
            .unwrap_or(l[0])
    }
}

#[test]
fn nullmage_shepherd_taps_four_creatures_the_player_names() {
    let mut g = game2();
    let sh = put(&mut g, 0, "Nullmage Shepherd");
    let bears: Vec<ObjId> = (0..2).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let ench = put(&mut g, 1, "Life Insurance");
    assert!(
        !g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::ActivateWith(x, 0, _) if *x == sh)),
        "three creatures"
    );
    let elves = put(&mut g, 0, "Llanowar Elves");
    let spare = put(&mut g, 0, "Grizzly Bears");
    assert!(
        g.legal_actions().contains(&Action::ActivateWith(sh, 0, sh)),
        "itself counts"
    );
    act(&mut g, Action::ActivateWith(sh, 0, sh));
    run(&mut g, prefer(vec![bears[0], bears[1], elves, ench]));
    assert_eq!(zone(&g, ench), Zone::Graveyard);
    assert!([sh, bears[0], bears[1], elves].iter().all(|&x| g.obj(x).tapped));
    assert!(!g.obj(spare).tapped, "the player chose which four");
}

#[test]
fn gravespawn_sovereign_taps_five_zombies_and_reanimates_from_any_graveyard() {
    let mut g = game2();
    let gs = put(&mut g, 0, "Gravespawn Sovereign");
    let z: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Spark Reaper")).collect();
    put(&mut g, 0, "Grizzly Bears");
    let bears = graveyard(&mut g, 1, "Grizzly Bears");
    assert!(
        !g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::ActivateWith(x, 0, _) if *x == gs)),
        "four Zombies"
    );
    let z4 = put(&mut g, 0, "Spark Reaper");
    act(&mut g, Action::ActivateWith(gs, 0, z[0]));
    run(&mut g, prefer(vec![gs, z[1], z[2], z4, bears]));
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(g.obj(bears).controller, 0);
    assert!(g.obj(gs).tapped && g.obj(z4).tapped);
}

#[test]
fn sapseep_forest_needs_two_green_permanents() {
    let mut g = game_with(2, 0);
    let f = put(&mut g, 0, "Sapseep Forest");
    put(&mut g, 0, "Forest");
    put(&mut g, 0, "Grizzly Bears");
    assert!(
        !g.legal_actions().contains(&Action::Activate(f, 0)),
        "one green permanent"
    );
    put(&mut g, 0, "Llanowar Elves");
    assert!(g.legal_actions().contains(&Action::Activate(f, 0)));
    act(&mut g, Action::Activate(f, 0));
    settle(&mut g);
    assert_eq!(life(&g)[0], 41);
    assert!(g.obj(f).tapped);
}

#[test]
fn planar_outburst_destroys_nonland_creatures_and_awakens_after() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Planar Outburst");
    cast_with(&mut g, c, first);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Graveyard, Zone::Graveyard));
    let mut g = game2();
    let b2 = put(&mut g, 1, "Grizzly Bears");
    let land = put(&mut g, 0, "Wastes");
    let c2 = hand(&mut g, 0, "Planar Outburst");
    act(&mut g, Action::CastKicked(c2));
    run(&mut g, pick(vec![Target::Object(land)]));
    assert_eq!(zone(&g, b2), Zone::Graveyard);
    assert_eq!(
        zone(&g, land),
        Zone::Battlefield,
        "awakened after the destruction"
    );
    assert!(g.types_of(land).creature);
    assert_eq!((g.power(land), g.toughness(land)), (4, 4));
}

// ---- Round 3 ----

// 4 seats: every opponent loses 1; gated on two black permanents.
#[test]
fn leechridden_swamp_drains_each_opponent_with_two_black_permanents() {
    let mut g = game_with(4, 0);
    let f = put(&mut g, 0, "Leechridden Swamp");
    put(&mut g, 0, "Swamp");
    put(&mut g, 0, "Cryptbreaker");
    assert!(
        !g.legal_actions().contains(&Action::Activate(f, 0)),
        "one black permanent"
    );
    put(&mut g, 0, "Cryptbreaker");
    act(&mut g, Action::Activate(f, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
}

#[test]
fn cryptbreaker_discards_for_a_zombie_and_taps_three_zombies_to_draw() {
    let mut g = game2();
    let c = put(&mut g, 0, "Cryptbreaker");
    let card = hand(&mut g, 0, "Murder");
    act(&mut g, Action::ActivateWith(c, 0, card));
    settle(&mut g);
    assert_eq!(zone(&g, card), Zone::Graveyard);
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 1);
    assert_eq!(g.colors_of(z[0]), [false, false, true, false, false]);
    // Tapped Cryptbreaker and one Zombie: only two untapped Zombies.
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::ActivateWith(x, 1, _) if *x == c)));
    let c2 = put(&mut g, 0, "Cryptbreaker");
    let c3 = put(&mut g, 0, "Gravespawn Sovereign");
    let hand0 = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(c2, 1, z[0]));
    run(&mut g, prefer(vec![c2, c3]));
    assert_eq!(g.players[0].hand.len(), hand0 + 1);
    assert_eq!(life(&g)[0], 39);
    assert!(g.obj(c2).tapped && g.obj(c3).tapped && g.obj(z[0]).tapped);
}

// 4 seats: the non-adjacent opponent casts a noncreature spell; only they take the damage.
#[test]
fn gleeful_arsonist_hits_the_caster() {
    let mut g = multi(4);
    put(&mut g, 0, "Gleeful Arsonist");
    turn_of(&mut g, 5, 2);
    let w = hand(&mut g, 2, "Murder");
    let bears = put(&mut g, 1, "Grizzly Bears");
    cast_with(&mut g, w, pick(vec![Target::Object(bears)]));
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
}

// ---- Round 4 ----

#[test]
fn mothdust_changeling_may_tap_itself_for_flying() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mothdust Changeling");
    assert!(g.legal_actions().contains(&Action::ActivateWith(m, 0, m)));
    act(&mut g, Action::ActivateWith(m, 0, m));
    settle(&mut g);
    assert!(g.obj(m).tapped && g.keywords(m).has(Keywords::FLYING));
    assert!(
        g.has_subtype(m, "Elf") && g.has_subtype(m, "Dragon"),
        "changeling"
    );
}

#[test]
fn helix_pinnacle_wins_at_one_hundred_tower_counters() {
    let mut g = game2();
    let h = put(&mut g, 0, "Helix Pinnacle");
    g.objects[h.0 as usize].kind_counters = 90;
    act(
        &mut g,
        Action::ActivateX {
            id: h,
            n: 0,
            victim: None,
            x: 9,
        },
    );
    settle(&mut g);
    assert_eq!(g.obj(h).kind_counters, 99);
    turn_of(&mut g, 5, 0);
    assert!(!g.is_over(), "99 counters");
    act(
        &mut g,
        Action::ActivateX {
            id: h,
            n: 0,
            victim: None,
            x: 1,
        },
    );
    settle(&mut g);
    advance(&mut g, |g| g.is_over() || g.turn > 7);
    assert!(g.players[1].lost, "won on the next upkeep");
}

// The counter makes the 9/9 a 10/10 before the life check.
#[test]
fn mayaels_aria_checks_each_power_in_turn() {
    let mut g = game2();
    put(&mut g, 0, "Mayael's Aria");
    let s = put(&mut g, 0, "Shivan Dragon");
    g.objects[s.0 as usize].counters = 4;
    let b = put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| g.turn == 5 && g.step == Step::Draw);
    assert_eq!(g.obj(b).counters, 1);
    assert_eq!((g.power(s), life(&g)[0]), (10, 50));
    assert!(!g.is_over());
    g.objects[s.0 as usize].counters = 14;
    advance(&mut g, |g| g.is_over() || g.turn > 7);
    assert!(g.players[1].lost, "a 20-power creature after the counter");
}

#[test]
fn cavalry_pegasus_gives_attacking_humans_flying() {
    let mut g = game2();
    let p = put(&mut g, 0, "Cavalry Pegasus");
    let human = put(&mut g, 0, "Fain, the Broker");
    let bears = put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for x in [p, human, bears] {
        act(&mut g, Action::Attack(x));
    }
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert!(g.keywords(human).has(Keywords::FLYING));
    assert!(!g.keywords(bears).has(Keywords::FLYING), "not a Human");
}

#[test]
fn cultivator_of_blades_fabricates_and_pumps_other_attackers_by_its_power() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Cultivator of Blades");
    cast_with(&mut g, c, first);
    assert!(g.obj(c).counters == 2 || tokens(&g, 0, "Servo").len() == 2);
    let mut g = game2();
    let c = put(&mut g, 0, "Cultivator of Blades");
    g.objects[c.0 as usize].counters = 2;
    let bears = put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(c));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, yes_or_first);
    assert_eq!((g.power(bears), g.toughness(bears)), (5, 5));
    assert_eq!(g.power(c), 3, "others only");
}

// Old park.
#[test]
fn mistveil_plains_tucks_a_card_with_two_white_permanents() {
    let mut g = game_with(2, 0);
    let m = put(&mut g, 0, "Mistveil Plains");
    put(&mut g, 0, "Plains");
    put(&mut g, 0, "Cavalry Pegasus");
    let card = graveyard(&mut g, 0, "Murder");
    assert!(
        !g.legal_actions().contains(&Action::Activate(m, 0)),
        "one white permanent"
    );
    put(&mut g, 0, "Cavalry Pegasus");
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, pick(vec![Target::Object(card)]));
    assert_eq!(zone(&g, card), Zone::Library);
    assert_eq!(g.players[0].library.first(), Some(&card), "the bottom");
}

// ---- Round 5 ----

#[test]
fn invisible_force_field_protects_different_permanents_and_rebounds() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Mayael's Aria");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Invisible Force Field");
    act(&mut g, Action::Cast(c));
    assert!(!object_targets(&g).contains(&theirs), "yours only");
    act(&mut g, Action::Target(Target::Object(a)));
    assert!(!object_targets(&g).contains(&a), "another permanent");
    act(&mut g, Action::Target(Target::Object(b)));
    settle(&mut g);
    assert!(g.keywords(a).has(Keywords::INDESTRUCTIBLE));
    assert_eq!(zone(&g, c), Zone::Exile, "rebound");
}

#[test]
fn franklin_richards_discovers_after_a_noncreature_spell() {
    let mut g = game2();
    put(&mut g, 0, "Franklin Richards, Ascendant");
    let top = g.add_card(0, cid("Doom Blade"), Zone::Library);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(zone(&g, top), Zone::Library, "no noncreature spell: no discover");
    let mut g = game2();
    put(&mut g, 0, "Franklin Richards, Ascendant");
    let top = g.add_card(0, cid("Doom Blade"), Zone::Library);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![Target::Object(bears)]));
    advance(&mut g, |g| g.step == Step::Main2);
    assert_ne!(zone(&g, top), Zone::Library, "discover 6 found it");
}

#[test]
fn iron_man_counters_on_draw_and_flies_modified_attackers() {
    let mut g = game2();
    let im = put(&mut g, 0, "Iron Man, Armored Avenger");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(im).counters, 1, "the draw step's card");
    let modded = put(&mut g, 0, "Grizzly Bears");
    g.objects[modded.0 as usize].counters = 1;
    let plain = put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for x in [im, modded, plain] {
        act(&mut g, Action::Attack(x));
    }
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert!(g.keywords(modded).has(Keywords::FLYING));
    assert!(!g.keywords(plain).has(Keywords::FLYING), "not modified");
}
