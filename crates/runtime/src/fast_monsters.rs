//! Monster.doEnterFrame, done for many monsters at once.
//!
//! IngameCore calls it on each monster in turn. In almost every call a
//! monster only changes itself: it walks, turns and swings its arms. So the
//! first call of a frame does the work of all monsters of the list, on the
//! render pool, and the calls that follow find theirs done. What the order
//! of the monsters matters for is kept in order:
//! - `look` tells (only reading) how many random numbers a monster will
//!   take; they are taken for it beforehand, in the list's order;
//!   How many a monster takes that enters a new sector on its way to the
//!   orb depends on the first of them (ENTERS);
//! - where an effect on a monster ends (ENDS), the translated method does it
//!   in its turn;
//! - monsters that are poisoned, carry an orblet or go elsewhere than to
//!   the orb go one by one on the game thread (SERIAL), as do those the orb
//!   banishes (by the translated method: see `World::banished_quietly`);
//! - where more would happen (a monster dies, reaches its target...: EVENT) the batch ends. That monster is left to the
//!   translated method in its own call, and the next call starts anew.

use std::cell::RefCell;

use super::units_port::{arms, Arms, ARMS, MONSTER_NAME};
use super::*;
use crate::builtins::math;
use crate::render::pool;

layout! {
    Me {
        destroyed: "isDestroyed", abi::K_BOOLEAN;
        orblet: "carriedOrblet", abi::K_OBJECT;
        killing: "isKillingShotOnTheWay", abi::K_BOOLEAN;
        killing_left: "killingShotTimer", abi::K_INT;
        poisoned: "isPoisoned", abi::K_BOOLEAN;
        poison_left: "poisonTimeLeft", abi::K_NUMBER;
        poison_dmg: "poisonDamagePerFrame", abi::K_NUMBER;
        poison_sum: "poisonDamageSuffered", abi::K_NUMBER;
        achi414: "isAchi414Triggered", abi::K_BOOLEAN;
        whiteout: "isInWhiteout", abi::K_BOOLEAN;
        whiteout_left: "whiteoutTimeLeft", abi::K_NUMBER;
        bleeding: "isBleeding", abi::K_BOOLEAN;
        bleeding_left: "bleedingTimeLeft", abi::K_NUMBER;
        frozen: "isFrozen", abi::K_BOOLEAN;
        freeze_left: "freezeTimeLeft", abi::K_NUMBER;
        slowed: "isSlowed", abi::K_BOOLEAN;
        slow_left: "slowTimeLeft", abi::K_NUMBER;
        stunned: "isStunned", abi::K_BOOLEAN;
        stun_left: "stunTimeLeft", abi::K_NUMBER;
        shrined: "isStunnedByShrine", abi::K_BOOLEAN;
        shrine_left: "stunnedByShrineTimeLeft", abi::K_NUMBER;
        bar_left: "healthBarTimeLeft", abi::K_NUMBER;
        giant: "isGiant", abi::K_BOOLEAN;
        swarmling: "isSwarmling", abi::K_BOOLEAN;
        jitter_time: "swarmlingBodyDiffChangeTimer", abi::K_NUMBER;
        jitter_x: "swarmlingBodyDiffX", abi::K_NUMBER;
        jitter_y: "swarmlingBodyDiffY", abi::K_NUMBER;
        phase: "speedModPhase", abi::K_INT;
        smp1: "smp1StartTimer", abi::K_NUMBER;
        smp2: "smp2StartTimer", abi::K_NUMBER;
        smp3: "smp3StartTimer", abi::K_NUMBER;
        smp4: "smp4StartTimer", abi::K_NUMBER;
        fast_first: "speedModFastFirst", abi::K_BOOLEAN;
        speed_mod: "speedMod", abi::K_NUMBER;
        closing: "isClosingArms", abi::K_BOOLEAN;
        closing_left: "timeUntilSwitchClosingArms", abi::K_NUMBER;
        asym: "isAssymetric", abi::K_BOOLEAN;
        ticking: "isTicking", abi::K_BOOLEAN;
        motion1: "elbowMotionAngle1", abi::K_NUMBER;
        motion2: "elbowMotionAngle2", abi::K_NUMBER;
        step0: "lowerArmMotionStep0", abi::K_NUMBER;
        step1: "lowerArmMotionStep1", abi::K_NUMBER;
        step2: "lowerArmMotionStep2", abi::K_NUMBER;
        step3: "lowerArmMotionStep3", abi::K_NUMBER;
        by0: "lowerArmMotionSpeed0", abi::K_NUMBER;
        by1: "lowerArmMotionSpeed1", abi::K_NUMBER;
        by2: "lowerArmMotionSpeed2", abi::K_NUMBER;
        by3: "lowerArmMotionSpeed3", abi::K_NUMBER;
        turning1: "isTurning1", abi::K_BOOLEAN;
        turning2: "isTurning2", abi::K_BOOLEAN;
        turning3: "isTurning3", abi::K_BOOLEAN;
        x: "x", abi::K_NUMBER;
        y: "y", abi::K_NUMBER;
        angle: "motionAngle", abi::K_NUMBER;
        speed: "speedCurrent", abi::K_NUMBER;
        speed_max: "speedMax", abi::K_NUMBER;
        speed_cos: "speedCos", abi::K_NUMBER;
        speed_sin: "speedSin", abi::K_NUMBER;
        speed_mult: "speedMultiplied", abi::K_NUMBER;
        orblet_mult: "orbletCarryingSpeedMult", abi::K_NUMBER;
        snow_mult: "snowSpeedMult", abi::K_NUMBER;
        giant_phase: "giantSpeedPhase", abi::K_NUMBER;
        distance: "distanceFromOrb", abi::K_NUMBER;
        sector: "currentSector", abi::K_NUMBER;
        next: "nextSector", abi::K_NUMBER;
        target: "targetNode", abi::K_OBJECT;
        target_id: "targetNodeFieldId", abi::K_INT;
        near_x: "nearTargetX", abi::K_NUMBER;
        near_y: "nearTargetY", abi::K_NUMBER;
        body_frame: "bodyBlittingFrame", abi::K_INT;
        head_frame: "headBlittingFrame", abi::K_INT;
        head_base: "headBaseX", abi::K_NUMBER;
        head_x: "headPosX", abi::K_NUMBER;
        head_y: "headPosY", abi::K_NUMBER;
        bx0: "elbowBasePosX0", abi::K_NUMBER;
        by_0: "elbowBasePosY0", abi::K_NUMBER;
        bx1: "elbowBasePosX1", abi::K_NUMBER;
        by_1: "elbowBasePosY1", abi::K_NUMBER;
        bx2: "elbowBasePosX2", abi::K_NUMBER;
        by_2: "elbowBasePosY2", abi::K_NUMBER;
        bx3: "elbowBasePosX3", abi::K_NUMBER;
        by_3: "elbowBasePosY3", abi::K_NUMBER;
        rx0: "elbowRotatedBasePosX0", abi::K_NUMBER;
        ry0: "elbowRotatedBasePosY0", abi::K_NUMBER;
        rx1: "elbowRotatedBasePosX1", abi::K_NUMBER;
        ry1: "elbowRotatedBasePosY1", abi::K_NUMBER;
        rx2: "elbowRotatedBasePosX2", abi::K_NUMBER;
        ry2: "elbowRotatedBasePosY2", abi::K_NUMBER;
        rx3: "elbowRotatedBasePosX3", abi::K_NUMBER;
        ry3: "elbowRotatedBasePosY3", abi::K_NUMBER;
        hp: "hp", abi::K_OBJECT;
        armor: "armorLevel", abi::K_OBJECT;
        cost: "calculatedRelativeBanishmentCost", abi::K_NUMBER;
        mana_burn: "banishmentManaBurnRatio", abi::K_NUMBER;
        hp_sort: "hpForSorting", abi::K_NUMBER;
        armor_sort: "armorLevelForSorting", abi::K_NUMBER;
    }
    statics {}
}
static ME: LayoutCell<Me> = LayoutCell::new();

