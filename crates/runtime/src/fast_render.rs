//! IngameRenderer.renderMonsters and IngameRenderer2.renderHealthBars.
//!
//! Both only draw: they read the monsters and make copyPixels calls into
//! the battlefield's bitmaps. Here everything is read first (on the render
//! pool; nothing is changed by it), so anything unexpected leaves the whole
//! call to the translated method. Then the same copies are made in the same
//! order; when the bitmap is redrawn from its log on the GPU they go into
//! the log together (bitmapdata::Batch).

use std::sync::atomic::{AtomicBool, Ordering};

use super::*;
use crate::flash::bitmapdata::{self as bd, Batch, Draw, Prepped};
use crate::render::pool;

const MONSTER_NAME: &str = "com.giab.games.gcfw.entity::Monster";
const MEAT_NAME: &str = "com.giab.games.gcfw.entity::MeatChunk";

/// monsters read by a thread at a time
const PIECE: usize = 256;

layout! {
    Mon {
        can_render: "_canRender", abi::K_BOOLEAN;
        x: "x", abi::K_NUMBER;
        y: "y", abi::K_NUMBER;
        sector: "currentSector", abi::K_NUMBER;
        body_frame: "bodyBlittingFrame", abi::K_INT;
        is_dark: "isDark", abi::K_BOOLEAN;
        is_frozen: "isFrozen", abi::K_BOOLEAN;
        is_whiteout: "isInWhiteout", abi::K_BOOLEAN;
        is_snowy: "isFromSnowyPit", abi::K_BOOLEAN;
        shield: "shield", abi::K_INT;
        aura1: "banishmentManaBurnRatio", abi::K_NUMBER;
        aura2: "whenKilledResocketTowersRange", abi::K_INT;
        aura3: "whenKilledHealOthersHp", abi::K_NUMBER;
        aura4: "whenKilledSpawnHp", abi::K_NUMBER;
        aura5: "whenKilledBeaconSummonHp", abi::K_NUMBER;
        s_body: "idMbpSwarmlingBody", abi::K_INT;
        s_dx: "swarmlingBodyDiffX", abi::K_NUMBER;
        s_dy: "swarmlingBodyDiffY", abi::K_NUMBER;
        r_body: "idMbpReaverBody", abi::K_INT;
        r_head: "idMbpReaverHead", abi::K_INT;
        r_lower_l: "idMbpReaverArmLowerLeft", abi::K_INT;
        r_lower_r: "idMbpReaverArmLowerRight", abi::K_INT;
        r_upper_l: "idMbpReaverArmUpperLeft", abi::K_INT;
        r_upper_r: "idMbpReaverArmUpperRight", abi::K_INT;
        long_body: "longBodyDist", abi::K_NUMBER;
        motion_angle: "motionAngle", abi::K_NUMBER;
        head_frame: "headBlittingFrame", abi::K_INT;
        head_x: "headPosX", abi::K_NUMBER;
        head_y: "headPosY", abi::K_NUMBER;
        g_body_lower: "idMbpGiantBodyLower", abi::K_INT;
        g_body_upper: "idMbpGiantBodyUpper", abi::K_INT;
        g_lower1: "idMbpGiantArmLower1", abi::K_INT;
        g_lower2: "idMbpGiantArmLower2", abi::K_INT;
        g_upper1: "idMbpGiantArmUpper1", abi::K_INT;
        g_upper2: "idMbpGiantArmUpper2", abi::K_INT;
        g_head: "idMbpGiantHead", abi::K_INT;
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
        bar_time: "healthBarTimeLeft", abi::K_NUMBER;
        hp: "hp", abi::K_OBJECT;
        hp_max: "hpMax", abi::K_OBJECT;
        icons: "healthBarIconIds", abi::K_OBJECT;
        icon_xs: "healthBarIconXs", abi::K_OBJECT;
    }
    statics {}
}

layout! {
    Meat {
        can_render: "_canRender", abi::K_BOOLEAN;
        x: "x", abi::K_NUMBER;
        y: "y", abi::K_NUMBER;
        sheet: "sheetId", abi::K_INT;
        frame: "blitFrame", abi::K_INT;
        is_frozen: "isFrozen", abi::K_BOOLEAN;
    }
    statics {}
}

static MON: LayoutCell<Mon> = LayoutCell::new();
static MEAT: LayoutCell<Meat> = LayoutCell::new();

