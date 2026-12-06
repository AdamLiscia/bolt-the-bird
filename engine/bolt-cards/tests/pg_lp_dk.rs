//! Mac lane DK (engine-wide): disturb (CR 702.146) for Katilda, Dawnhart Martyr // Katilda's Rising
//! Dawn, and granted foretell (CR 702.143) for Dream Devourer. Engine pieces in game/lp_dk.rs.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::game::DISTURB_CAST;
use bolt_core::{Action, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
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

const KATILDA: &str = "Katilda, Dawnhart Martyr // Katilda's Rising Dawn";

/// A Commander game on the CMD pool (99 Plains each), at player 0's first main phase on turn 3,
/// five of each basic for both players.
fn table() -> Game {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&plains, &plains],
        [cid("Bello, Bard of the Brambles"), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    for p in 0..2 {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    g
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn grave(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

/// Passes (no attacks, no blocks, the first legal answer to anything else) until `done`.
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    while !done(g) {
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => *g
                .legal_actions()
                .first()
                .unwrap_or_else(|| panic!("{:?}", g.pending)),
        };
        if g.apply(a).is_err() {
            panic!(
                "{a:?} at {:?} {:?} turn {} legal {:?}",
                g.pending,
                g.step,
                g.turn,
                g.legal_actions()
            );
        }
    }
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Leaves `p` exactly these lands untapped (one per name listed), the rest tapped.
fn leave_only(g: &mut Game, p: usize, keep: &[&str]) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    let mut keep: Vec<&str> = keep.to_vec();
    for l in lands {
        let name = g.def_of(l).name.clone();
        let kept = keep
            .iter()
            .position(|k| *k == name)
            .map(|i| keep.remove(i))
            .is_some();
        g.objects[l.0 as usize].tapped = !kept;
    }
}

/// Player 0 attacks with `attacker`; the blocks player 1 could then declare with `blocker`.
fn can_block(g: &mut Game, attacker: ObjId, blocker: ObjId) -> bool {
    g.objects[attacker.0 as usize].since_turn = 0;
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(g, Action::Attack(attacker));
    act(g, Action::FinishAttacks);
    // With no legal block at all, the declare-blockers choice is skipped.
    advance(g, |g| {
        matches!(g.pending, Pending::DeclareBlockers(_))
            || matches!(
                g.step,
                Step::FirstStrikeDamage | Step::CombatDamage | Step::EndCombat | Step::Main2
            )
    });
    matches!(g.pending, Pending::DeclareBlockers(_)) && legal(g, Action::Block { blocker, attacker })
}

fn pt(g: &Game, c: ObjId) -> (i32, i32) {
    (g.power(c), g.toughness(c))
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn disturb(c: ObjId) -> Action {
    Action::CastFromGraveyardAs(c, DISTURB_CAST)
}

#[test]
fn every_lane_lp_dk_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_DK_SCRIPTED {
        supported(name);
    }
}

// ---- Disturb: Katilda, Dawnhart Martyr // Katilda's Rising Dawn ----

#[test]
fn katilda_cast_normally_is_a_flying_lifelink_spirit_counting_spirits_and_enchantments() {
    let mut g = table();
    let k = hand(&mut g, 0, KATILDA);
    assert!(!legal(&g, disturb(k)), "no disturb from hand");
    act(&mut g, Action::Cast(k));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(k).zone, Zone::Battlefield);
    assert!(!g.obj(k).transformed, "the front face");
    assert_eq!(pt(&g, k), (1, 1), "herself, a Spirit");
    let kw = g.keywords(k);
    assert!(kw.has(Keywords::FLYING) && kw.has(Keywords::LIFELINK));
    // Another enchantment and another Spirit count; a plain creature doesn't.
    put(&mut g, 0, "Savannah Lions");
    put(&mut g, 0, "Ethereal Armor");
    assert_eq!(pt(&g, k), (2, 2), "Katilda and an enchantment");
    assert_eq!(untapped_lands(&g, 0), 25 - 3, "{{1}}{{W}}{{W}}");
}

#[test]
fn katilda_front_face_dying_goes_to_the_graveyard() {
    let mut g = table();
    let k = put(&mut g, 0, KATILDA);
    g.move_card(k, Zone::Graveyard);
    assert_eq!(
        g.obj(k).zone,
        Zone::Graveyard,
        "only the back face is exiled instead"
    );
}

#[test]
fn katilda_has_protection_from_vampires() {
    // Cliffhaven Vampire (a flying Vampire) can't block her; another flier can.
    let mut g = table();
    let k = put(&mut g, 0, KATILDA);
    let v = put(&mut g, 1, "Cliffhaven Vampire");
    assert!(
        !can_block(&mut g, k, v),
        "protection from Vampires: can't be blocked by them"
    );
    let mut g = table();
    let k = put(&mut g, 0, KATILDA);
    let d = put(&mut g, 1, "Shivan Dragon");
    assert!(can_block(&mut g, k, d));
}

#[test]
fn katilda_disturbed_from_the_graveyard_enters_as_an_aura_on_its_target() {
    let mut g = table();
    let lions = put(&mut g, 0, "Savannah Lions");
    let k = grave(&mut g, 0, KATILDA);
    assert!(legal(&g, disturb(k)), "{:?}", g.legal_actions());
    assert!(
        !legal(&g, Action::Cast(k)),
        "not castable from the graveyard for its mana cost"
    );
    act(&mut g, disturb(k));
    assert!(
        matches!(g.pending, Pending::ChooseTarget(0)),
        "Enchant creature: a target"
    );
    assert!(g.obj(k).transformed, "the back face is the spell (CR 712.11a)");
    act(&mut g, Action::Target(obj(lions)));
    assert_eq!(untapped_lands(&g, 0), 25 - 5, "disturb {{3}}{{W}}{{W}}");
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(k).zone, Zone::Battlefield);
    assert!(g.obj(k).transformed, "enters transformed (CR 702.146b)");
    assert_eq!(g.obj(k).attached_to.map(|a| a.0), Some(lions));
    assert!(g.types_of(k).enchantment && !g.types_of(k).creature);
    // X = Katilda's Rising Dawn itself (an enchantment): Savannah Lions 2/1 gets +1/+1.
    assert_eq!(pt(&g, lions), (3, 2));
    let kw = g.keywords(lions);
    assert!(kw.has(Keywords::FLYING) && kw.has(Keywords::LIFELINK));
    // Another Spirit you control raises X.
    put(&mut g, 0, KATILDA);
    assert_eq!(pt(&g, lions), (4, 3));
    // Protection from Vampires: Cliffhaven Vampire can't block the enchanted creature.
    let v = put(&mut g, 1, "Cliffhaven Vampire");
    assert!(!can_block(&mut g, lions, v));
}