/// `look`: how many random numbers it takes (0 to 2) for its speed and its
/// arms...
const DRAWS: u8 = 3;
/// ...that it is a swarmling and walks (needs more, see `jitters`)...
const SWARMLING: u8 = 8;
/// ...that it takes one more for turning...
const TURNS: u8 = 16;
/// ...and that it enters a new sector, once (see `draws_to_enter`)
const ENTERS: u8 = 4;
/// `look`: an effect on it ends, and nothing else happens to others: for
/// the translated method, in order
const ENDS: u8 = 253;
/// `look`: one at a time, in order
const SERIAL: u8 = 254;
/// `look`: for the translated method
const EVENT: u8 = 255;

const TWO_PI: f64 = 2.0 * PI;

// (Number slots always hold doubles, Boolean slots true or false)
#[inline(always)]
fn n(s: &[Val], k: usize) -> f64 {
    f64::from_bits(s[k].0)
}
#[inline(always)]
fn is(s: &[Val], k: usize) -> bool {
    s[k].0 == abi::TRUE
}
/// s[k] += d; the sum
#[inline(always)]
fn add(s: &mut [Val], k: usize, d: f64) -> f64 {
    let x = n(s, k) + d;
    s[k] = raw(x);
    x
}
#[inline(always)]
fn sub(s: &mut [Val], k: usize, d: f64) -> f64 {
    let x = n(s, k) - d;
    s[k] = raw(x);
    x
}
/// s[k] -= full once it is more than that
#[inline(always)]
fn wrap(s: &mut [Val], k: usize, full: f64) {
    if n(s, k) > full {
        sub(s, k, full);
    }
}

fn sector_at(x: f64, y: f64) -> i32 {
    crate::conv::f64_to_i32(libm::floor(x / 28.0) + libm::floor(y / 28.0) * 60.0)
}

/// Is the sector looked at after step `k` of a frame?
#[inline(always)]
fn checks(distance: f64, k: i32) -> bool {
    distance < 25000.0 || k == 0 || k == 3 || k == 6
}

/// The way of one step (x, y), and the giants' phase after it.
#[inline(always)]
fn stride(s: &[Val], l: &Me, giant: bool, phase: f64) -> (f64, f64, f64) {
    let (dx, dy) = (n(s, l.speed_cos), n(s, l.speed_sin));
    if !giant {
        return (dx, dy, phase);
    }
    let speed = n(s, l.speed);
    let v = speed * (0.75 + 0.3 * sin(phase));
    let p = phase + 0.075;
    ((dx * v) / speed, (dy * v) / speed, if p > TWO_PI { p - TWO_PI } else { p })
}

