//! Hot methods of the monsters and towers.

use super::*;

const MONSTER_NAME: &str = "com.giab.games.gcfw.entity::Monster";

/// ENumber.g()
pub(super) unsafe extern "C" fn enumber_g(env: u64, this: u64, argc: u64, argv: *const u64) -> u64 {
    match enumber_value(Val(this)) {
        Some(x) => raw(x).0,
        None => orig(ENUMBER_G)(env, this, argc, argv),
    }
}

// ------------------------------------------------------------------ Monster.adjustArmFrames

layout! {
    Arms {
        x: "x", abi::K_NUMBER;
        y: "y", abi::K_NUMBER;
        angle: "motionAngle", abi::K_NUMBER;
        closing: "isClosingArms", abi::K_BOOLEAN;
        giant: "isGiant", abi::K_BOOLEAN;
        motion1: "elbowMotionAngle1", abi::K_NUMBER;
        motion2: "elbowMotionAngle2", abi::K_NUMBER;
        step0: "lowerArmMotionStep0", abi::K_NUMBER;
        step1: "lowerArmMotionStep1", abi::K_NUMBER;
        step2: "lowerArmMotionStep2", abi::K_NUMBER;
        step3: "lowerArmMotionStep3", abi::K_NUMBER;
        rx0: "elbowRotatedBasePosX0", abi::K_NUMBER;
        ry0: "elbowRotatedBasePosY0", abi::K_NUMBER;
        rx1: "elbowRotatedBasePosX1", abi::K_NUMBER;
        ry1: "elbowRotatedBasePosY1", abi::K_NUMBER;
        rx2: "elbowRotatedBasePosX2", abi::K_NUMBER;
        ry2: "elbowRotatedBasePosY2", abi::K_NUMBER;
        rx3: "elbowRotatedBasePosX3", abi::K_NUMBER;
        ry3: "elbowRotatedBasePosY3", abi::K_NUMBER;
        ex0: "elbowActualPosX0", abi::K_NUMBER;
        ey0: "elbowActualPosY0", abi::K_NUMBER;
        ex1: "elbowActualPosX1", abi::K_NUMBER;
        ey1: "elbowActualPosY1", abi::K_NUMBER;
        ex2: "elbowActualPosX2", abi::K_NUMBER;
        ey2: "elbowActualPosY2", abi::K_NUMBER;
        ex3: "elbowActualPosX3", abi::K_NUMBER;
        ey3: "elbowActualPosY3", abi::K_NUMBER;
        arm0: "armBlitFrame0", abi::K_NUMBER;
        arm1: "armBlitFrame1", abi::K_NUMBER;
        arm2: "armBlitFrame2", abi::K_NUMBER;
        arm3: "armBlitFrame3", abi::K_NUMBER;
        low0: "lowerArmBlitFrame0", abi::K_NUMBER;
        low1: "lowerArmBlitFrame1", abi::K_NUMBER;
        low2: "lowerArmBlitFrame2", abi::K_NUMBER;
        low3: "lowerArmBlitFrame3", abi::K_NUMBER;
    }
    statics {}
}
static ARMS: LayoutCell<Arms> = LayoutCell::new();

/// Monster.adjustArmFrames(): where the elbows are and which frames of the
/// arm sheets show them.
pub(super) unsafe extern "C" fn adjust_arm_frames(env: u64, this: u64, argc: u64, argv: *const u64) -> u64 {
    if arms(Val(this)).is_some() {
        return abi::UNDEFINED;
    }
    why("adjustArmFrames");
    orig(ADJUST_ARMS)(env, this, argc, argv)
}

