//! A rules-based player (milestone M5): curve out, attack when it's safe, block to survive.
//!
//! It is deliberately simple and deterministic, a floor that a learned player has to beat. It
//! looks only at the board, its own hand and the legal actions; it never peeks at hidden cards.

use crate::effect::{Ability, Effect, Recipient};
use crate::game::{Action, Decision, Game, ObjId, Pending, PlayerId, Step, Target};
use crate::{Keywords, Zone};

/// The baseline's choice from `legal`, which must be `g.legal_actions()` and not empty.
pub fn choose(g: &Game, legal: &[Action]) -> Action {
    assert!(!legal.is_empty(), "no legal actions");
    if g.chooser() != g.pending.player() {
        if let Some(a) = controlled(legal) {
            return a;
        }
    }
    let pick = match g.pending {
        Pending::Mulligan(p) => Some(mulligan(g, p, legal)),
        Pending::Bottom(p, _) => bottom(g, p, legal),
        Pending::Priority(p) => priority(g, p, legal),
        Pending::FreeCast(_) => legal.iter().copied().find(|a| *a != Action::PassPriority),
        Pending::DeclareAttackers(p) => Some(attack(g, p, legal)),
        Pending::DeclareBlockers(p) => Some(block(g, p, legal)),
        Pending::Discard(p) => discard(g, p, legal),
        Pending::ChooseTarget(p) => target(g, p, legal),
        // Chain of Smog: copy it at the opponent only while they have cards to discard, never at
        // yourself. (Always taking the first choice copied it at yourself forever.)
        Pending::Decide(p) if matches!(g.decision, Some(Decision::ChainCopy { .. })) => {
            // An opponent with cards to discard, the first in turn order.
            Some(match g.opponents(p).find(|&q| !g.players[q].hand.is_empty()) {
                Some(q) => Action::Mode(q as u8),
                None => Action::No,
            })
        }
        Pending::Decide(p)
            if matches!(
                g.decision,
                Some(Decision::ChooseOpponent { .. } | Decision::ChoosePlayer { .. })
            ) =>
        {
            choose_player(g, p, legal)
        }
        // Sylvan Library: pay 4 life to keep a card only while that leaves 20 or more; else put it back.
        Pending::Decide(p) if matches!(g.decision, Some(Decision::SylvanPayOrTop { .. })) => {
            Some(if g.players[p].life - 4 >= 20 {
                Action::Yes
            } else {
                Action::No
            })
        }
        Pending::Decide(_) => [Action::Yes]
            .into_iter()
            .find(|a| legal.contains(a))
            .or_else(|| legal.iter().copied().find(|a| *a != Action::No)),
        Pending::Divide(_) | Pending::RemoveCounters(_) | Pending::GameOver => None,
    };
    pick.filter(|a| legal.contains(a)).unwrap_or(legal[0])
}

/// Choosing for a player whose turn this player controls (CR 722.2, Cruel Entertainment): the
/// minimal line, as little as the rules allow: pass, attack with nothing, block with nothing,
/// decline. `None` for a choice that can't be declined, which the rules player makes its usual way.
#[cold]
fn controlled(legal: &[Action]) -> Option<Action> {
    [
        Action::PassPriority,
        Action::FinishAttacks,
        Action::FinishBlocks,
        Action::No,
    ]
    .into_iter()
    .find(|a| legal.contains(a))
}

fn mana_value(g: &Game, c: ObjId) -> u32 {
    g.def_of(c).cost.mana_value()
}

fn lands_in_hand(g: &Game, p: PlayerId) -> usize {
    g.players[p]
        .hand
        .iter()
        .filter(|&&c| g.def_of(c).types.land)
        .count()
}

/// Keep two to five lands; never go below six cards.
fn mulligan(g: &Game, p: PlayerId, legal: &[Action]) -> Action {
    let lands = lands_in_hand(g, p);
    if (2..=5).contains(&lands) || g.players[p].mulligans >= 1 || !legal.contains(&Action::Mulligan) {
        Action::Keep
    } else {
        Action::Mulligan
    }
}