/// What the frame of a monster will be: EVENT, SERIAL, or the random
/// numbers it takes. `v`: the speed multiplier (more than 0).
fn look(s: &[Val], l: &Me, v: f64, paths: Option<&Paths>) -> u8 {
    let t = v * 0.33;
    let ends = |on: usize, left: usize| is(s, on) && n(s, left) - t <= 0.0;
    if is(s, l.destroyed)
        || !s[l.hp].is_obj()
        || !s[l.armor].is_obj()
    {
        return EVENT;
    }
    if ends(l.poisoned, l.poison_left)
        || ends(l.whiteout, l.whiteout_left)
        || ends(l.bleeding, l.bleeding_left)
        || ends(l.frozen, l.freeze_left)
        || ends(l.slowed, l.slow_left)
    {
        return if ends_quietly(s, l, v) == Some(true) { ENDS } else { EVENT };
    }
    let serial = is(s, l.poisoned) || !s[l.orblet].is_nullish();
    let still = is(s, l.frozen) || (is(s, l.shrined) && !(n(s, l.shrine_left) - t < 0.0)) || (is(s, l.stunned) && !(n(s, l.stun_left) - t < 1.0));
    if still {
        return if serial { SERIAL } else { 0 };
    }
    if serial {
        return SERIAL;
    }
    let giant = is(s, l.giant);
    let new_speed = !giant
        && match s[l.phase].as_i32() {
            0 => n(s, l.smp1) - v < 0.0,
            2 => n(s, l.smp1) < 0.0,
            _ => false,
        };
    let arms = n(s, l.closing_left) - v < 0.0;
    let turning = is(s, l.turning1) || is(s, l.turning2);
    let (mut x, mut y, mut phase) = (n(s, l.x), n(s, l.y), n(s, l.giant_phase));
    let (distance, next) = (n(s, l.distance), n(s, l.next));
    let mut entered = 0;
    let mut k = 0;
    while (k as f64) < v {
        let (dx, dy, p) = stride(s, l, giant, phase);
        (x, y, phase) = (x + dx, y + dy, p);
        if checks(distance, k) && sector_at(x, y) as f64 == next {
            let once = !giant && paths.is_some_and(|p| p.enters_once(s, l, x, y, v.ceil() - (k + 1) as f64));
            if !once {
                return SERIAL;
            }
            entered = ENTERS;
            break;
        }
        k += 1;
    }
    let swarmling = if is(s, l.swarmling) { SWARMLING } else { 0 };
    (new_speed as u8 + arms as u8) | swarmling | if turning { TURNS } else { 0 } | entered
}

/// Does a swarmling's body move aside in this frame (two more random
/// numbers), `r` being the one it takes for this? `time`: its timer before
/// the frame.
#[inline(always)]
fn jitters(time: f64, r: f64) -> bool {
    time > 1.0 + r * 2.0
}

/// Can a monster an effect on which ends neither die of poison in this frame
/// nor get to its target?
fn ends_quietly(s: &[Val], l: &Me, v: f64) -> Option<bool> {
    if is(s, l.poisoned) {
        let d = v * 0.33 * n(s, l.poison_dmg);
        let dies = !(units_port::enumber_after(s[l.hp], enumber_value(s[l.hp])? - d)? >= 1.0);
        if dies || (!is(s, l.achi414) && n(s, l.poison_sum) + d >= 10000.0) {
            return Some(false);
        }
    }
    // (no faster than this, whatever becomes of its speed)
    let speed = n(s, l.speed).abs().max(n(s, l.speed_max).abs());
    let mult = (speed * n(s, l.orblet_mult)) * n(s, l.snow_mult);
    let mut reach = 0.01 + 1.001 * v * mult.abs() * n(s, l.speed_mod).abs().max(1.25);
    if is(s, l.giant) {
        reach *= 1.05;
    }
    // (speedCos as it was set may still count)
    reach += v * n(s, l.speed_cos).hypot(n(s, l.speed_sin)) * 1.05;
    Some(stays_inside(n(s, l.x), n(s, l.y), reach) && away(s[l.target_id].as_i32() as f64, n(s, l.x), n(s, l.y)) > reach)
}

/// Is all within `reach` of (x, y) on the field? (Beyond its sides a place
/// counts as a sector of the row above or below: see `sector_at`.)
#[inline(always)]
fn stays_inside(x: f64, y: f64, reach: f64) -> bool {
    x >= reach && y >= reach && x < 1680.0 - reach && y < 1064.0 - reach
}

/// How far (x, y) is from `sector`, at least.
#[inline(always)]
fn away(sector: f64, x: f64, y: f64) -> f64 {
    let (left, top) = ((sector % 60.0).trunc() * 28.0, (sector / 60.0).trunc() * 28.0);
    let away = |p: f64, from: f64| (from - p).max(p - (from + 28.0));
    away(x, left).max(away(y, top))
}

/// The ways to the orb.
#[derive(Clone, Copy)]
struct Paths {
    orb: Val,
    orb_id: i32,
    /// Orb.pathNextNodesMatrix: the sectors that may follow each sector
    ways: &'static [Val],
    /// IngameCore.pathDistanceFromOrbMatrix
    distances: &'static [Val],
}

impl Paths {
    /// None: they are not known yet.
    fn new(core: Val) -> Option<Paths> {
        let get = |o: Val, n: &str| get_field(o, n).ok();
        let orb = get(core, "orb")?;
        let orb_id = num(get(orb, "fieldId")?)?;
        Some(Paths {
            orb,
            orb_id: (orb_id as i32 as f64 == orb_id).then_some(orb_id as i32)?,
            ways: items(get(orb, "pathNextNodesMatrix")?)?,
            distances: items(get(core, "pathDistanceFromOrbMatrix")?)?,
        })
    }