// ------------------------------------------------------------------ reading

/// An array index, as the runtime turns a value into one.
#[inline(always)]
fn idx(v: Val) -> Option<usize> {
    if v.is_int() {
        return usize::try_from(v.as_i32()).ok();
    }
    let d = dbl(v)?;
    (d >= 0.0 && d < 4294967295.0 && d == d.trunc()).then_some(d as usize)
}

/// A Point's x and y.
#[inline(always)]
fn point(v: Val) -> Option<(f64, f64)> {
    let o = v.as_obj()?;
    if o.class != crate::flash::cls().point {
        return None;
    }
    Some((dbl(*o.slots.first()?)?, dbl(*o.slots.get(1)?)?))
}

/// A Rectangle's x, y, width and height.
#[inline(always)]
fn rect(v: Val) -> Option<(f64, f64, f64, f64)> {
    let o = v.as_obj()?;
    if o.class != crate::flash::cls().rectangle {
        return None;
    }
    let s = o.slots.get(..4)?;
    Some((dbl(s[0])?, dbl(s[1])?, dbl(s[2])?, dbl(s[3])?))
}

fn bitmap(v: Val) -> Option<Val> {
    bd::bmp_q(v).ok().map(|_| v)
}

fn get(o: Val, name: &str) -> Option<Val> {
    get_field(o, name).ok()
}

fn flag(o: Val, name: &str) -> Option<bool> {
    boolean(get(o, name)?)
}

/// Sprite sheets by sheet and frame: the bitmap, the frame's rectangle and
/// its base point.
#[derive(Clone, Copy)]
struct Sheets {
    bmps: &'static [Val],
    rects: &'static [Val],
    bases: &'static [Val],
}

struct Sprite {
    src: Val,
    rect: (f64, f64, f64, f64),
    base: (f64, f64),
}

impl Sheets {
    fn of(bank: Val, bmps: &str, rects: &str, bases: &str) -> Option<Sheets> {
        Some(Sheets { bmps: items(get(bank, bmps)?)?, rects: items(get(bank, rects)?)?, bases: items(get(bank, bases)?)? })
    }

    #[inline(always)]
    fn sprite(&self, sheet: usize, frame: usize) -> Option<Sprite> {
        let r = *items(*self.rects.get(sheet)?)?.get(frame)?;
        let b = *items(*self.bases.get(sheet)?)?.get(frame)?;
        let src = *self.bmps.get(sheet)?;
        if !src.is_obj() {
            return None;
        }
        Some(Sprite { src, rect: rect(r)?, base: point(b)? })
    }
}

/// dst.copyPixels(src, rect, at, null, null, true)
#[inline(always)]
fn plain(out: &mut Vec<Draw>, s: &Sprite, at: (f64, f64)) {
    out.push(Draw { src: s.src, rect: s.rect, at, alpha: Val::NULL, apt: (0.0, 0.0) });
}

/// dst.copyPixels(plate, rect, at, src, rect's corner, true)
#[inline(always)]
fn plated(out: &mut Vec<Draw>, plate: Val, s: &Sprite, at: (f64, f64)) {
    out.push(Draw { src: plate, rect: s.rect, at, alpha: s.src, apt: (s.rect.0, s.rect.1) });
}

/// A bitmap drawn whole at a monster (its shield).
#[derive(Clone, Copy)]
struct Stamp {
    src: Val,
    rect: (f64, f64, f64, f64),
}

impl Stamp {
    fn of(c: Val, bmp: &str, r: &str) -> Option<Stamp> {
        Some(Stamp { src: bitmap(get(c, bmp)?)?, rect: rect(get(c, r)?)? })
    }
    #[inline(always)]
    fn put(&self, out: &mut Vec<Draw>, at: (f64, f64)) {
        out.push(Draw { src: self.src, rect: self.rect, at, alpha: Val::NULL, apt: (0.0, 0.0) });
    }
}

/// What the passes read besides the monsters.
struct Env {
    mbp: Sheets,
    tomb: Val,
    white: Val,
    freeze: Val,
    whiteout: Val,
    auras: bool,
    bodies_only: bool,
    shields: bool,
}

/// The copies one piece of a list of monsters makes, a list for each pass.
type Passes = [Vec<Draw>; 3];