/// Bottom a land when flooded, else the most expensive spell.
fn bottom(g: &Game, p: PlayerId, legal: &[Action]) -> Option<Action> {
    let flooded = lands_in_hand(g, p) > 4;
    legal
        .iter()
        .copied()
        .filter_map(|a| match a {
            Action::Bottom(c) => Some((c, a)),
            _ => None,
        })
        .max_by_key(|&(c, _)| {
            let land = g.def_of(c).types.land;
            (land == flooded, mana_value(g, c))
        })
        .map(|(_, a)| a)
}

/// The card a casting action casts, and how much mana it puts to work (bigger is better).
fn cast_value(g: &Game, a: Action) -> Option<u32> {
    let (c, extra) = match a {
        Action::Cast(c) | Action::CastFlashback(c) | Action::CastAlternative(c) => (c, 0),
        Action::CastFromGraveyard(c) | Action::CastFromGraveyardAs(c, _) => (c, 0),
        Action::CastModal(c, _) | Action::CastWith(c, _) => (c, 0),
        Action::CastKicked(c) => (c, g.def_of(c).kicker.map_or(0, |k| k.mana_value())),
        Action::CastX(c, x) => (c, x as u32),
        _ => return None,
    };
    // A symmetric wipe only when it takes more from the opponent than from us (Crux of Fate: the
    // mode that does).
    if spell_ability(g, a).is_some_and(|ab| !wipe_favors(g, g.obj(c).owner, ab)) {
        return None;
    }
    // Bolas's Citadel: a spell from the top of the library costs life equal to its mana value. Never
    // pay it down to 10 life or less.
    let p = g.obj(c).owner;
    if g.obj(c).zone == Zone::Library && g.players[p].life - mana_value(g, c) as i32 <= 10 {
        return None;
    }
    Some(mana_value(g, c) + extra)
}

/// The spell ability a cast action would carry out.
fn spell_ability(g: &Game, a: Action) -> Option<&Ability> {
    let d = |c: ObjId| g.def_of(c);
    match a {
        Action::CastModal(c, m) => d(c).modes.get(m as usize).or(d(c).spell.as_ref()),
        Action::CastKicked(c) => d(c).kicked_spell.as_ref().or(d(c).spell.as_ref()),
        Action::Cast(c)
        | Action::CastFlashback(c)
        | Action::CastAlternative(c)
        | Action::CastWith(c, _)
        | Action::CastX(c, _)
        | Action::CastFromGraveyard(c)
        | Action::CastFromGraveyardAs(c, _) => d(c).spell.as_ref(),
        _ => None,
    }
}

/// A symmetric wipe: an effect that removes permanents on both sides.
fn is_wipe(e: &Effect) -> bool {
    matches!(
        e,
        Effect::DestroyAllCreatures
            | Effect::DestroyAllCreaturesNoRegen
            | Effect::DestroyAllCreaturesDrawPerDestroyed
            | Effect::BounceAllCreatures { .. }
            | Effect::DestroyAllNonartifactCreatures
            | Effect::DestroyAllCreaturesPowerAtLeast(_)
            | Effect::DestroyAllCreaturesWithSubtype(_)
            | Effect::DestroyAllCreaturesExceptSubtype(_)
            | Effect::Damage {
                to: Recipient::EachCreature { .. } | Recipient::EachCreatureAndPlaneswalker,
                ..
            }
            | Effect::ExileAllPermanents
            | Effect::DestroyAllMatching { .. }
            | Effect::DestroyAllArtifacts
            | Effect::DestroyAllLands
            | Effect::DestroyAllPlaneswalkers
    )
}

/// Whether wipe `e` would take permanent `x`.
fn wipe_hits(g: &Game, e: &Effect, x: ObjId) -> bool {
    let t = g.types_of(x);
    match *e {
        Effect::DestroyAllNonartifactCreatures => t.creature && !t.artifact,
        Effect::DestroyAllCreaturesPowerAtLeast(n) => t.creature && g.power(x) >= n,
        Effect::DestroyAllCreaturesWithSubtype(s) => t.creature && g.has_subtype(x, s),
        Effect::DestroyAllCreaturesExceptSubtype(s) => t.creature && !g.has_subtype(x, s),
        Effect::Damage { amount, .. } => t.creature && g.toughness(x) <= amount,
        Effect::ExileAllPermanents => true,
        Effect::DestroyAllMatching {
            artifacts,
            enchantments,
            ..
        } => (artifacts && t.artifact) || (enchantments && t.enchantment),
        Effect::DestroyAllArtifacts => t.artifact,
        Effect::DestroyAllLands => t.land,
        Effect::DestroyAllPlaneswalkers => t.planeswalker,
        _ => t.creature, // the destroy- and bounce-all-creatures wipes
    }
}