    /// Where the monster's way to the orb may go on after `sector`.
    #[inline(always)]
    fn from(&self, sector: i32) -> Option<&'static [Val]> {
        items(*self.ways.get(usize::try_from(sector).ok()?)?).filter(|w| !w.is_empty())
    }

    /// Does the monster, in the sector it was going to since it stands at
    /// (x, y), go on to another one, too far away to be entered as well in
    /// the `left` steps left of the frame?
    fn enters_once(&self, s: &[Val], l: &Me, x: f64, y: f64, left: f64) -> bool {
        let sector = sector_at(x, y);
        if s[l.target].0 != self.orb.0 || s[l.target_id].as_i32() != self.orb_id || sector == self.orb_id {
            return false;
        }
        if self.distances.get(sector as usize).copied().and_then(num).is_none() {
            return false;
        }
        let Some(ways) = self.from(sector) else { return false };
        // (no faster than this, whatever speedMod becomes: 1.25 at most)
        let mult = (n(s, l.speed) * n(s, l.orblet_mult)) * n(s, l.snow_mult);
        let reach = 0.01 + 1.001 * left * mult.abs() * n(s, l.speed_mod).abs().max(1.25);
        stays_inside(x, y, reach) && ways.iter().all(|w| {
            num(*w).filter(|w| *w >= 0.0 && *w < 2280.0).is_some_and(|w| away(w, x, y) > reach)
        })
    }

    /// The random numbers `enters` will take for a monster that enters
    /// `sector`.
    #[inline(always)]
    fn draws_to_enter(&self, sector: i32, swarmling: bool, draws: &mut Vec<f64>) {
        let first = math::random();
        draws.push(first);
        let next = self.from(sector).and_then(|w| num(*w.get(way(first, w.len()))?));
        let more = if next == Some(self.orb_id as f64) { 0 } else { 2 } + usize::from(!swarmling);
        draws.extend((0..more).map(|_| math::random()));
    }
}

/// Which of `count` ways the random number `r` picks.
#[inline(always)]
fn way(r: f64, count: usize) -> usize {
    libm::floor(r * (count as f64 - 0.01)) as usize
}

/// What `advance` cannot do.
enum Stop {
    /// the monster reaches its target
    Target,
    Other,
}

/// What monsters done one at a time read.
struct World {
    core: Val,
    paths: Paths,
    /// what the shots on their way are aimed at (once asked for)
    aimed_at: Option<Vec<u64>>,
}

/// The sectors that may follow `sector` on the way to `node`.
fn ways(paths: &Paths, node: Val, sector: i32) -> Option<&'static [Val]> {
    if node.0 == paths.orb.0 {
        return paths.from(sector);
    }
    // (such monsters are SERIAL: this is the game thread)
    node.as_obj()?;
    let ways = items(get_field(node, "pathNextNodesMatrix").ok()?)?;
    items(*ways.get(usize::try_from(sector).ok()?)?).filter(|w| !w.is_empty())
}

impl World {
    /// Is the battle going on (no shrine at work, no outcome yet)?
    fn playing(&self) -> Option<bool> {
        let playing = get_field(class_named("IngameStatus")?, "PLAYING").ok()?;
        Some(crate::conv::strict_equals(get_field(self.core, "ingameStatus").ok()?, playing))
    }

    /// Does the monster `m` (its slots `s`), at its target now, only pay its
    /// way back to where it came from: nothing that happens then
    /// (IngameController.monsterAttacksOrb) reads or changes another
    /// monster? So not when shots are aimed at it, it dies, it takes an
    /// orblet, or the orb breaks.
    fn banished_quietly(&mut self, m: Val, s: &[Val], l: &Me) -> Option<bool> {
        let get = |o: Val, n: &str| get_field(o, n).ok();
        let orb = self.paths.orb;
        if s[l.target].0 == orb.0 && s[l.orblet].is_nullish() && !self.playing()? {
            // (nothing is asked of it: it only walks on)
            return Some(!is(s, l.poisoned));
        }
        if s[l.target].0 != orb.0 || is(s, l.whiteout) || is(s, l.poisoned) || !s[l.orblet].is_nullish() || boolean(get(orb, "isDestroyed")?)? {
            return Some(false);
        }
        if !items(get(orb, "orbletsDocked")?)?.is_empty() || n(s, l.mana_burn) > 0.0 {
            return Some(false);
        }
        let less = enumber_value(get(orb, "banishmentCostDiscountTotalCalculated")?)?;
        let cost = round(n(s, l.cost) * (1.0 - 0.01 * less));
        let mana = enumber_value(get(self.core, "_mana")?)?;
        if !(cost >= 0.0 && mana - cost > 1.0) {
            return Some(false);
        }
        if self.aimed_at.is_none() {
            let mut at = Vec::new();
            for shots in ["towerShots", "watchTowerShots", "towerBolts"] {
                for &shot in items(get(self.core, shots)?)? {
                    at.push(get(shot, "target")?.0);
                }
            }
            at.sort_unstable();
            self.aimed_at = Some(at);
        }
        Some(self.aimed_at.as_ref()?.binary_search(&m.0).is_err())
    }
}