/// `f` on every monster of `list` marked in `shown`, a piece at a time on
/// the render pool (it only reads). None: a monster it could not do.
fn gather(list: &[Val], shown: &[bool], f: &(dyn Fn(&[Val], &Mon, &mut Passes) -> Option<()> + Sync)) -> Option<Vec<Passes>> {
    let n = list.len();
    let mut out: Vec<Passes> = (0..n.div_ceil(PIECE)).map(|_| Default::default()).collect();
    let bad = AtomicBool::new(false);
    each(n > PIECE, &mut out, &|c, p| {
        for i in c * PIECE..((c + 1) * PIECE).min(n) {
            let ok = !shown[i] || (|| {
                let o = list[i].as_obj()?;
                f(&o.slots, MON.get(o.class, MONSTER_NAME, Mon::resolve)?, p)
            })().is_some();
            if !ok {
                bad.store(true, Ordering::Relaxed);
                return;
            }
        }
    });
    (!bad.load(Ordering::Relaxed)).then_some(out)
}

/// `f` on every item of `v` with its place, on the render pool if `pooled`.
fn each<T: Send>(pooled: bool, v: &mut [T], f: &(dyn Fn(usize, &mut T) + Sync)) {
    if pooled {
        pool::par_chunks(v, 1, &|i, t| f(i, &mut t[0]));
    } else {
        v.iter_mut().enumerate().for_each(|(i, t)| f(i, t));
    }
}

/// The copies `parts` into `dst`, in order.
fn commit(dst: Val, parts: &[&[Draw]]) -> RF<()> {
    let n: usize = parts.iter().map(|p| p.len()).sum();
    if n == 0 {
        return Ok(());
    }
    let b = bd::bmp_q(dst)?;
    if Batch::ok(b, n) {
        let mut made: Vec<Option<Prepped>> = parts.iter().map(|_| None).collect();
        let bp = pool::SharedMut(b as *mut bd::BmpData);
        each(n >= 512, &mut made, &|c, m| {
            // SAFETY: until every part is made, the bitmap is only read
            *m = Some(unsafe { Prepped::make(bp.ptr(), dst, parts[c], Vec::new()) });
        });
        let made: Vec<Prepped> = made.into_iter().flatten().collect();
        if made.iter().all(|p| p.ok) {
            Batch::commit(b, &made.iter().collect::<Vec<_>>());
            return Ok(());
        }
    }
    for d in parts.iter().flat_map(|p| p.iter()) {
        Batch::one(dst, d)?;
    }
    Ok(())
}

// ------------------------------------------------------------------ the monsters

/// Tomb-plated (dark) or as it is.
#[inline(always)]
fn base(e: &Env, out: &mut Vec<Draw>, dark: bool, s: &Sprite, at: (f64, f64)) {
    if dark {
        plated(out, e.tomb, s, at);
    } else {
        plain(out, s, at);
    }
}

/// The aura sprites of a monster (sheets 1 to 5).
#[inline(always)]
fn auras(out: &mut Vec<Draw>, t: &Sheets, s: &[Val], m: &Mon, x: f64, y: f64) -> Option<()> {
    let on = [dbl(s[m.aura1])? > 0.0, num(s[m.aura2])? > 0.0, dbl(s[m.aura3])? > 0.0, dbl(s[m.aura4])? > 0.0, dbl(s[m.aura5])? > 0.0];
    for (k, on) in on.into_iter().enumerate() {
        if on {
            let p = t.sprite(k + 1, idx(s[m.body_frame])?)?;
            plain(out, &p, (x - p.base.0, y - p.base.1));
        }
    }
    Some(())
}

fn swarmling(e: &Env, t: &Sheets, shield: &Stamp, s: &[Val], m: &Mon, p: &mut Passes) -> Option<()> {
    let out = &mut p[0];
    let (x, y) = (dbl(s[m.x])?, dbl(s[m.y])?);
    let sp = e.mbp.sprite(idx(s[m.s_body])?, idx(s[m.body_frame])?)?;
    let at = (round((x + dbl(s[m.s_dx])?) - sp.base.0), round((y + dbl(s[m.s_dy])?) - sp.base.1));
    if boolean(s[m.is_snowy])? {
        plated(out, e.white, &sp, at);
    } else {
        base(e, out, boolean(s[m.is_dark])?, &sp, at);
        if boolean(s[m.is_frozen])? {
            plated(out, e.freeze, &sp, at);
        } else if boolean(s[m.is_whiteout])? {
            plated(out, e.whiteout, &sp, at);
        }
    }
    if e.auras {
        auras(out, t, s, m, x, y)?;
    }
    if num(s[m.shield])? > 0.0 && e.shields {
        shield.put(out, (x - 16.0, y - 16.0));
    }
    Some(())
}