#[test]
fn katilda_disturb_needs_a_creature_to_enchant_and_its_cost() {
    let mut g = table();
    let k = grave(&mut g, 0, KATILDA);
    assert!(!legal(&g, disturb(k)), "no creature to enchant");
    put(&mut g, 1, "Savannah Lions"); // an opponent's creature is a legal target too
    assert!(legal(&g, disturb(k)));
    leave_only(&mut g, 0, &["Plains", "Plains", "Island", "Island"]);
    assert!(!legal(&g, disturb(k)), "four lands can't pay {{3}}{{W}}{{W}}");
    leave_only(&mut g, 0, &["Plains", "Island", "Island", "Island", "Island"]);
    assert!(!legal(&g, disturb(k)), "one Plains can't pay {{W}}{{W}}");
    leave_only(&mut g, 0, &["Plains", "Plains", "Island", "Island", "Island"]);
    assert!(legal(&g, disturb(k)), "exactly {{3}}{{W}}{{W}}");
}

#[test]
fn katilda_disturb_is_sorcery_timing() {
    let mut g = table();
    put(&mut g, 0, "Savannah Lions");
    let k = grave(&mut g, 0, KATILDA);
    // Player 0 casts Lightning Bolt and holds priority: the stack isn't empty.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    assert!(!g.items.is_empty());
    assert!(!legal(&g, disturb(k)), "an Aura: sorcery timing");
}

#[test]
fn katilda_rising_dawn_going_to_the_graveyard_is_exiled_instead() {
    let mut g = table();
    let lions = put(&mut g, 0, "Savannah Lions");
    let k = grave(&mut g, 0, KATILDA);
    act(&mut g, disturb(k));
    act(&mut g, Action::Target(obj(lions)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(k).attached_to.map(|a| a.0), Some(lions));
    // The opponent bolts the enchanted 3/2 at the next chance: it dies, and the Aura, put into
    // the graveyard by state-based actions, is exiled instead.
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::PassPriority); // to player 1
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(obj(lions)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(lions).zone, Zone::Graveyard);
    assert_eq!(
        g.obj(k).zone,
        Zone::Exile,
        "exiled instead of going to the graveyard"
    );
    assert!(!g.obj(k).transformed, "a card in exile is front face up");
    assert!(!legal(&g, disturb(k)), "gone for good");
}