/// A frame of a monster `look` gave no EVENT for; the poison's damage, if
/// it is poisoned (to be taken from its hit points by the caller). Err: it
/// is an EVENT after all, and `s` has to be put back.
#[inline(always)]
fn advance(s: &mut [Val], l: &Me, la: &Arms, v: f64, rnd: &mut impl FnMut() -> f64, paths: Option<&Paths>) -> Result<Option<f64>, Stop> {
    let t = v * 0.33;
    if is(s, l.killing) {
        let left = crate::conv::f64_to_i32(s[l.killing_left].as_i32() as f64 - v / 3.0);
        s[l.killing_left] = Val::int(left);
        if left < 0 {
            s[l.killing] = Val::FALSE;
        }
    }
    if !(is(s, l.poisoned) || is(s, l.whiteout) || is(s, l.frozen) || is(s, l.slowed)) {
        sub(s, l.bar_left, 1.0);
    }
    let mut hp = enumber_value(s[l.hp]).ok_or(Stop::Other)?;
    let mut hurt = None;
    if is(s, l.poisoned) {
        let d = t * n(s, l.poison_dmg);
        if add(s, l.poison_sum, d) >= 10000.0 && !is(s, l.achi414) {
            return Err(Stop::Other);
        }
        hp = units_port::enumber_after(s[l.hp], hp - d).ok_or(Stop::Other)?;
        if hp < 1.0 {
            return Err(Stop::Other);
        }
        sub(s, l.poison_left, t);
        hurt = Some(d);
    }
    for (on, left) in [(l.whiteout, l.whiteout_left), (l.bleeding, l.bleeding_left), (l.frozen, l.freeze_left)] {
        if is(s, on) {
            sub(s, left, t);
        }
    }
    if is(s, l.stunned) && sub(s, l.stun_left, t) < 1.0 {
        s[l.stunned] = Val::FALSE;
    }
    if is(s, l.shrined) && sub(s, l.shrine_left, t) < 0.0 {
        s[l.shrined] = Val::FALSE;
    }
    if !is(s, l.frozen) && !is(s, l.shrined) && !is(s, l.stunned) {
        moves(s, l, v, t, rnd, paths)?;
        if !is(s, l.swarmling) {
            arms(s, la).ok_or(Stop::Other)?;
        }
    }
    s[l.hp_sort] = raw(hp);
    s[l.armor_sort] = raw(enumber_value(s[l.armor]).ok_or(Stop::Other)?);
    Ok(hurt)
}

/// Walking, turning and swinging the arms.
#[inline(always)]
fn moves(s: &mut [Val], l: &Me, v: f64, t: f64, rnd: &mut impl FnMut() -> f64, paths: Option<&Paths>) -> Result<(), Stop> {
    let giant = is(s, l.giant);
    if !giant {
        let fast_first = is(s, l.fast_first);
        match s[l.phase].as_i32() {
            0 => {
                if sub(s, l.smp1, v) < 0.0 {
                    s[l.phase] = Val::int(1);
                    s[l.speed_mod] = raw(rnd() * 0.25 + if fast_first { 1.0 } else { 0.75 });
                }
            }
            1 => {
                if sub(s, l.smp2, v) < 0.0 {
                    s[l.phase] = Val::int(2);
                    s[l.speed_mod] = raw(1.0);
                }
            }
            2 => {
                sub(s, l.smp3, v);
                // (the first timer, as the game has it)
                if n(s, l.smp1) < 0.0 {
                    s[l.phase] = Val::int(3);
                    s[l.speed_mod] = raw(rnd() * 0.25 + if fast_first { 0.75 } else { 1.0 });
                }
            }
            3 => {
                if sub(s, l.smp4, v) < 0.0 {
                    s[l.phase] = Val::int(4);
                    s[l.speed_mod] = raw(1.0);
                }
            }
            _ => {}
        }
    }
    if sub(s, l.closing_left, v) < 0.0 {
        let closing = !is(s, l.closing);
        s[l.closing] = Val::bool(closing);
        let r = rnd();
        s[l.closing_left] = raw(if closing { r * 20.0 + 20.0 } else { r * 50.0 + 100.0 });
    }
    if is(s, l.slowed) {
        sub(s, l.slow_left, t);
    }
    if is(s, l.swarmling) {
        let time = n(s, l.jitter_time);
        s[l.jitter_time] = raw(time + 1.0);
        if jitters(time, rnd()) {
            s[l.jitter_x] = raw(rnd() * 1.0 - 0.5);
            s[l.jitter_y] = raw(rnd() * 1.0 - 0.5);
        }
    } else {
        let (a, b) = match (giant, is(s, l.asym)) {
            (true, true) => (0.035, 0.026),
            (true, false) => (0.035, 0.035),
            (false, true) => (0.17, 0.21),
            (false, false) => (0.18, 0.18),
        };
        add(s, l.motion1, a * v);
        add(s, l.motion2, b * v);
        if is(s, l.ticking) {
            wrap(s, l.motion1, PI);
            wrap(s, l.motion2, PI);
        }
        wrap(s, l.motion1, TWO_PI);
        wrap(s, l.motion2, TWO_PI);
        let steps = [(l.step0, l.by0), (l.step1, l.by1), (l.step2, l.by2), (l.step3, l.by3)];
        for &(step, by) in &steps[..if giant { 4 } else { 2 }] {
            let d = n(s, by) * v;
            add(s, step, d);
            wrap(s, step, TWO_PI);
        }
    }
    if is(s, l.turning1) {
        if rnd() > 0.66 {
            turned(s, l);
        } else {
            s[l.turning1] = Val::FALSE;
            s[l.turning2] = Val::TRUE;
        }
    } else if is(s, l.turning2) {
        if rnd() > 0.5 {
            turned(s, l);
        } else {
            s[l.turning2] = Val::FALSE;
            s[l.turning3] = Val::TRUE;
        }
    } else if is(s, l.turning3) {
        turned(s, l);
    }
    let mut k = 0;
    while (k as f64) < v {
        let (dx, dy, p) = stride(s, l, giant, n(s, l.giant_phase));
        if giant {
            s[l.giant_phase] = raw(p);
        }
        let (x, y) = (add(s, l.x, dx), add(s, l.y, dy));
        if checks(n(s, l.distance), k) {
            let sector = sector_at(x, y);
            if sector as f64 == n(s, l.next) {
                if sector == s[l.target_id].as_i32() {
                    return Err(Stop::Target);
                }
                paths.and_then(|p| enters(s, l, sector, rnd, p)).ok_or(Stop::Other)?;
            }
        }
        k += 1;
    }
    Ok(())
}

