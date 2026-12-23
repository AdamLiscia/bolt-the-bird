//! Push 4 core, lane oldbugs2: two older faults. A replacement effect that exists more than once
//! applies once for each (CR 614.5, 616.1f), and Crawlspace's two places go to creatures that attack
//! if able before others (CR 508.1d). Tests: bolt-cards tests/w4_c_oldbugs2.rs.
use super::*;

/// One attack that could be declared: creature number `creature` at a player with Crawlspace (their
/// number among those with a place left) or anywhere else (`None`).
struct Attack {
    creature: usize,
    at: Option<usize>,
    /// How many requirements it obeys.
    obeys: i32,
    /// It costs nothing: no player is required to pay to attack (CR 508.1d).
    free: bool,
}

impl Game {
    /// The one mana another ability of `id` makes, when its own makes none (Gaea's Cradle with no
    /// creatures): a basic land type's from Yavimaya, Urborg or a Blood Moon, or "{T}: Add one mana of any
    /// color" (Chromatic Lantern). `m` is what `single_sources` found with both together. None without one.
    ///
    /// Known limit: when its own ability makes some, that amount counts for the second one too (three
    /// creatures and Urborg: {B}{B}{B} is offered), since each mana is offered to the payer by itself.
    pub(super) fn w4c_oldbugs2_second_mana(
        &self,
        p: PlayerId,
        id: ObjId,
        m: ManaSource,
    ) -> Option<ManaSource> {
        if self.lost_abilities(id) {
            return Some(m); // its own is gone: all of it is another one's
        }
        let land = self.types_of(id).land;
        let any = land
            && (self.every_basic_type(id)
                || self
                    .permanents(p)
                    .any(|x| self.def_of(x).mana_ext.lands_tap_any_color && !self.lost_abilities(x))
                || self.lppb_lands_any_color(p)
                || (!self.lppa.watch.is_empty() && self.lppa_lands_any_color(p))
                || (self.grpd.on && self.grpd_land_any_color(id)));
        let mut colors = [any; 5];
        colors[crate::Color::Green as usize] |= self.forest_granted(p, id);
        colors[crate::Color::Black as usize] |= self.urborged(id);
        if colors == [false; 5] {
            return None;
        }
        for (c, made) in colors.iter_mut().zip(m.colors) {
            *c &= made;
        }
        if colors == [false; 5] {
            return Some(m); // Infernal Darkness: {B} instead of any other
        }
        Some(ManaSource {
            colors,
            ..ManaSource::default()
        })
    }

    // ---- each replacement effect once ----

    /// The life `p` loses instead of `n`: twice as much for each Bloodletter of Aclazotz the active
    /// player, an opponent of `p`, controls.
    pub(super) fn w4c_oldbugs2_life_loss(&self, p: PlayerId, n: i32) -> i32 {
        if p == self.active {
            return n;
        }
        let k = self
            .permanents(self.active)
            .filter(|&x| self.def_of(x).opponents_lose_double_your_turn && !self.lost_abilities(x))
            .count();
        n.saturating_mul(1 << k.min(10))
    }

    /// How many cards `p` draws instead of one that isn't their draw step's first: twice as many for
    /// each Alhammarret's Archive and Teferi's Ageless Insight.
    pub(super) fn w4c_oldbugs2_draws(&self, p: PlayerId) -> usize {
        let k = self
            .permanents(p)
            .filter(|&x| self.def_of(x).extra_draws_doubled && !self.lost_abilities(x))
            .count();
        1 << k.min(10)
    }

    /// Academy Manufactor: the first one makes a Clue, a Food and a Treasure of one of them, each
    /// further one three times as many of each. 1 for other tokens.
    pub(super) fn w4c_oldbugs2_manufactors(&self, p: PlayerId, def: usize) -> i32 {
        if self.token_replacing {
            return 1;
        }
        let k = self
            .permanents(p)
            .filter(|&x| {
                self.def_of(x)
                    .clue_food_treasure
                    .is_some_and(|kinds| kinds.contains(&def))
                    && !self.lost_abilities(x)
            })
            .count() as u32;
        3i32.pow(k.saturating_sub(1).min(6))
    }