/// Whether a spell's symmetric wipes, if it has any, take more from `p`'s opponent than from `p`:
/// the mana value plus power of what each side would lose. A spell with none is always fine.
fn wipe_favors(g: &Game, p: PlayerId, ab: &Ability) -> bool {
    let wipes: Vec<&Effect> = ab.effects.iter().filter(|e| is_wipe(e)).collect();
    if wipes.is_empty() {
        return true;
    }
    let loss = |q: PlayerId| -> i32 {
        g.permanents(q)
            .filter(|&x| wipes.iter().any(|e| wipe_hits(g, e, x)))
            .map(|x| {
                let power = if g.types_of(x).creature {
                    g.power(x).max(0)
                } else {
                    0
                };
                g.def_of(x).cost.mana_value() as i32 + power
            })
            .sum()
    };
    // Against every opponent's board together.
    g.opponents(p).map(loss).sum::<i32>() > loss(p)
}

/// Multiplayer: which player to attack or to aim an effect at (`Decision::ChooseOpponent`): the
/// one with the lowest life, then the biggest board, then the one who comes next in turn order.
/// For an attack, only opponents the attack can hurt (some creature that can attack has power).
fn choose_player(g: &Game, p: PlayerId, legal: &[Action]) -> Option<Action> {
    let n = g.n_players();
    let key = |q: PlayerId| {
        (
            g.players[q].life,
            -(g.permanents(q).count() as i32),
            (q + n - p) % n,
        )
    };
    legal
        .iter()
        .copied()
        .filter_map(|a| match a {
            Action::ChoosePlayer(q) => Some((key(q), a)),
            _ => None,
        })
        .min_by_key(|&(k, _)| k)
        .map(|(_, a)| a)
        .or_else(|| legal.first().copied())
}

/// In your own main phase: play a land, then the biggest spell, then a loyalty ability. Pass
/// everywhere else.
fn priority(g: &Game, p: PlayerId, legal: &[Action]) -> Option<Action> {
    let main = g.active == p && matches!(g.step, Step::Main1 | Step::Main2) && g.items.is_empty();
    if !main {
        return Some(Action::PassPriority);
    }
    if let Some(&land) = legal.iter().find(|a| matches!(a, Action::PlayLand(_))) {
        return Some(land);
    }
    let best = legal
        .iter()
        .copied()
        .filter_map(|a| cast_value(g, a).map(|v| (v, a)))
        .max_by_key(|&(v, _)| v);
    if let Some((_, a)) = best {
        return Some(a);
    }
    if let Some(&l) = legal.iter().find(|a| matches!(a, Action::Loyalty(_, 0))) {
        return Some(l);
    }
    Some(Action::PassPriority)
}