/// The body's frame of a direction (0 to 63).
#[inline(always)]
fn body_frame(angle: f64) -> Val {
    let f = 33.0 + libm::floor(0.0 + ((angle + PI) / (PI + PI)) * 63.99);
    Val::int(crate::conv::f64_to_i32(f) & 63)
}

/// adjustBodyRotationAfterTurning()
fn turned(s: &mut [Val], l: &Me) {
    s[l.turning3] = Val::FALSE;
    s[l.turning2] = Val::FALSE;
    s[l.turning1] = Val::FALSE;
    s[l.body_frame] = body_frame(n(s, l.angle));
    if !is(s, l.swarmling) {
        head_arms(s, l);
    }
}

/// adjustHeadArmPositions()
fn head_arms(s: &mut [Val], l: &Me) {
    let a = (((s[l.body_frame].as_i32() as f64 * 360.0) / 64.0) * PI) / 180.0;
    let (i, c) = sin_cos(a);
    let head = n(s, l.head_base);
    s[l.head_x] = raw(head * c + (0.0 * -1.0) * i);
    s[l.head_y] = raw(head * i + 0.0 * c);
    let elbows = [(l.bx0, l.by_0, l.rx0, l.ry0), (l.bx1, l.by_1, l.rx1, l.ry1), (l.bx2, l.by_2, l.rx2, l.ry2), (l.bx3, l.by_3, l.rx3, l.ry3)];
    for &(bx, by, rx, ry) in &elbows[..if is(s, l.giant) { 4 } else { 2 }] {
        let (x, y) = (n(s, bx), n(s, by));
        s[rx] = raw(x * c + (y * -1.0) * i);
        s[ry] = raw(x * i + y * c);
    }
}

/// A sector on the way entered: getNextPatrolSector() with what it calls.
/// None: not possible here.
fn enters(s: &mut [Val], l: &Me, sector: i32, rnd: &mut impl FnMut() -> f64, p: &Paths) -> Option<()> {
    s[l.sector] = raw(sector as f64);
    let (x, y) = (n(s, l.x), n(s, l.y));
    if x < 0.0 || y < 0.0 || x > 1680.0 || y > 1064.0 {
        return Some(());
    }
    let ways = ways(p, s[l.target], sector)?;
    let next = num(*ways.get(way(rnd(), ways.len()))?)?;
    s[l.next] = raw(next);
    s[l.distance] = raw(num(*p.distances.get(usize::try_from(sector).ok()?)?)? * 10000.0 + 100.0);
    let (left, top) = ((next % 60.0) * 28.0, libm::floor(next / 60.0) * 28.0);
    let (nx, ny) = if next != s[l.target_id].as_i32() as f64 {
        let nx = ((left + 14.0) + rnd() * 10.0) - 5.0;
        (nx, ((top + 14.0) + rnd() * 10.0) - 5.0)
    } else {
        (left + 25.0, top + 25.0)
    };
    s[l.near_x] = raw(nx);
    s[l.near_y] = raw(ny);
    // adjustBodyRotationToNextSector()
    s[l.turning1] = Val::TRUE;
    let old = n(s, l.angle);
    let old = if old.is_nan() { 0.0 } else { old };
    let new = atan2(ny - y, nx - x);
    s[l.angle] = raw(new);
    let ((sin_old, cos_old), (sin_new, cos_new)) = (sin_cos(old), sin_cos(new));
    s[l.body_frame] = body_frame(atan2(sin_old + sin_new, cos_old + cos_new));
    // adjustSpeedCosSin()
    let mult = ((n(s, l.speed) * n(s, l.orblet_mult)) * n(s, l.snow_mult)) * if is(s, l.whiteout) { 0.4 } else { 1.0 };
    s[l.speed_mult] = raw(mult);
    let speed = n(s, l.speed_mod) * mult;
    s[l.speed_cos] = raw(speed * cos_new);
    s[l.speed_sin] = raw(speed * sin_new);
    if !is(s, l.swarmling) {
        head_arms(s, l);
        let f = ((96.0 + s[l.body_frame].as_i32() as f64) + libm::floor(rnd() * 8.99)) - 4.0;
        s[l.head_frame] = Val::int(crate::conv::f64_to_i32(f) & 63);
    }
    Some(())
}