/// An arm part: sheet, frame, elbow.
type Limb = (i32, usize, usize, usize);

#[inline(always)]
fn limb(e: &Env, s: &[Val], (sheet, frame, ex, ey): Limb) -> Option<(Sprite, (f64, f64))> {
    let sp = e.mbp.sprite(usize::try_from(sheet).ok()?, idx(s[frame])?)?;
    let at = (dbl(s[ex])? - sp.base.0, dbl(s[ey])? - sp.base.1);
    Some((sp, at))
}

/// The frozen or whiteout plate shown over a monster's parts.
#[inline(always)]
fn over(e: &Env, s: &[Val], m: &Mon) -> Option<Option<Val>> {
    Some(if boolean(s[m.is_frozen])? {
        Some(e.freeze)
    } else if boolean(s[m.is_whiteout])? {
        Some(e.whiteout)
    } else {
        None
    })
}

#[inline(always)]
fn int(v: Val) -> Option<i32> {
    v.is_int().then(|| v.as_i32())
}

/// The bodies, arms and heads of the reavers are three passes over the list.
fn reaver(e: &Env, t: &Sheets, shield: &Stamp, s: &[Val], m: &Mon, p: &mut Passes) -> Option<()> {
    let [bodies, arms, heads] = p;
    let (x, y) = (dbl(s[m.x])?, dbl(s[m.y])?);
    let dark = boolean(s[m.is_dark])?;
    let over = over(e, s, m)?;
    let sp = e.mbp.sprite(idx(s[m.r_body])?, idx(s[m.body_frame])?)?;
    let mut body = |at: (f64, f64)| {
        base(e, bodies, dark, &sp, at);
        if let Some(o) = over {
            plated(bodies, o, &sp, at);
        }
    };
    body((x - sp.base.0, y - sp.base.1));
    let d = dbl(s[m.long_body])?;
    if d > 1.0 {
        let a = dbl(s[m.motion_angle])?;
        body(((x - d * cos(a)) - sp.base.0, (y - d * sin(a)) - sp.base.1));
    }
    if e.auras {
        auras(bodies, t, s, m, x, y)?;
    }
    if e.bodies_only {
        return Some(());
    }
    let limbs = [
        limb(e, s, (int(s[m.r_lower_l])?, m.low0, m.ex0, m.ey0))?,
        limb(e, s, (int(s[m.r_lower_r])?.checked_add(1000)?, m.low1, m.ex1, m.ey1))?,
        limb(e, s, (int(s[m.r_upper_l])?, m.arm0, m.ex0, m.ey0))?,
        limb(e, s, (int(s[m.r_upper_r])?.checked_add(1000)?, m.arm1, m.ex1, m.ey1))?,
    ];
    for (sp, at) in &limbs {
        base(e, arms, dark, sp, *at);
    }
    if let Some(o) = over {
        for (sp, at) in &limbs {
            plated(arms, o, sp, *at);
        }
    }
    let sp = e.mbp.sprite(idx(s[m.r_head])?, idx(s[m.head_frame])?)?;
    if !dark && over.is_none() {
        plain(heads, &sp, ((x + dbl(s[m.head_x])?) - sp.base.0, (y + dbl(s[m.head_y])?) - sp.base.1));
    }
    if num(s[m.shield])? > 0.0 && e.shields {
        shield.put(heads, (x - 32.0, y - 32.0));
    }
    Some(())
}