fn arms(this: Val) -> Option<()> {
    let o = this.as_obj()?;
    let l = ARMS.get(o.class, MONSTER_NAME, Arms::resolve)?;
    let s = &mut o.slots;
    let giant = boolean(s[l.giant])?;
    let closing = boolean(s[l.closing])?;
    // (all the numbers read are Number slots: read before any is written)
    let r = |k: usize| dbl(s[k]);
    let (x, y, a) = (r(l.x)?, r(l.y)?, r(l.angle)?);
    let (mut m1, mut m2) = (r(l.motion1)?, r(l.motion2)?);
    let mut step = [r(l.step0)?, r(l.step1)?, r(l.step2)?, r(l.step3)?];
    let b = [(r(l.rx0)?, r(l.ry0)?), (r(l.rx1)?, r(l.ry1)?), (r(l.rx2)?, r(l.ry2)?), (r(l.rx3)?, r(l.ry3)?)];
    if closing {
        (m1, m2, step) = (0.0, 0.0, [0.0; 4]);
        for k in [l.motion1, l.motion2, l.step0, l.step1, l.step2, l.step3] {
            s[k] = raw(0.0);
        }
    }
    const RANGE: f64 = 63.99 - 0.0;
    // the frame of an angle, `first` + 0..63
    let frame = |first: f64, angle: f64| -> Val {
        let f = first + libm::floor(0.0 + ((angle + PI) / (PI + PI)) * RANGE);
        raw((crate::conv::f64_to_i32(f) & 63) as f64)
    };
    let upper = |ex: f64, ey: f64| frame(1.0, atan2(ey - y, ex - x));
    let swing = PI / 12.0;
    let e0 = (x + b[0].0) + 2.0 * cos((PI - m1) + a);
    let f0 = (y + b[0].1) - 2.0 * sin((PI - m1) + a);
    let e1 = (x + b[1].0) + 2.0 * cos(m2 + a);
    let f1 = (y + b[1].1) - 2.0 * sin(m2 + a);
    s[l.ex0] = raw(e0);
    s[l.ey0] = raw(f0);
    s[l.ex1] = raw(e1);
    s[l.ey1] = raw(f1);
    s[l.arm0] = upper(e0, f0);
    s[l.arm1] = upper(e1, f1);
    s[l.low0] = frame(97.0, (a + swing) + swing * sin(step[0]));
    s[l.low1] = frame(97.0, (a - swing) + swing * sin(step[1]));
    if giant {
        let e2 = (x + b[2].0) + 4.0 * cos((PI - m2) + a);
        let f2 = (y + b[2].1) + 4.0 * sin((PI - m2) + a);
        let e3 = (x + b[3].0) + 4.0 * cos(m1 + a);
        let f3 = (y + b[3].1) + 4.0 * sin(m1 + a);
        s[l.ex2] = raw(e2);
        s[l.ey2] = raw(f2);
        s[l.ex3] = raw(e3);
        s[l.ey3] = raw(f3);
        s[l.arm2] = upper(e2, f2);
        s[l.arm3] = upper(e3, f3);
        s[l.low2] = frame(97.0, (a + swing) + swing * sin(step[2]));
        s[l.low3] = frame(97.0, (a - swing) + swing * sin(step[3]));
    }
    Some(())
}

// ------------------------------------------------------------------ Tower.tryToFindCreatureTarget

layout! {
    Target {
        x: "x", abi::K_NUMBER;
        y: "y", abi::K_NUMBER;
        killing: "isKillingShotOnTheWay", abi::K_BOOLEAN;
    }
    statics {}
}
static TARGET: LayoutCell<Target> = LayoutCell::new();

/// Tower.tryToFindCreatureTarget(isTrap): pick a target among the monsters
/// in range, by the gem's target priority.
pub(super) unsafe extern "C" fn find_target(env: u64, this: u64, argc: u64, argv: *const u64) -> u64 {
    if argc >= 1 {
        if let Some(r) = boolean(Val(*argv)).and_then(|trap| target(Val(this), trap)) {
            return ret(r);
        }
    }
    why("tryToFindCreatureTarget");
    orig(FIND_TARGET)(env, this, argc, argv)
}

/// The enemies looked at when no monster is in range.
const OTHERS: [&str; 10] = ["specters", "wizardHunters", "wallBreakers", "guardians", "shadows", "spires", "wraiths", "apparitions", "swarmQueens", "gateKeeperFangs"];