#[test]
fn katilda_rising_dawn_countered_is_exiled_instead() {
    let mut g = table();
    let lions = put(&mut g, 0, "Savannah Lions");
    let k = grave(&mut g, 0, KATILDA);
    let cs = hand(&mut g, 1, "Counterspell");
    act(&mut g, disturb(k));
    act(&mut g, Action::Target(obj(lions)));
    act(&mut g, Action::PassPriority); // to player 1
    act(&mut g, Action::Cast(cs));
    act(&mut g, Action::Target(obj(k)));
    resolve_all(&mut g, &[]);
    assert_eq!(
        g.obj(k).zone,
        Zone::Exile,
        "the spell is the back face: exiled instead"
    );
    // Moved by an effect too (as a sacrifice or destroy would).
    let mut g = table();
    let lions = put(&mut g, 0, "Savannah Lions");
    let k = grave(&mut g, 0, KATILDA);
    act(&mut g, disturb(k));
    act(&mut g, Action::Target(obj(lions)));
    resolve_all(&mut g, &[]);
    g.move_card(k, Zone::Graveyard);
    assert_eq!(g.obj(k).zone, Zone::Exile);
}

#[test]
fn katilda_is_cast_only_by_its_owner_from_their_own_graveyard() {
    let mut g = table();
    put(&mut g, 0, "Savannah Lions");
    let k = grave(&mut g, 1, KATILDA);
    assert!(!legal(&g, disturb(k)), "the opponent's graveyard");
}

// ---- Granted foretell: Dream Devourer ----

/// The granted foretell action for `c` in hand: its activated ability past its own ones.
fn foretell_action(g: &Game, c: ObjId) -> Option<Action> {
    let own = g.def_of(c).activated.len();
    g.legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::Activate(x, n) if x == c && n >= own))
}

/// Player 0's next turn (turn 5), at its first main phase.
fn next_own_turn(g: &mut Game) {
    advance(g, |g| g.turn == 5 && g.step == Step::Main1);
}

#[test]
fn dream_devourer_grants_foretell_to_an_instant_and_a_creature_and_pumps_on_foretell() {
    let mut g = table();
    let dd = put(&mut g, 0, "Dream Devourer");
    let dismiss = hand(&mut g, 0, "Dismiss"); // {2}{U}{U} instant
    let dragon = hand(&mut g, 0, "Shivan Dragon"); // {4}{R}{R} creature with its own ability
    let land = hand(&mut g, 0, "Island");
    assert!(foretell_action(&g, land).is_none(), "nonland cards only");
    let a = foretell_action(&g, dismiss).expect("Dismiss has foretell");
    assert_eq!(a, Action::Activate(dismiss, 0));
    let b = foretell_action(&g, dragon).expect("Shivan Dragon has foretell");
    assert_eq!(b, Action::Activate(dragon, 1), "after its own {{R}} ability");
    assert_eq!(pt(&g, dd), (0, 3));
    act(&mut g, a);
    assert_eq!(
        g.obj(dismiss).zone,
        Zone::Exile,
        "exiled from your hand as the cost"
    );
    assert_eq!(untapped_lands(&g, 0), 25 - 2, "{{2}} to foretell");
    resolve_all(&mut g, &[]);
    assert_eq!(pt(&g, dd), (2, 3), "Whenever you foretell a card: +2/+0");
    act(&mut g, b);
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(dragon).zone, Zone::Exile);
    assert_eq!(pt(&g, dd), (4, 3), "once for each card foretold");
    assert!(!legal(&g, Action::Cast(dismiss)), "not the turn it was foretold");
    assert!(!legal(&g, Action::Cast(dragon)));
    // Until end of turn only.
    next_own_turn(&mut g);
    assert_eq!(pt(&g, dd), (0, 3));
}