fn giant(e: &Env, t: &Sheets, shield: &Stamp, s: &[Val], m: &Mon, p: &mut Passes) -> Option<()> {
    let out = &mut p[0];
    let (x, y) = (dbl(s[m.x])?, dbl(s[m.y])?);
    let dark = boolean(s[m.is_dark])?;
    let over = over(e, s, m)?;
    let bf = idx(s[m.body_frame])?;
    let sp = e.mbp.sprite(idx(s[m.g_body_lower])?, bf)?;
    let at = (x - sp.base.0, y - sp.base.1);
    base(e, out, dark, &sp, at);
    if let Some(o) = over {
        plated(out, o, &sp, at);
    }
    if !e.bodies_only {
        let up = e.mbp.sprite(idx(s[m.g_body_upper])?, bf)?;
        let up_at = (x - up.base.0, y - up.base.1);
        let (l1, l2, u1, u2) = (int(s[m.g_lower1])?, int(s[m.g_lower2])?, int(s[m.g_upper1])?, int(s[m.g_upper2])?);
        let parts = [
            limb(e, s, (l1, m.low0, m.ex0, m.ey0))?,
            limb(e, s, (l1.checked_add(1000)?, m.low1, m.ex1, m.ey1))?,
            limb(e, s, (u1, m.arm0, m.ex0, m.ey0))?,
            limb(e, s, (u1.checked_add(1000)?, m.arm1, m.ex1, m.ey1))?,
            (up, up_at),
            limb(e, s, (l2, m.low2, m.ex2, m.ey2))?,
            limb(e, s, (l2.checked_add(1000)?, m.low3, m.ex3, m.ey3))?,
            limb(e, s, (u2, m.arm2, m.ex2, m.ey2))?,
            limb(e, s, (u2.checked_add(1000)?, m.arm3, m.ex3, m.ey3))?,
        ];
        for (sp, at) in &parts {
            base(e, out, dark, sp, *at);
        }
        if !dark {
            let sp = e.mbp.sprite(idx(s[m.g_head])?, idx(s[m.head_frame])?)?;
            plain(out, &sp, ((x + dbl(s[m.head_x])?) - sp.base.0, (y + dbl(s[m.head_y])?) - sp.base.1));
        }
        if let Some(o) = over {
            for (sp, at) in &parts {
                plated(out, o, sp, *at);
            }
        }
    }
    if e.auras {
        auras(out, t, s, m, x, y)?;
    }
    if num(s[m.shield])? > 0.0 && e.shields {
        shield.put(out, (x - 48.0, y - 48.0));
    }
    Some(())
}

/// The tiles counted by _canRender: the field with a tile of border.
const FIELDS: usize = (38 + 4) * (60 + 4);

/// Where can_render counts a monster: a tile, or one of these.
const OFF_FIELD: u32 = u32::MAX;
const UNKNOWN: u32 = u32::MAX - 1;

/// _canRender of each monster of `list`: all off the field, on it as many
/// in each tile as Prefs allow (counted in `per`).
fn can_render(list: &[Val], limit: f64, per: &mut [u32]) -> Option<Vec<bool>> {
    let tile = |v: &Val| -> Option<u32> {
        let o = v.as_obj()?;
        let m = MON.get(o.class, MONSTER_NAME, Mon::resolve)?;
        let s = &o.slots;
        let (x, y) = (dbl(s[m.x])?, dbl(s[m.y])?);
        if x > 0.0 && y > 0.0 && y < (28 * 38 + 28) as f64 && x < (28 * 60 + 28) as f64 {
            idx(s[m.sector])?.try_into().ok()
        } else {
            Some(OFF_FIELD)
        }
    };
    let mut tiles = vec![UNKNOWN; list.len()];
    pool::par_chunks(&mut tiles, 4 * PIECE, &|at, part| {
        for (t, v) in part.iter_mut().zip(&list[at..]) {
            *t = tile(v).unwrap_or(UNKNOWN);
        }
    });
    let mut out = Vec::with_capacity(list.len());
    for t in tiles {
        out.push(if t == OFF_FIELD {
            true
        } else {
            let n = per.get_mut(t as usize)?;
            let before = *n;
            *n += 1;
            (before as f64) < limit
        });
    }
    Some(out)
}

/// IngameRenderer.renderMonsters()
pub(super) unsafe extern "C" fn render_monsters(env: u64, this: u64, argc: u64, argv: *const u64) -> u64 {
    monsters_port::frame_done();
    match monsters(Val(this)) {
        Some(r) => ret(r),
        None => {
            why("renderMonsters");
            orig(RENDER_MONSTERS)(env, this, argc, argv)
        }
    }
}