// ------------------------------------------------------------------ the batch

/// monsters given to a thread at a time
const PIECE: usize = 128;
/// how many to look at after an EVENT (more each time none comes)
const AFTER_EVENT: usize = 32;

#[derive(Default)]
struct Ahead {
    /// the monsters whose frame is done; those before `next` were called
    done: Vec<Val>,
    next: usize,
    /// where in the list the next batch is expected to start
    at: usize,
    /// the most monsters to look at for it
    most: usize,
    // (kept for their memory)
    kinds: Vec<u8>,
    /// the sector entered (ENTERS)
    sectors: Vec<i32>,
    first: Vec<u32>,
    draws: Vec<f64>,
    copy: Vec<Val>,
}

thread_local! {
    static AHEAD: RefCell<Ahead> = RefCell::default();
}

/// The monsters' frame is over: none is ahead of its call.
pub(super) fn frame_done() {
    AHEAD.with(|a| {
        let mut a = a.borrow_mut();
        a.done.clear();
        a.next = 0;
    });
}

/// Monster.doEnterFrame(speedMultiplier). (Its only caller, IngameCore's
/// loop over monstersOnScene, does not look at what it returns.)
pub(super) unsafe extern "C" fn enter_frame(env: u64, this: u64, argc: u64, argv: *const u64) -> u64 {
    if argc == 1 {
        if let Some(v) = num(Val(*argv)).filter(|v| *v > 0.0) {
            let done = AHEAD.with(|a| {
                let a = &mut *a.try_borrow_mut().ok()?;
                if a.done.get(a.next).is_some_and(|m| m.0 == this) {
                    a.next += 1;
                    // (all that is left is the caller's look at the objects)
                    if let Some(m) = a.done.get(a.next + 12) {
                        soon(m.obj_ptr());
                    }
                    return Some(abi::FALSE);
                }
                // SAFETY: called with arguments this method was called with
                a.start(Val(this), v, &|m| unsafe { orig(ENTER_FRAME)(env, m.0, argc, argv) })
            });
            if let Some(r) = done {
                return r;
            }
        }
    }
    orig(ENTER_FRAME)(env, this, argc, argv)
}

/// Have what is at `p` brought near: it is read soon.
#[inline(always)]
fn soon<T>(p: *const T) {
    #[cfg(target_arch = "x86_64")]
    // SAFETY: a prefetch reads nothing: any address will do
    unsafe {
        use std::arch::x86_64::{_mm_prefetch, _MM_HINT_T0};
        _mm_prefetch::<_MM_HINT_T0>(p as *const i8);
    }
    #[cfg(not(target_arch = "x86_64"))]
    let _ = p;
}

/// Before monster `i` of `list` is done: bring the ones after it near (they
/// are all over the memory, and most of the time went into waiting for
/// it): the object, then the first `slots` slots, then the hit points and
/// the armor if `numbers`.
#[inline(always)]
fn soon_after(list: &[Val], i: usize, l: &Me, slots: usize, numbers: bool) {
    let obj = |k: usize| list.get(i + k).and_then(|m| m.as_obj());
    if let Some(m) = list.get(i + 8).filter(|m| m.is_obj()) {
        soon(m.obj_ptr());
    }
    if let Some(o) = obj(5) {
        o.slots.iter().take(slots).step_by(8).for_each(|s| soon(s));
    }
    if numbers {
        for (k, inside) in [(3, false), (1, true)] {
            let Some(o) = obj(k) else { continue };
            for v in [l.hp, l.armor].iter().filter_map(|&at| o.slots.get(at)?.as_obj()) {
                if inside {
                    soon(v.slots.as_ptr());
                } else {
                    soon(v as *const Obj);
                }
            }
        }
    }
}