    // ---- Crawlspace ----

    /// Takes out of the attacks `p` may declare those at a player with Crawlspace that would use up a
    /// place needed to obey as many requirements as possible (CR 508.1d).
    pub(super) fn w4c_oldbugs2_keep_places(&self, p: PlayerId, v: &mut Vec<Action>) {
        let multi = self.multi_combat_now();
        let (mut full, mut places): (Vec<PlayerId>, Vec<usize>) = (Vec::new(), Vec::new());
        for q in self.seats() {
            if q == p || !(multi || q == self.defender()) {
                continue;
            }
            // 0 left: attacks at `q` aren't offered anyway.
            if let Some(n @ 1..) = self.w4c_oldbugs2_places(q) {
                full.push(q);
                places.push(n);
            }
        }
        if full.is_empty() {
            return;
        }
        let mut creatures: Vec<ObjId> = Vec::new();
        let mut attacks: Vec<Attack> = Vec::new();
        let mut add = |c: ObjId, q: PlayerId, walker: Option<ObjId>| {
            let creature = creatures.iter().position(|&x| x == c).unwrap_or_else(|| {
                creatures.push(c);
                creatures.len() - 1
            });
            attacks.push(Attack {
                creature,
                at: full.iter().position(|&x| x == q && walker.is_none()),
                obeys: self.w4c_oldbugs2_obeys(p, c, q, walker.is_none()),
                free: self.w4c_oldbugs2_free(p, q, walker),
            });
        };
        for a in v.iter() {
            if let Some((c, q, walker)) = self.w4c_oldbugs2_attack(a) {
                add(c, q, walker);
            }
        }
        if multi {
            // A goaded creature isn't offered an attack on who goaded it while it can attack someone
            // else, but could still go there once the others have no place left.
            for q in self.opponents(p) {
                if self.lppb_attack_you_full(q) {
                    continue; // no place left there for a goaded creature either
                }
                let there: Vec<ObjId> = self.as_defender(q, |g| {
                    g.attack_candidates(p)
                        .filter(|&c| g.goaders(c).contains(&q))
                        .collect()
                });
                for c in there {
                    add(c, q, None);
                }
            }
        }

        // What each creature obeys without any of the places, and how much more with one of them.
        let n = creatures.len();
        let mut base = vec![0; n];
        for a in attacks.iter().filter(|a| a.at.is_none() && a.free) {
            base[a.creature] = a.obeys.max(base[a.creature]);
        }
        let mut gains = vec![vec![0; places.len()]; n];
        for a in attacks.iter().filter(|a| a.free) {
            if let Some(k) = a.at {
                gains[a.creature][k] = a.obeys - base[a.creature];
            }
        }
        if gains.iter().flatten().all(|&g| g <= 0) {
            return;
        }
        // `before[i][s]`: the most the creatures before `i` gain with the places in state `s` (a digit
        // for each player: how many of their places may be used); `after[i][s]`: those from `i` on.
        let unit: Vec<usize> = places
            .iter()
            .scan(1, |u, &n| {
                let this = *u;
                *u *= n + 1;
                Some(this)
            })
            .collect();
        let states: usize = places.iter().map(|&n| n + 1).product();
        let left = |s: usize, k: usize| s / unit[k] % (places[k] + 1);
        let with = |rest: &[i32], gains: &[i32]| -> Vec<i32> {
            (0..states)
                .map(|s| {
                    (0..places.len())
                        .filter(|&k| left(s, k) > 0)
                        .map(|k| rest[s - unit[k]] + gains[k])
                        .fold(rest[s], i32::max)
                })
                .collect()
        };
        let mut before = vec![vec![0; states]];
        for g in &gains {
            before.push(with(&before[before.len() - 1], g));
        }
        let mut after = vec![vec![0; states]; n + 1];
        for i in (0..n).rev() {
            after[i] = with(&after[i + 1], &gains[i]);
        }
        let all = states - 1;
        let best = before[n][all];
        // Creature `i` at player `k`: the others share the places that are left.
        let fits = |i: usize, k: usize, obeys: i32| {
            let rest = all - unit[k];
            let others = (0..states)
                .filter(|&s| (0..places.len()).all(|j| left(s, j) <= left(rest, j)))
                .map(|s| before[i][s] + after[i + 1][rest - s])
                .max()
                .unwrap_or(0);
            obeys - base[i] + others >= best
        };
        v.retain(|a| {
            let Some((c, q, None)) = self.w4c_oldbugs2_attack(a) else {
                return true;
            };
            let Some(k) = full.iter().position(|&x| x == q) else {
                return true;
            };
            let i = creatures.iter().position(|&x| x == c).expect("noted above");
            fits(i, k, self.w4c_oldbugs2_obeys(p, c, q, true))
        });
    }