/// None (nothing changed): leave it to the translated method.
fn monsters(this: Val) -> Option<RF<Val>> {
    let bank = class_named("SpriteSheetBank")?;
    let prefs = class_named("Prefs")?;
    let own = class_named("IngameRenderer")?;
    let core = get(this, "core")?;
    let cnt = get(this, "cnt")?;
    let low = bitmap(get(cnt, "bmpdMVWOM")?)?;
    let high = bitmap(get(cnt, "bmpdVfxAndWeatherAndHealthBars")?)?;
    let scene = gv("rectScene").ok()?;
    let e = Env {
        mbp: Sheets::of(bank, "mbpBmpds", "mbpRects", "mbpBasePts")?,
        tomb: bitmap(get(bank, "bmpdTombPlate")?)?,
        white: bitmap(get(bank, "bmpdWhitePlate")?)?,
        freeze: bitmap(get(bank, "bmpdFreezePlate")?)?,
        whiteout: bitmap(get(bank, "bmpdWhiteoutPlate")?)?,
        auras: flag(prefs, "_drawMonsterSpecialAuras")?,
        bodies_only: flag(prefs, "hcRenderMonsterBodiesOnly")?,
        shields: flag(prefs, "_drawShieldBubbles")?,
    };
    let show = !flag(prefs, "hideMonstersAtZeroTimeSpeed")? || num(get(core, "speedMultiplier")?)? > 0.0;

    // which are drawn
    let fields = get(own, "monsterRenderFields")?;
    if items(fields)?.len() < FIELDS {
        return None;
    }
    let mut per = vec![0u32; FIELDS];
    let mut list = |name: &str, limit: &str| -> Option<(&'static [Val], Vec<bool>)> {
        let l = items(get(core, name)?)?;
        let c = can_render(l, num(get(prefs, limit)?)?, &mut per)?;
        Some((l, c))
    };
    let giants = list("monstersOnSceneGiant", "_giantRenderLimitPerTile")?;
    let reavers = list("monstersOnSceneReaver", "_reaverRenderLimitPerTile")?;
    let swarmlings = list("monstersOnSceneSwarmling", "_swarmlingRenderLimitPerTile")?;

    // the copies
    let (mut sw, mut re, mut gi) = (Vec::new(), Vec::new(), Vec::new());
    let mut meat = Vec::new();
    if show {
        let t = Sheets::of(bank, "buffSwBmpds", "buffSwRects", "buffSwBasePts")?;
        let sh = Stamp::of(own, "bmpdShieldSwarmling", "rectShieldSwarmling")?;
        sw = gather(swarmlings.0, &swarmlings.1, &|s, m, p| swarmling(&e, &t, &sh, s, m, p))?;
        let t = Sheets::of(bank, "buffNrBmpds", "buffNrRects", "buffNrBasePts")?;
        let sh = Stamp::of(own, "bmpdShieldReaver", "rectShieldReaver")?;
        re = gather(reavers.0, &reavers.1, &|s, m, p| reaver(&e, &t, &sh, s, m, p))?;
        let t = Sheets::of(bank, "buffGiBmpds", "buffGiRects", "buffGiBasePts")?;
        let sh = Stamp::of(own, "bmpdShieldGiant", "rectShieldGiant")?;
        gi = gather(giants.0, &giants.1, &|s, m, p| giant(&e, &t, &sh, s, m, p))?;
        let t = Sheets::of(bank, "meatChunkBmpds", "meatChunkRects", "meatChunkBasePts")?;
        for v in items(get(core, "meatChunks")?)? {
            let o = v.as_obj()?;
            let m = MEAT.get(o.class, MEAT_NAME, Meat::resolve)?;
            let s = &o.slots;
            if boolean(s[m.can_render])? {
                let sp = t.sprite(idx(s[m.sheet])?, idx(s[m.frame])?)?;
                let at = (dbl(s[m.x])? - sp.base.0, dbl(s[m.y])? - sp.base.1);
                if boolean(s[m.is_frozen])? {
                    plated(&mut meat, e.freeze, &sp, at);
                } else {
                    plain(&mut meat, &sp, at);
                }
            }
        }
    }
    let mut eggs = Vec::new();
    for &v in items(get(core, "monsterEggs")?)? {
        let k = num(get(v, "scale")?)?;
        eggs.push((k, num(get(v, "x")?)? - 16.0, num(get(v, "y")?)? - 16.0));
    }
    let egg = get(own, "bmpdMonsterEgg")?;
    let walls = (get(own, "bmpdWalls")?, get(own, "wallBoundRect")?);

    // the third part, into the upper bitmap
    let mut top = Vec::new();
    let t = Sheets::of(bank, "shadowParticeBmpds", "shadowParticeRects", "shadowParticeBasePts")?;
    for &v in items(get(core, "shadows")?)? {
        if !flag(v, "isInCloudForm")? {
            continue;
        }
        for &p in items(get(v, "particles")?)? {
            let (x, y) = (num(get(p, "x")?)?, num(get(p, "y")?)?);
            let (sheet, frame) = (idx(get(p, "sheetId")?)?, idx(get(p, "rotaFrame")?)?);
            let sp = t.sprite(sheet, frame)?;
            plain(&mut top, &sp, (x - sp.base.0, y - sp.base.1));
            let sp = t.sprite(sheet + 6, frame)?;
            plain(&mut top, &sp, ((x + 125.0) - sp.base.0, (y + 125.0) - sp.base.1));
        }
    }
    let unit = get(core, "selectedUnit")?;
    let building = get(core, "selectedEnemyBuilding")?;
    let mark = |v: Val, dx: f64, dy: f64, top: &mut Vec<Draw>| -> Option<()> {
        Stamp::of(own, "bmpdMonsterSelected", "rectMonsterSelected")?.put(top, (num(get(v, "x")?)? - dx, num(get(v, "y")?)? - dy));
        Some(())
    };
    if !unit.is_nullish() {
        mark(unit, 22.0, 10.0, &mut top)?;
    } else if !building.is_nullish() {
        mark(building, 23.0, 9.0, &mut top)?;
    }

    // everything is known: draw
    Some((|| {
        call_on(low, "fillRect", &[scene, Val::int(0)])?;
        if let Some(ObjKind::Array(a)) = fields.as_obj().map(|o| &mut o.kind) {
            for (v, &n) in a.iter_mut().zip(&per) {
                *v = if n == 0 { Val::int(0) } else { raw(n as f64) };
            }
        }
        for (l, c) in [&giants, &reavers, &swarmlings] {
            pool::par_for(l.len(), 4 * PIECE, &|range| {
                for (v, &c) in l[range.clone()].iter().zip(&c[range]) {
                    if let Some(o) = v.as_obj() {
                        if let Some(m) = MON.get(o.class, MONSTER_NAME, Mon::resolve) {
                            o.slots[m.can_render] = Val::bool(c);
                        }
                    }
                }
            });
        }
        for (k, x, y) in eggs {
            let m = crate::flash::geom::new_matrix(&crate::flash::geom::Mat { a: k, b: 0.0, c: 0.0, d: k, tx: x, ty: y });
            call_on(low, "draw", &[egg, m])?;
        }
        let mut parts: Vec<&[Draw]> = sw.iter().map(|p| &p[0][..]).collect();
        parts.push(&meat);
        for k in 0..3 {
            parts.extend(re.iter().map(|p| &p[k][..]));
        }
        commit(low, &parts)?;
        call_on(low, "draw", &[walls.0, Val::NULL, Val::NULL, Val::NULL, walls.1])?;
        commit(low, &gi.iter().map(|p| &p[0][..]).collect::<Vec<_>>())?;
        commit(high, &[&top])?;
        Ok(Val::UNDEF)
    })())
}