#[test]
fn dream_devourer_foretell_cost_is_the_mana_cost_less_two_generic_colored_pips_stay() {
    let mut g = table();
    put(&mut g, 0, "Dream Devourer");
    let dragon = hand(&mut g, 0, "Shivan Dragon");
    let a = foretell_action(&g, dragon).unwrap();
    act(&mut g, a);
    resolve_all(&mut g, &[]);
    next_own_turn(&mut g);
    // {4}{R}{R} less {2}: {2}{R}{R}. Three lands with only one Mountain can't pay it.
    leave_only(&mut g, 0, &["Mountain", "Island", "Island", "Island"]);
    assert!(!legal(&g, Action::Cast(dragon)), "{{R}}{{R}} still needed");
    leave_only(&mut g, 0, &["Mountain", "Mountain", "Island"]);
    assert!(
        !legal(&g, Action::Cast(dragon)),
        "three mana can't pay {{2}}{{R}}{{R}}"
    );
    leave_only(&mut g, 0, &["Mountain", "Mountain", "Island", "Island"]);
    assert!(legal(&g, Action::Cast(dragon)), "{{2}}{{R}}{{R}}");
    act(&mut g, Action::Cast(dragon));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(dragon).zone, Zone::Battlefield);
    assert_eq!(untapped_lands(&g, 0), 0);
}

#[test]
fn dream_devourer_foretold_card_stays_castable_for_its_foretell_cost_after_devourer_leaves() {
    let mut g = table();
    let dd = put(&mut g, 0, "Dream Devourer");
    let dismiss = hand(&mut g, 0, "Dismiss");
    let a = foretell_action(&g, dismiss).unwrap();
    act(&mut g, a);
    resolve_all(&mut g, &[]);
    g.move_card(dd, Zone::Graveyard);
    let other = hand(&mut g, 0, "Doom Blade");
    assert!(
        foretell_action(&g, other).is_none(),
        "no Devourer, no granted foretell"
    );
    next_own_turn(&mut g);
    // The opponent casts Lightning Bolt; Dismiss ({U}{U} now) counters it from exile.
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(0)));
    act(&mut g, Action::PassPriority); // player 1 passes: player 0 may respond
    assert_eq!(g.pending, Pending::Priority(0));
    leave_only(&mut g, 0, &["Island", "Island"]);
    assert!(
        legal(&g, Action::Cast(dismiss)),
        "{{2}}{{U}}{{U}} less {{2}}: {{U}}{{U}}"
    );
    act(&mut g, Action::Cast(dismiss));
    act(&mut g, Action::Target(obj(bolt)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard, "countered");
    assert_eq!(g.obj(dismiss).zone, Zone::Graveyard);
    assert_eq!(g.players[0].life, 40);
}

#[test]
fn dream_devourer_leaves_a_card_with_its_own_foretell_at_its_own_cost() {
    let mut g = table();
    let dd = put(&mut g, 0, "Dream Devourer");
    // {1}{R}{R}, Foretell {4}{R}{R}: granted foretell would be {R}{R}.
    let dbf = hand(&mut g, 0, "Delayed Blast Fireball");
    let own: Vec<Action> = g
        .legal_actions()
        .into_iter()
        .filter(|a| matches!(*a, Action::Activate(x, _) if x == dbf))
        .collect();
    assert_eq!(
        own,
        vec![Action::Activate(dbf, 0)],
        "its own foretell only, not a second one"
    );
    act(&mut g, Action::Activate(dbf, 0));
    resolve_all(&mut g, &[]);
    assert_eq!(
        pt(&g, dd),
        (2, 3),
        "foretelling a card with printed foretell triggers it too"
    );
    next_own_turn(&mut g);
    leave_only(&mut g, 0, &["Mountain", "Mountain", "Island", "Island", "Island"]);
    assert!(!legal(&g, Action::Cast(dbf)), "five mana: not {{4}}{{R}}{{R}}");
    leave_only(
        &mut g,
        0,
        &["Mountain", "Mountain", "Island", "Island", "Island", "Island"],
    );
    assert!(legal(&g, Action::Cast(dbf)), "its own {{4}}{{R}}{{R}}");
}

#[test]
fn dream_devourer_foretell_is_only_during_your_turn_and_only_your_hand() {
    let mut g = table();
    put(&mut g, 0, "Dream Devourer");
    let mine = hand(&mut g, 0, "Dismiss");
    let theirs = hand(&mut g, 1, "Doom Blade");
    act(&mut g, Action::PassPriority); // player 1 has priority on player 0's turn
    assert!(
        foretell_action(&g, theirs).is_none(),
        "the opponent's hand isn't yours"
    );
    let _ = mine;
    // On the opponent's turn, player 0 can't foretell.
    let mut g = table();
    put(&mut g, 0, "Dream Devourer");
    let mine = hand(&mut g, 0, "Dismiss");
    g.start_turn(4, 1);
    advance(&mut g, |g| {
        g.step == Step::Main1 && g.pending == Pending::Priority(1)
    });
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    assert!(foretell_action(&g, mine).is_none(), "foretell: during your turn");
}