/// None (nothing done: everything up to the choice only reads) when other
/// enemies than monsters may be the target, or anything is unexpected.
fn target(this: Val, trap: bool) -> Option<RF<Val>> {
    let get = |o: Val, n: &str| get_field(o, n).ok();
    let core = gv("ingameCore").ok()?;
    if !items(get(core, "shadowProjectiles")?)?.is_empty() {
        return None;
    }
    let gem = get(this, "insertedGem")?;
    let r = enumber_value(get(get(gem, if trap { "sd5_EnhancedOrTrapOrLantern" } else { "sd4_IntensityMod" })?, "range")?)?;
    let r2 = r * r;
    let (tx, ty) = (num(get(this, "x")?)?, num(get(this, "y")?)?);
    let mut found = Vec::new();
    for &v in items(get(core, "monstersOnScene")?)? {
        let o = v.as_obj()?;
        let l = TARGET.get(o.class, MONSTER_NAME, Target::resolve)?;
        let s = &o.slots;
        let (dx, dy) = (dbl(s[l.x])? - tx, dbl(s[l.y])? - ty);
        if r2 > dx * dx + dy * dy && !boolean(s[l.killing])? {
            found.push(v);
        }
    }
    let ids = class_named("TargetPriorityId")?;
    let prio = get(gem, "targetPriority")?;
    let mut case = 8;
    for (k, name) in ["STRUCTURE", "NEAREST_TO_ORB", "HIGHEST_BANISHMENT_COST_SPECIAL", "LEAST_HIT_POINTS", "RANDOM", "GIANTS", "SWARMLINGS", "SHIELDED_HIGHEST_ARMOR"].iter().enumerate() {
        if crate::conv::strict_equals(get(ids, name)?, prio) {
            case = k;
            break;
        }
    }
    if case == 2 || case == 8 || found.is_empty() {
        for list in OTHERS {
            if !items(get(core, list)?)?.is_empty() {
                return None;
            }
        }
        if !get(core, "gateKeeper")?.is_nullish() {
            return None;
        }
    }
    if found.is_empty() {
        return Some(Ok(Val::UNDEF));
    }
    let arr = class_named("Array")?;
    let (numeric, descending) = (get(arr, "NUMERIC")?, get(arr, "DESCENDING")?);
    if !numeric.is_int() || !descending.is_int() {
        return None;
    }
    let down = Val::int(numeric.as_i32() | descending.as_i32());
    Some((|| {
        set_field(this, "isTargetMarkableForDeath", Val::TRUE)?;
        let count = found.len();
        let v = Val::obj(crate::vm::vm().new_array(found));
        let array = |a: Vec<Val>| Val::obj(crate::vm::vm().new_array(a));
        let s = |t: &str| Val::str(crate::vm::vm().intern(t));
        let sort = |names: &[&str], how: Val| call_on(v, "sortOn", &[array(names.iter().map(|n| s(n)).collect()), how]);
        let mut at = raw(0.0);
        match case {
            0 | 1 => sort(&["distanceFromOrb"], numeric)?,
            2 => sort(&["specTargetValue"], down)?,
            3 => sort(&["hpForSorting"], numeric)?,
            4 => {
                at = raw(libm::floor(crate::builtins::math::random() * count as f64 - 0.01));
                Val::UNDEF
            }
            5 => sort(&["isGiantForSorting", "distanceFromOrb"], array(vec![down, numeric]))?,
            6 => sort(&["isSwarmlingForSorting", "distanceFromOrb"], array(vec![down, numeric]))?,
            7 => sort(&["shield", "armorLevelForSorting"], array(vec![down, down]))?,
            _ => return Ok(Val::UNDEF),
        };
        let t = props::get_rt(v, &NsSpec::One(NS_PUBLIC), at)?;
        set_field(this, "target", t)?;
        Ok(Val::UNDEF)
    })())
}