// ------------------------------------------------------------------ health bars

/// IngameRenderer2.renderHealthBars()
pub(super) unsafe extern "C" fn render_health_bars(env: u64, this: u64, argc: u64, argv: *const u64) -> u64 {
    match health_bars(Val(this)) {
        Some(r) => ret(r),
        None => {
            why("renderHealthBars");
            orig(RENDER_HEALTH_BARS)(env, this, argc, argv)
        }
    }
}

/// A bar sheet and how a bar of it is placed.
struct Bars {
    sheet: Val,
    width: f64,
    dx: f64,
    dy: f64,
    icon: (f64, f64, f64, f64),
}

impl Bars {
    /// The bar of a unit at (x, y) with `left` frames to be shown, and its
    /// status icons.
    fn put(&self, out: &mut Vec<Draw>, x: f64, y: f64, left: i32, hp: f64, hp_max: f64, icons: &[Val], icon_xs: &[Val]) -> Option<()> {
        let frame = (clif_fmin(4.0, left as f64 - 1.0) * self.width, 4.0 * libm::floor((100.0 * hp) / hp_max), self.width, 4.0);
        let y = y - self.dy;
        out.push(Draw { src: self.sheet, rect: frame, at: (x - self.dx, y), alpha: Val::NULL, apt: (0.0, 0.0) });
        for (k, &src) in icons.iter().enumerate() {
            let at = (x + num(*icon_xs.get(k)?)?, y + 9.0);
            out.push(Draw { src, rect: self.icon, at, alpha: Val::NULL, apt: (0.0, 0.0) });
        }
        Some(())
    }