    /// How many more creatures can attack `q`, if they control Crawlspace.
    fn w4c_oldbugs2_places(&self, q: PlayerId) -> Option<usize> {
        self.permanents(q)
            .any(|x| self.def_of(x).lp_pb.at_most_two_attack_you && !self.lost_abilities(x))
            .then(|| {
                let there = self.combat.as_ref().map_or(0, |c| {
                    c.attackers
                        .iter()
                        .filter(|&&a| {
                            !c.at_planeswalker.iter().any(|e| e.0 == a) && self.defending_player(a) == q
                        })
                        .count()
                });
                2usize.saturating_sub(there)
            })
    }

    /// The creature an action declares as an attacker, the defending player, and the planeswalker or
    /// battle it attacks instead of them.
    fn w4c_oldbugs2_attack(&self, a: &Action) -> Option<(ObjId, PlayerId, Option<ObjId>)> {
        match *a {
            Action::Attack(c) => Some((c, self.defender(), None)),
            Action::AttackPlayer(c, q) => Some((c, q, None)),
            Action::AttackPlaneswalker(c, w) => Some((c, self.attacked_through(w), Some(w))),
            _ => None,
        }
    }

    /// How many requirements `c` obeys by attacking `q` (`player`), or a planeswalker or battle of
    /// theirs: "attacks if able" once for each effect that says so, goad's "attacks a player other
    /// than that player if able" (CR 701.15b), encore's "attacks that opponent".
    fn w4c_oldbugs2_obeys(&self, p: PlayerId, c: ObjId, q: PlayerId, player: bool) -> i32 {
        let printed = self.def_of(c).must_attack && !self.lost_abilities(c);
        let turn = self.must_attack_turn[p] == self.turn && self.turn > 0;
        let goaders = self.goaders(c);
        let goaded = goaders.len().max(usize::from(self.is_goaded(c)));
        let mut n = usize::from(printed) + usize::from(turn) + usize::from(self.mpmb_must_attack(c)) + goaded;
        if player {
            n += goaders.iter().filter(|&&g| g != q).count();
            let o = self.obj(c);
            n += self
                .w3cf
                .encored
                .iter()
                .filter(|e| {
                    e.token == c
                        && e.zcc == o.zcc
                        && e.attacks == q
                        && e.turn == self.turn
                        && e.controller == p
                        && o.attacks_turn.0 != self.turn
                })
                .count();
        }
        n as i32
    }

    /// Whether attacking `q`, or `walker` of theirs, costs `p` nothing.
    fn w4c_oldbugs2_free(&self, p: PlayerId, q: PlayerId, walker: Option<ObjId>) -> bool {
        if walker.is_some_and(|w| self.types_of(w).battle) {
            return true;
        }
        let at_walker = walker.is_some();
        self.as_defender(q, |g| {
            g.attack_tax(q, at_walker) == 0 && g.lptax_attack_pips(p, at_walker) == 0
        })
    }
}