impl Ahead {
    /// Do `this` and as many of the monsters after it as possible, by
    /// `translated` where needed; what the call returns. None: not even
    /// `this` was done (nothing was changed).
    fn start(&mut self, this: Val, v: f64, translated: &dyn Fn(Val) -> u64) -> Option<u64> {
        self.done.clear();
        self.next = 0;
        let l = ME.get(this.as_obj()?.class, MONSTER_NAME, Me::resolve)?;
        let la = ARMS.get(this.as_obj()?.class, MONSTER_NAME, Arms::resolve)?;
        let core = gv("ingameCore").ok()?;
        let all = items(get_field(core, "monstersOnScene").ok()?)?;
        let same = |m: &Val| m.0 == this.0;
        let at = if same(all.first()?) {
            self.most = usize::MAX;
            0
        } else {
            // (monsters may have left the list since)
            let from = self.at.min(all.len());
            all[from..].iter().position(same).map(|i| i + from).or_else(|| all.iter().position(same))?
        };
        self.at = at + 1;
        let list = &all[at..];
        let list = &list[..list.len().min(self.most)];
        // (from here on the copy is used: the translated method might change the list)
        self.done.extend_from_slice(list);
        let list = &self.done[..];
        let len = all.len();

        // what comes (this only reads)
        let paths = Paths::new(core);
        self.kinds.clear();
        self.kinds.resize(list.len(), EVENT);
        self.sectors.clear();
        self.sectors.resize(list.len(), 0);
        let sectors = pool::SharedMut(self.sectors.as_mut_ptr());
        pool::par_chunks(&mut self.kinds, PIECE, &|from, kinds| {
            // SAFETY: as long as `kinds`, and the pieces do not overlap
            let sectors = unsafe { sectors.slice(from, kinds.len()) };
            for (i, ((k, at), m)) in kinds.iter_mut().zip(sectors).zip(&list[from..]).enumerate() {
                soon_after(list, from + i, l, 48, false);
                if let Some(o) = m.as_obj() {
                    if ME.get(o.class, MONSTER_NAME, Me::resolve).is_some() {
                        *k = look(&o.slots, l, v, paths.as_ref());
                        *at = n(&o.slots, l.next) as i32;
                    }
                }
            }
        });
        let mut count = self.kinds.iter().position(|&k| k == EVENT).unwrap_or(list.len());

        // in order: the random numbers, and the monsters that need it
        self.draws.clear();
        self.first.clear();
        let stats = gv("ingameStats").ok()?;
        let mut hurt = Hurt { stats, sum: None };
        num(get_field(stats, "damageDealt").ok()?)?;
        let mut world = paths.map(|paths| World { core, paths, aimed_at: None });
        let mut result = abi::FALSE;
        for i in 0..count {
            self.first.push(self.draws.len() as u32);
            let kind = self.kinds[i];
            if kind < ENDS {
                self.draws.extend((0..kind & DRAWS).map(|_| math::random()));
                if kind & SWARMLING != 0 {
                    let r = math::random();
                    self.draws.push(r);
                    if jitters(n(&list[i].as_obj()?.slots, l.jitter_time), r) {
                        self.draws.extend([math::random(), math::random()]);
                    }
                }
                if kind & TURNS != 0 {
                    self.draws.push(math::random());
                }
                if let (true, Some(p)) = (kind & ENTERS != 0, &paths) {
                    p.draws_to_enter(self.sectors[i], kind & SWARMLING != 0, &mut self.draws);
                }
                continue;
            }
            let s = &mut list[i].as_obj()?.slots;
            if kind == ENDS {
                hurt.tell();
                result = translated(list[i]);
                // (all as planned: the list is as it was)
                if result != abi::EXC && get_field(core, "monstersOnScene").ok().and_then(items).is_some_and(|l| l.len() == len) {
                    continue;
                }
                count = i + 1;
                break;
            }
            let rng = math::rng_state();
            self.copy.clear();
            self.copy.extend_from_slice(s);
            let stop = match advance(s, l, la, v, &mut math::random, paths.as_ref()) {
                Ok(d) => {
                    if let Some(d) = d {
                        hurt.add(d);
                        units_port::enumber_minus(s[l.hp], d);
                    }
                    if !s[l.orblet].is_nullish() && !is(s, l.frozen) && !is(s, l.shrined) && !is(s, l.stunned) {
                        // (Numbers: it cannot fail)
                        let _ = set_field(s[l.orblet], "x", s[l.x]);
                        let _ = set_field(s[l.orblet], "y", s[l.y]);
                    }
                    continue;
                }
                Err(stop) => stop,
            };
            // an EVENT after all
            s.copy_from_slice(&self.copy);
            math::set_rng_state(rng);
            count = i;
            if matches!(stop, Stop::Target) && world.as_mut().and_then(|w| w.banished_quietly(list[i], s, l)) == Some(true) {
                hurt.tell();
                result = translated(list[i]);
                count = i + 1;
                let as_before = result != abi::EXC && get_field(core, "monstersOnScene").ok().and_then(items).is_some_and(|l| l.len() == len);
                if as_before {
                    count = self.kinds[i..].iter().position(|&k| k == EVENT).map_or(list.len(), |k| i + k);
                    continue;
                }
            }
            break;
        }
        hurt.tell();

        // the others, each with its random numbers
        let (kinds, first, draws) = (&self.kinds[..count], &self.first, &self.draws);
        pool::par_for(count, PIECE, &|range| {
            for i in range {
                soon_after(list, i, l, 104, true);
                if kinds[i] >= ENDS {
                    continue;
                }
                let Some(o) = list[i].as_obj() else { continue };
                let end = first.get(i + 1).map_or(draws.len(), |&e| e as usize);
                let mut mine = draws[first[i] as usize..end].iter();
                let mut short = false;
                let r = advance(&mut o.slots, l, la, v, &mut || mine.next().copied().unwrap_or_else(|| {
                    short = true;
                    0.0
                }), paths.as_ref());
                // `look` was right about it? (GCFW_FAST_WHY tells)
                if short || mine.next().is_some() || !matches!(r, Ok(None)) {
                    why("Monster.doEnterFrame: NOT AS FORESEEN");
                }
            }
        });

        self.most = if count < list.len() { AFTER_EVENT } else { self.most.saturating_mul(4) };
        self.done.truncate(count);
        self.next = 1;
        self.at = at + count + usize::from(count == 0);
        (count > 0).then_some(result)
    }
}

/// IngameStats.damageDealt, added to in order.
struct Hurt {
    stats: Val,
    sum: Option<f64>,
}

impl Hurt {
    fn add(&mut self, d: f64) {
        if self.sum.is_none() {
            self.sum = get_field(self.stats, "damageDealt").ok().and_then(num);
        }
        self.sum = self.sum.map(|x| x + d);
    }

    /// Write it back.
    fn tell(&mut self) {
        if let Some(x) = self.sum.take() {
            // (a Number: it cannot fail)
            let _ = set_field(self.stats, "damageDealt", raw(x));
        }
    }
}