    /// The same of a unit of any class.
    fn unit(&self, out: &mut Vec<Draw>, u: Val) -> Option<()> {
        let left = crate::conv::f64_to_i32(num(get(u, "healthBarTimeLeft")?)?);
        if left > 0 {
            let (x, y) = (num(get(u, "x")?)?, num(get(u, "y")?)?);
            let (hp, max) = (enumber_value(get(u, "hp")?)?, enumber_value(get(u, "hpMax")?)?);
            self.put(out, x, y, left, hp, max, items(get(u, "healthBarIconIds")?)?, items(get(u, "healthBarIconXs")?)?)?;
        }
        Some(())
    }
}

fn health_bars(this: Val) -> Option<RF<Val>> {
    let prefs = class_named("Prefs")?;
    let bank = class_named("SpriteSheetBank")?;
    let core = get(this, "core")?;
    if flag(prefs, "hideMonstersAtZeroTimeSpeed")? && num(get(core, "speedMultiplier")?)? == 0.0 {
        return Some(Ok(Val::UNDEF));
    }
    if num(get(prefs, "healthBarsFadeoutTimer")?)? < 0.1 {
        return Some(Ok(Val::UNDEF));
    }
    let dst = bitmap(get(get(this, "cnt")?, "bmpdVfxAndWeatherAndHealthBars")?)?;
    let icon = rect(get(class_named("IngameRenderer2")?, "rectHbIcon")?)?;
    let small = Bars { sheet: bitmap(get(bank, "bmpdHealthBarSheet")?)?, width: 27.0, dx: 13.0, dy: 30.0, icon };
    let list = items(get(core, "monstersOnScene")?)?;
    let bar = |out: &mut Vec<Draw>, v: Val| -> Option<()> {
        let o = v.as_obj()?;
        let m = MON.get(o.class, MONSTER_NAME, Mon::resolve)?;
        let s = &o.slots;
        if !boolean(s[m.can_render])? {
            return Some(());
        }
        let left = crate::conv::f64_to_i32(dbl(s[m.bar_time])?);
        if left > 0 {
            small.put(out, dbl(s[m.x])?, dbl(s[m.y])?, left, enumber_value(s[m.hp])?, enumber_value(s[m.hp_max])?, items(s[m.icons])?, items(s[m.icon_xs])?)?;
        }
        Some(())
    };
    let mut parts: Vec<Option<Vec<Draw>>> = vec![None; list.len().div_ceil(4 * PIECE)];
    pool::par_chunks(&mut parts, 1, &|k, part| {
        let mut out = Vec::new();
        let ok = list[k * 4 * PIECE..].iter().take(4 * PIECE).all(|&v| bar(&mut out, v).is_some());
        part[0] = ok.then_some(out);
    });
    let mut out = Vec::new();
    for p in parts {
        out.append(&mut p?);
    }
    let middle = Bars { sheet: bitmap(get(bank, "bmpdHealthBarSheetApparition")?)?, width: 52.0, dx: 25.0, dy: 50.0, icon };
    for list in ["apparitions", "wraiths", "guardians", "specters"] {
        for &u in items(get(core, list)?)? {
            middle.unit(&mut out, u)?;
        }
    }
    let large = Bars { sheet: bitmap(get(bank, "bmpdHealthBarSheetShadow")?)?, width: 102.0, dx: 50.0, dy: 60.0, icon };
    for list in ["spires", "shadows", "swarmQueens", "wizardHunters", "wallBreakers", "gateKeeperFangs"] {
        for &u in items(get(core, list)?)? {
            large.unit(&mut out, u)?;
        }
    }
    let keeper = get(core, "gateKeeper")?;
    if !keeper.is_nullish() {
        large.unit(&mut out, keeper)?;
    }
    Some(commit(dst, &[&out]).map(|_| Val::UNDEF))
}