/// Whether `blocker` could block `attacker` (flying needs flying or reach).
/// multi_combat: the same rule against one chosen opponent (lowest life, then biggest board,
/// then turn order, as `choose_player`); a creature that can't attack them (goad) attacks the
/// first player it can.
fn attack_multi(g: &Game, p: PlayerId, legal: &[Action]) -> Action {
    let n = g.n_players();
    let key = |q: PlayerId| {
        (
            g.players[q].life,
            -(g.permanents(q).count() as i32),
            (q + n - p) % n,
        )
    };
    let targets = |c: ObjId| {
        legal.iter().filter_map(move |a| match *a {
            Action::AttackPlayer(x, q) if x == c => Some(q),
            _ => None,
        })
    };
    let opp = legal
        .iter()
        .filter_map(|a| match *a {
            Action::AttackPlayer(_, q) => Some(q),
            _ => None,
        })
        .min_by_key(|&q| key(q))
        .expect("an attack");
    let mut ready: Vec<ObjId> = Vec::new();
    for a in legal {
        if let Action::AttackPlayer(c, _) = *a {
            if !ready.contains(&c) {
                ready.push(c);
            }
        }
    }
    let declared: Vec<ObjId> = g.combat.as_ref().map(|c| c.attackers.clone()).unwrap_or_default();
    let power: i32 = ready
        .iter()
        .chain(&declared)
        .fold(0i32, |s, &c| s.saturating_add(g.power(c).max(0)));
    let blockers: Vec<ObjId> = g.creatures(opp).filter(|&b| !g.obj(b).tapped).collect();
    let lethal = blockers.is_empty() && power >= g.players[opp].life;
    let must = !legal.contains(&Action::FinishAttacks);
    for c in ready {
        let safe = blockers.iter().all(|&b| {
            !can_block(g, b, c)
                || (g.power(b) < g.toughness(c)
                    && !g.keywords(b).has(Keywords::DEATHTOUCH)
                    && !g.keywords(c).has(Keywords::DEFENDER))
        });
        if ((safe || lethal) && g.power(c) > 0) || must {
            let q = if targets(c).any(|q| q == opp) {
                opp
            } else {
                targets(c).next().expect("a target")
            };
            return Action::AttackPlayer(c, q);
        }
    }
    if must {
        return legal[0]; // a required planeswalker or battle attack
    }
    Action::FinishAttacks
}

fn can_block(g: &Game, blocker: ObjId, attacker: ObjId) -> bool {
    let (ka, kb) = (g.keywords(attacker), g.keywords(blocker));
    let flying_blocks = kb.has(Keywords::FLYING) || kb.has(Keywords::REACH);
    !g.obj(blocker).tapped && (!ka.has(Keywords::FLYING) || flying_blocks)
}

/// Attack with each creature no untapped blocker can kill, or with everything if the attack is
/// lethal.
fn attack(g: &Game, p: PlayerId, legal: &[Action]) -> Action {
    if legal.iter().any(|a| matches!(a, Action::AttackPlayer(..))) {
        return attack_multi(g, p, legal);
    }
    let opp = g.defender_of(p); // the player attacked (combat-lite: one per combat)
    let ready: Vec<ObjId> = legal
        .iter()
        .filter_map(|a| match a {
            Action::Attack(c) => Some(*c),
            _ => None,
        })
        .collect();
    let declared: Vec<ObjId> = g.combat.as_ref().map(|c| c.attackers.clone()).unwrap_or_default();
    let power: i32 = ready
        .iter()
        .chain(&declared)
        .fold(0i32, |s, &c| s.saturating_add(g.power(c).max(0)));
    let blockers: Vec<ObjId> = g.creatures(opp).filter(|&b| !g.obj(b).tapped).collect();
    let lethal = blockers.is_empty() && power >= g.players[opp].life;
    for c in ready {
        let safe = blockers.iter().all(|&b| {
            !can_block(g, b, c)
                || (g.power(b) < g.toughness(c)
                    && !g.keywords(b).has(Keywords::DEATHTOUCH)
                    && !g.keywords(c).has(Keywords::DEFENDER))
        });
        if (safe || lethal) && g.power(c) > 0 {
            return Action::Attack(c);
        }
    }
    Action::FinishAttacks
}

/// Block an attacker when the blocker survives or trades up; chump the biggest attackers when the
/// damage coming through would be lethal.
fn block(g: &Game, p: PlayerId, legal: &[Action]) -> Action {
    let Some(combat) = g.combat.as_ref() else {
        return Action::FinishBlocks;
    };
    if g.block_side(p) != p {
        // Odric: the attacker declares the defender's blocks: none, when that's legal.
        return if legal.contains(&Action::FinishBlocks) {
            Action::FinishBlocks
        } else {
            legal[0]
        };
    }
    let blocks: Vec<(ObjId, ObjId)> = legal
        .iter()
        .filter_map(|a| match a {
            Action::Block { blocker, attacker } => Some((*blocker, *attacker)),
            _ => None,
        })
        .collect();
    let unblocked: i32 = combat
        .attackers
        .iter()
        .filter(|&&a| !combat.is_blocked(a))
        .filter(|&&a| !g.multi_combat_now() || g.defending_player(a) == p) // the ones on p
        .fold(0i32, |s, &a| s.saturating_add(g.power(a).max(0)));
    let in_danger = unblocked >= g.players[p].life;
    let kills = |x: ObjId, y: ObjId| g.power(x) >= g.toughness(y) || g.keywords(x).has(Keywords::DEATHTOUCH);
    // A declaration that isn't legal yet (a requirement or menace): keep adding blockers, and
    // start over only when none are left.
    if !legal.contains(&Action::FinishBlocks) {
        return blocks
            .first()
            .map_or(Action::ResetBlocks, |&(b, a)| Action::Block {
                blocker: b,
                attacker: a,
            });
    }
    // Only declare a block that can still be finished as is (a lone blocker on a menace attacker
    // can't), so the declaration never needs undoing.
    let finishable = |b: ObjId, a: ObjId| {
        let mut h = g.clone();
        h.apply(Action::Block {
            blocker: b,
            attacker: a,
        })
        .is_ok()
            && h.legal_actions().contains(&Action::FinishBlocks)
    };
    let good = blocks
        .iter()
        .copied()
        .filter(|&(_, a)| !combat.is_blocked(a))
        .filter(|&(b, a)| {
            let survives = !kills(a, b);
            let trade_up = kills(b, a) && mana_value(g, a) >= mana_value(g, b);
            survives || trade_up || in_danger
        })
        .max_by_key(|&(b, a)| {
            let survives = !kills(a, b);
            let trade_up = kills(b, a) && mana_value(g, a) >= mana_value(g, b);
            (survives && kills(b, a), survives, trade_up, g.power(a))
        });
    match good {
        Some((b, a)) if finishable(b, a) => Action::Block {
            blocker: b,
            attacker: a,
        },
        _ => Action::FinishBlocks,
    }
}

/// Discard the most expensive card, or a land when holding more than two.
fn discard(g: &Game, p: PlayerId, legal: &[Action]) -> Option<Action> {
    let flooded = lands_in_hand(g, p) > 2;
    legal
        .iter()
        .copied()
        .filter_map(|a| match a {
            Action::Discard(c) => Some((c, a)),
            _ => None,
        })
        .max_by_key(|&(c, _)| (g.def_of(c).types.land == flooded, mana_value(g, c)))
        .map(|(_, a)| a)
}

/// Whether the ability being put on the stack hurts what it targets.
fn harmful(g: &Game) -> Option<bool> {
    let c = g.choosing.as_ref()?;
    let def = g.def_of(c.item.source);
    if def.aura {
        // Auras that strip abilities or shrink are removal; the rest help.
        return Some(
            def.statics
                .iter()
                .any(|s| s.lose_abilities || s.power < 0 || s.becomes_land),
        );
    }
    let ability = g.ability_of(&c.item);
    let hurts = ability.effects.iter().any(|e| {
        matches!(
            e,
            Effect::Damage { .. }
                | Effect::Destroy(_)
                | Effect::Exile(_)
                | Effect::Counter(_)
                | Effect::TapAndStun(_)
                | Effect::GainControlUntilEot(_)
                | Effect::DividedDamage
                | Effect::Pump { power: ..=-1, .. }
        )
    });
    Some(hurts)
}

/// Hurt the opponent's biggest thing, help your own biggest creature.
fn target(g: &Game, p: PlayerId, legal: &[Action]) -> Option<Action> {
    let hurts = harmful(g).unwrap_or(false);
    // Harmful: any opponent's (two players: the opponent's); helpful: our own.
    let want = |q: PlayerId| if hurts { q != p } else { q == p };
    let score = |t: Target| -> Option<i32> {
        match t {
            Target::Player(q) => want(q).then_some(0),
            Target::Object(x) => {
                let o = g.obj(x);
                let mine = want(o.controller) || o.zone != Zone::Battlefield;
                mine.then(|| if g.types_of(x).creature { 1 + g.power(x) } else { 1 })
            }
        }
    };
    let best = legal
        .iter()
        .copied()
        .filter_map(|a| match a {
            Action::Target(t) => score(t).map(|s| (s, a)),
            _ => None,
        })
        .max_by_key(|&(s, _)| s)
        .map(|(_, a)| a);
    // Nothing worth targeting: stop choosing if that's allowed.
    best.or_else(|| legal.contains(&Action::No).then_some(Action::No))
}
