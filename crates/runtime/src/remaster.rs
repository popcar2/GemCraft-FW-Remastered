//! "Remaster Options": a section of our own at the end of the game's Options
//! screen, with a vsync switch, a frame rate limit, the Lanczos filter,
//! sharper trees, battles that load without waiting for their tip to be read
//! and the kind of fullscreen.
//!
//! It is made of the game's own pieces (its section title and option panel
//! classes), added to the list the Options screen scrolls, so it looks and
//! moves like the rest. The frame rate limit and the kind of fullscreen open
//! a list of choices over the panels above them, as they are at the end of
//! the screen.

use crate::flash::display::{self, disp};
use crate::flash::events;
use crate::gc::{Marker, Val};
use crate::object::{NsSpec, ObjKind, NS_PUBLIC, R};
use crate::props;
use crate::settings;
use crate::vm::vm;

type RF<T> = Result<T, crate::object::Thrown>;

const GAME: &str = "com.giab.games.gcfw";
const PIECES: &str = "com.giab.games.gcfw.mcDyn";

/// The game's layout: the screen shows 735 pixels of the list below its
/// first line; a section starts 120 below the last line, lines are 60 apart.
const VIEW: f64 = 735.0;
const SECTION_GAP: f64 = 120.0;
const LINE: f64 = 60.0;
/// columns, as in the game's other sections
const TITLE_X: f64 = 536.0;
const LEFT_X: f64 = 250.0;
const RIGHT_X: f64 = 1067.0;
/// an option panel's size, and its check box
const PANEL_W: f64 = 602.0;
const PANEL_H: f64 = 47.0;
const BOX_X: f64 = 560.0;
/// distance between the choices of the list (their borders overlap)
const CHOICE_H: f64 = 45.0;
const GOLD: i32 = 0xF3E8AD;

struct State {
    parts: Option<Parts>,
    /// adding the section failed: not tried again
    failed: bool,
    /// the panel whose list of choices is open
    open: Option<Dropdown>,
    /// where that panel was when its list was opened
    open_y: f64,
}

/// An option panel that opens a list of choices.
#[derive(Clone, Copy)]
struct Dropdown {
    panel: Val,
    /// on the panel: the chosen value
    value: Val,
    /// the list of choices, and its option panels in order (the first `n`)
    list: Val,
    rows: [Val; MOST_CHOICES],
    n: usize,
}

const MOST_CHOICES: usize = settings::FPS_CHOICES.len();

impl Dropdown {
    fn rows(&self) -> &[Val] {
        &self.rows[..self.n]
    }
}

/// The kinds of fullscreen listed: is it the exclusive one, and its name.
const FULLSCREENS: [(bool, &str); 2] = [(true, "Exclusive"), (false, "Borderless")];

/// Objects made here (the game does not hold all of them).
#[derive(Clone, Copy)]
struct Parts {
    /// the Options screen (McOptions) and its controller (ScrOptions)
    mc: Val,
    scr: Val,
    vsync: Val,
    fps: Dropdown,
    lanczos: Val,
    trees: Val,
    hints: Val,
    fullscreen: Dropdown,
}

static mut STATE: State = State { parts: None, failed: false, open: None, open_y: 0.0 };

/// Only the game's thread uses it.
fn state() -> &'static mut State {
    unsafe { &mut *std::ptr::addr_of_mut!(STATE) }
}

fn trace(m: &mut Marker) {
    if let Some(p) = &state().parts {
        for v in [p.mc, p.scr, p.vsync, p.lanczos, p.trees, p.hints] {
            m.val(v);
        }
        for d in [p.fps, p.fullscreen] {
            for v in [d.panel, d.value, d.list].into_iter().chain(d.rows) {
                m.val(v);
            }
        }
    }
}

// ------------------------------------------------------------------ the game's objects

/// A member of an object, whatever its namespace (private ones too).
fn ns_of(v: Val, name: &str) -> NsSpec {
    let n = vm().intern(name);
    let ns = v.as_obj().filter(|o| !o.class.is_null()).and_then(|o| {
        let traits = match o.kind {
            // (a class: its statics)
            ObjKind::Class(c) => unsafe { &(*c).ctraits },
            _ => &o.class().itraits,
        };
        traits.by_name.get(&n)?.first().map(|e| e.0)
    });
    NsSpec::One(ns.unwrap_or(NS_PUBLIC))
}

/// Follow "a.b.c" from `v`.
fn get(v: Val, path: &str) -> R {
    path.split('.').try_fold(v, |v, name| props::get_named(v, vm().intern(name), &ns_of(v, name), None))
}

fn set(v: Val, name: &str, x: Val) -> RF<()> {
    props::set_named(v, vm().intern(name), &ns_of(v, name), x, None, false)
}

fn call(v: Val, name: &str, args: &[Val]) -> R {
    props::call_public(v, name, args)
}

fn class(pkg: &str, name: &str) -> R {
    let ns = vm().ns_public_uri(pkg);
    Ok(props::get_global(vm().intern(name), &NsSpec::One(ns))?.unwrap_or(Val::NULL))
}

fn make(pkg: &str, name: &str, args: &[Val]) -> R {
    props::construct_value(class(pkg, name)?, args)
}

fn text(s: &str) -> Val {
    vm().str_val(s)
}

fn num(v: Val, path: &str) -> RF<f64> {
    Ok(get(v, path)?.numv())
}

/// One of the game's option panels, at `x`, `y` of the list.
fn panel(label: &str, x: f64, y: f64) -> R {
    make(PIECES, "McOptPanel", &[text(label), Val::num(x), Val::num(y), Val::bool(false)])
}

fn on(target: Val, ty: &str, capture: bool, name: &'static str, f: crate::object::NativeFn) -> RF<()> {
    let ty = vm().intern(ty);
    events::add_listener(target, ty, props::native_function(name, f), capture, 0)
}

fn is_child(child: Val, parent: Val) -> bool {
    child.as_obj().is_some_and(|c| disp(c).parent == parent.obj_ptr())
}

/// Report an error once it cannot reach the game.
fn check(r: RF<()>) -> bool {
    let ok = r.is_ok();
    display::report(r, "the remaster options");
    ok
}

// ------------------------------------------------------------------ building

/// An option panel that opens a list of `labels` when clicked.
fn dropdown(label: &str, x: f64, y: f64, labels: &[String]) -> RF<Dropdown> {
    let main = panel(label, x, y)?;
    // the chosen value: a panel's text (it brings the game's font), right
    // of the label, and an arrow in the panel's box
    let value = get(panel("", 0.0, 0.0)?, "tf")?;
    call(main, "addChild", &[value])?;
    let arrow = make("flash.display", "Shape", &[])?;
    let g = get(arrow, "graphics")?;
    call(g, "beginFill", &[Val::int(GOLD), Val::num(1.0)])?;
    call(g, "moveTo", &[Val::num(7.5), Val::num(12.0)])?;
    call(g, "lineTo", &[Val::num(24.0), Val::num(12.0)])?;
    call(g, "lineTo", &[Val::num(15.75), Val::num(21.75)])?;
    call(g, "endFill", &[])?;
    set(arrow, "x", Val::num(BOX_X))?;
    set(arrow, "y", Val::num(7.0))?;
    call(main, "addChild", &[arrow])?;

    // the list of choices, over a ground that hides what is below
    let list = make("flash.display", "Sprite", &[])?;
    let ground = make("flash.display", "Shape", &[])?;
    let g = get(ground, "graphics")?;
    let h = CHOICE_H * (labels.len() - 1) as f64 + PANEL_H;
    call(g, "beginFill", &[Val::int(0), Val::num(1.0)])?;
    call(g, "drawRect", &[Val::num(0.0), Val::num(0.0), Val::num(PANEL_W), Val::num(h)])?;
    call(g, "endFill", &[])?;
    call(list, "addChild", &[ground])?;
    let mut rows = [Val::NULL; MOST_CHOICES];
    for (i, l) in labels.iter().enumerate() {
        let row = panel(l, 0.0, 0.0)?;
        set(row, "y", Val::num(i as f64 * CHOICE_H))?;
        call(list, "addChild", &[row])?;
        on(get(row, "plate")?, "click", false, "choice clicked", choice_clicked)?;
        rows[i] = row;
    }
    on(get(main, "plate")?, "click", false, "dropdown clicked", dropdown_clicked)?;
    Ok(Dropdown { panel: main, value, list, rows, n: labels.len() })
}

/// Add the section to the Options screen. None: the game has not made the
/// screen yet.
fn build() -> RF<Option<Parts>> {
    let gv = class(GAME, "GV")?;
    if gv.is_nullish() {
        return Ok(None);
    }
    let main = get(gv, "main")?;
    if main.is_nullish() {
        return Ok(None);
    }
    let (mc, scr) = (get(main, "mcOptions")?, get(main, "scrOptions")?);
    if mc.is_nullish() || scr.is_nullish() {
        return Ok(None);
    }
    let (items, cnt) = (get(mc, "arrCntContents")?, get(mc, "cnt")?);
    let mut last = 0.0f64;
    for i in 0..get(items, "length")?.numv() as u32 {
        last = last.max(num(props::get_rt(items, &NsSpec::One(NS_PUBLIC), Val::uint(i))?, "yReal")?);
    }

    let y = last + SECTION_GAP;
    let title = make(PIECES, "McOptTitle", &[text("Remaster Options"), Val::num(TITLE_X), Val::num(y)])?;
    let vsync = panel("Vertical sync", LEFT_X, y + LINE)?;
    let fps = dropdown("Max FPS", RIGHT_X, y + LINE, &settings::FPS_CHOICES.map(settings::fps_label))?;
    let lanczos = panel("Apply Lanczos filter", LEFT_X, y + 2.0 * LINE)?;
    let trees = panel("Sharper trees", RIGHT_X, y + 2.0 * LINE)?;

    let hints = panel("Skip loading hints", LEFT_X, y + 3.0 * LINE)?;
    let fullscreen = dropdown("Fullscreen Type", RIGHT_X, y + 3.0 * LINE, &FULLSCREENS.map(|f| f.1.to_string()))?;

    for item in [title, vsync, fps.panel, lanczos, trees, hints, fullscreen.panel] {
        call(items, "push", &[item])?;
        call(cnt, "addChild", &[item])?;
    }
    set(scr, "vpYMax", Val::num((y + 3.0 * LINE - VIEW).max(0.0)))?;
    call(scr, "renderViewport", &[])?;

    on(get(vsync, "plate")?, "click", false, "vsync clicked", vsync_clicked)?;
    on(get(lanczos, "plate")?, "click", false, "lanczos clicked", lanczos_clicked)?;
    on(get(trees, "plate")?, "click", false, "trees clicked", trees_clicked)?;
    on(get(hints, "plate")?, "click", false, "hints clicked", hints_clicked)?;
    // a press anywhere else closes the list (on the stage itself there is
    // no capture phase)
    let stage = Val::obj(display::player().stage);
    on(stage, "mouseDown", true, "pressed", pressed)?;
    on(stage, "mouseDown", false, "pressed", pressed)?;
    Ok(Some(Parts { mc, scr, vsync, fps, lanczos, trees, hints, fullscreen }))
}

/// Show the current settings.
fn show(p: &Parts) -> RF<()> {
    let frame = |on: bool| [Val::int(if on { 2 } else { 1 })];
    call(get(p.vsync, "btn")?, "gotoAndStop", &frame(settings::vsync()))?;
    call(get(p.lanczos, "btn")?, "gotoAndStop", &frame(settings::lanczos()))?;
    call(get(p.trees, "btn")?, "gotoAndStop", &frame(settings::sharp_trees()))?;
    call(get(p.hints, "btn")?, "gotoAndStop", &frame(settings::skip_hints()))?;
    show_choice(&p.fps, settings::FPS_CHOICES.iter().position(|&f| f == settings::max_fps()))?;
    show_choice(&p.fullscreen, FULLSCREENS.iter().position(|f| f.0 == settings::exclusive_fullscreen()))
}

/// Show choice number `chosen` on the panel and in its list.
fn show_choice(d: &Dropdown, chosen: Option<usize>) -> RF<()> {
    for (i, &row) in d.rows().iter().enumerate() {
        let b = get(row, "btn")?;
        call(b, "gotoAndStop", &[Val::int(2)])?;
        set(b, "visible", Val::bool(chosen == Some(i)))?;
        if chosen == Some(i) {
            set(d.value, "text", get(row, "tf.text")?)?;
        }
    }
    // text fields keep 2 pixels around their text
    let w = num(d.value, "textWidth")?;
    set(d.value, "x", Val::num(BOX_X - 18.0 - w))
}

// ------------------------------------------------------------------ clicks

/// Open the list of `d`, or none; one that is open closes.
fn open_list(p: &Parts, d: Option<Dropdown>) -> RF<()> {
    let cnt = get(p.mc, "cnt")?;
    if let Some(old) = state().open.take() {
        if is_child(old.list, cnt) {
            call(cnt, "removeChild", &[old.list])?;
        }
    }
    if let Some(d) = d {
        let y = num(d.panel, "y")?;
        set(d.list, "x", Val::num(RIGHT_X))?;
        set(d.list, "y", Val::num(y - CHOICE_H * d.n as f64))?;
        call(cnt, "addChild", &[d.list])?;
        state().open_y = y;
    }
    state().open = d;
    Ok(())
}

fn vsync_clicked(_: Val, _: &[Val]) -> R {
    if let Some(p) = state().parts {
        settings::set_vsync(!settings::vsync());
        show(&p)?;
    }
    Ok(Val::UNDEF)
}

fn lanczos_clicked(_: Val, _: &[Val]) -> R {
    if let Some(p) = state().parts {
        settings::set_lanczos(!settings::lanczos());
        show(&p)?;
    }
    Ok(Val::UNDEF)
}

fn trees_clicked(_: Val, _: &[Val]) -> R {
    if let Some(p) = state().parts {
        settings::set_sharp_trees(!settings::sharp_trees());
        show(&p)?;
    }
    Ok(Val::UNDEF)
}

fn hints_clicked(_: Val, _: &[Val]) -> R {
    if let Some(p) = state().parts {
        settings::set_skip_hints(!settings::skip_hints());
        show(&p)?;
    }
    Ok(Val::UNDEF)
}

fn dropdown_clicked(_: Val, args: &[Val]) -> R {
    if let (Some(p), Some(&e)) = (state().parts, args.first()) {
        let target = events::ev(e)?.current_target;
        let clicked = [p.fps, p.fullscreen].into_iter().find(|d| is_child(target, d.panel));
        let was = state().open.map(|d| d.panel.obj_ptr());
        open_list(&p, clicked.filter(|d| was != Some(d.panel.obj_ptr())))?;
    }
    Ok(Val::UNDEF)
}

fn choice_clicked(_: Val, args: &[Val]) -> R {
    if let (Some(p), Some(&e)) = (state().parts, args.first()) {
        let target = events::ev(e)?.current_target;
        let choice = |d: &Dropdown| d.rows().iter().position(|&r| is_child(target, r));
        if let Some(i) = choice(&p.fps) {
            settings::set_max_fps(settings::FPS_CHOICES[i]);
        } else if let Some(i) = choice(&p.fullscreen) {
            // (the window follows at its next drawing if it is fullscreen)
            settings::set_exclusive_fullscreen(FULLSCREENS[i].0);
        }
        open_list(&p, None)?;
        show(&p)?;
    }
    Ok(Val::UNDEF)
}

fn pressed(_: Val, args: &[Val]) -> R {
    if let (Some(d), Some(p), Some(&e)) = (state().open, state().parts, args.first()) {
        let mut o = events::ev(e)?.target.obj_ptr();
        while !o.is_null() {
            if o == d.list.obj_ptr() || o == d.panel.obj_ptr() {
                return Ok(Val::UNDEF);
            }
            o = disp(unsafe { &*o }).parent;
        }
        open_list(&p, None)?;
    }
    Ok(Val::UNDEF)
}

// ------------------------------------------------------------------ loading

/// Once the game has begun to load a battle, its first
/// `extraWaitingForHints` frames only give time to read the tip on the
/// loading screen. Take them out, unless the screen tells the player that
/// something they chose was not used (battle traits that cannot be had in a
/// trial or on that field): anything there that is not one of the game's
/// general tips.
fn skip_wait() -> RF<()> {
    let gv = class(GAME, "GV")?;
    if get(gv, "isAsyncThreadRunning")? != Val::bool(true) {
        return Ok(());
    }
    let builder = class(&format!("{GAME}.utils"), "GroundTextureBuilder")?;
    let wait = num(builder, "extraWaitingForHints")?;
    if !(wait > 0.0) || !only_a_tip(gv)? {
        return Ok(());
    }
    set(builder, "extraWaitingForHints", Val::int(0))?;
    // the percentage shown counts them
    for name in ["progressWaiting", "progressWaitingMax"] {
        set(gv, name, Val::num((num(gv, name)? - wait).max(0.0)))?;
    }
    Ok(())
}

/// Whether the loading screen shows one of the game's tips, or nothing.
fn only_a_tip(gv: Val) -> RF<bool> {
    let shown = get(gv, "main.mcAsyncThreadProgressBar.tfAdvice.text")?;
    if shown.as_str().is_none_or(|s| s.chars.is_empty()) {
        return Ok(true);
    }
    let tips = get(class(&format!("{GAME}.utils"), "AdviceOracle")?, "advices")?;
    Ok(call(tips, "indexOf", &[shown])?.numv() >= 0.0)
}

// ------------------------------------------------------------------ the fps meter

/// What the game's fps meter ("Show fps meter", shown during battles)
/// begins with.
const GAME_METER: &str = "fpsAvg10: ";

/// The game's meter counts the game's own steps, 30 a second however many
/// frames are drawn between them. Show the frames drawn first, then the
/// game's number (and its note that it lowered the quality).
fn fps_meter() -> RF<()> {
    let shown = crate::window::shown_fps();
    if shown == 0 || get(class(GAME, "Prefs")?, "hcShowFps")? != Val::bool(true) {
        return Ok(());
    }
    let core = get(class(GAME, "GV")?, "ingameCore")?;
    if core.is_nullish() {
        return Ok(());
    }
    let frame = get(core, "cnt.mcIngameFrame")?;
    if frame.is_nullish() {
        return Ok(());
    }
    let field = get(frame, "tfManaPoolLevel")?;
    let old = crate::conv::to_rust_string(get(field, "text")?)?;
    if let Some(game) = old.strip_prefix(GAME_METER) {
        set(field, "text", text(&meter_text(shown, crate::render::gpu::active(), game)))?;
    }
    Ok(())
}

fn meter_text(shown: u32, gpu: bool, game: &str) -> String {
    // drawing on the CPU is the fallback when the GPU cannot (short: the
    // field has room for some 24 letters)
    format!("{} {shown}, game {game}", if gpu { "fps" } else { "cpu" })
}

// ------------------------------------------------------------------ every frame

/// After each game frame: add the section once the Options screen exists,
/// and do for it what the screen does for its own panels.
pub fn tick() {
    let s = state();
    if s.failed {
        return;
    }
    let Some(p) = s.parts else {
        match build() {
            Ok(None) => {}
            Ok(Some(p)) => {
                s.parts = Some(p);
                vm().root_hooks.push(trace);
                check(show(&p));
            }
            Err(_) => {
                s.failed = true;
                check(Err(crate::object::Thrown));
            }
        }
        return;
    };
    if settings::skip_hints() {
        check(skip_wait());
    }
    check(fps_meter());
    let shown = p.mc.as_obj().is_some_and(|o| !disp(o).parent.is_null());
    if shown || s.open.is_some() {
        s.failed = !check(update(&p, shown));
    }
}

fn update(p: &Parts, shown: bool) -> RF<()> {
    // the list does not stay when the screen is closed or scrolled
    if let Some(d) = state().open {
        if !shown || num(d.panel, "y")? != state().open_y {
            open_list(p, None)?;
        }
    }
    if !shown {
        return Ok(());
    }
    if let Some(d) = state().open {
        let (x, y) = (num(d.list, "mouseX")?, num(d.list, "mouseY")?);
        let h = CHOICE_H * d.n as f64;
        let inside = (0.0..PANEL_W).contains(&x) && (0.0..h).contains(&y);
        let over = inside.then(|| (y / CHOICE_H) as usize);
        for (i, &row) in d.rows().iter().enumerate() {
            highlight(row, over == Some(i))?;
        }
        if inside {
            // the screen lights the panel under the pointer: not through
            // the list
            let items = get(p.mc, "arrCntContents")?;
            for i in 0..get(items, "length")?.numv() as u32 {
                let item = props::get_rt(items, &NsSpec::One(NS_PUBLIC), Val::uint(i))?;
                if props::has_property(item, vm().intern("plate")) {
                    highlight(item, false)?;
                }
            }
            hide_info(p)?;
        }
        highlight(d.panel, true)?;
        return Ok(());
    }
    let lit = |panel: Val| -> RF<bool> { Ok(num(panel, "plate.currentFrame")? == 2.0) };
    if lit(p.vsync)? {
        show_info(p, "Draws in step with the screen's refresh.\nTurning it off lowers input delay, but the picture may tear")?;
    } else if lit(p.fps.panel)? {
        show_info(p, "Most frames drawn per second. Movement is smoothed up to this rate; the game's speed does not change.\n\nWith vertical sync on, the screen's refresh rate is the upper limit")?;
    } else if lit(p.lanczos)? {
        show_info(p, "Enlarges the game's low-resolution pictures (such as the battlefield ground) smoothly with a Lanczos filter, instead of as blocky squares.\n\nPictures already made keep their look until the game makes them again (for example, at the next battle)")?;
    } else if lit(p.trees)? {
        show_info(p, "Draws the battlefield's trees at the screen's full resolution.\n\nWhen off, trees are drawn at the game's own resolution and enlarged like the ground around them, so the whole battlefield has the same look.\n\nTakes effect at the next battle")?;
    } else if lit(p.hints)? {
        show_info(p, "Loads levels as fast as possible instead of waiting the obligatory 2 second timer for viewing a loading hint.\n\nStill waits when the loading screen has something important to say.")?;
    } else if lit(p.fullscreen.panel)? {
        show_info(p, "Change the default fullscreen type when turning on fullscreen.")?;
    }
    Ok(())
}

fn highlight(panel: Val, on: bool) -> RF<()> {
    let plate = get(panel, "plate")?;
    let want = if on { 2 } else { 1 };
    if num(plate, "currentFrame")? != want as f64 {
        call(plate, "gotoAndStop", &[Val::int(want)])?;
    }
    Ok(())
}

/// The game's information panel with a text of ours (the game takes it away
/// before its next frame, as it does with its own).
fn show_info(p: &Parts, s: &str) -> RF<()> {
    let info = get(class(GAME, "GV")?, "mcInfoPanel")?;
    call(info, "reset", &[Val::int(480), Val::num(0xFF00_0000u32 as f64)])?;
    call(info, "addTextfield", &[Val::int(GOLD), text(s), Val::bool(false), Val::int(12), Val::NULL, Val::int(-1)])?;
    call(p.mc, "addChild", &[info])?;
    call(info, "doEnterFrame", &[])?;
    Ok(())
}

fn hide_info(p: &Parts) -> RF<()> {
    let info = get(class(GAME, "GV")?, "mcInfoPanel")?;
    if is_child(info, p.mc) {
        call(p.mc, "removeChild", &[info])?;
    }
    Ok(())
}

// ------------------------------------------------------------------ fullscreen

/// The window's own keys (F11, Alt+Enter) changed fullscreen: the game's
/// option follows, so that it is shown (and saved) as it is.
pub fn fullscreen_changed(full: bool) {
    let Some(p) = state().parts else { return };
    let follow = || -> RF<()> {
        set(class(GAME, "Prefs")?, "fullScreen", Val::bool(full))?;
        call(p.scr, "renderBooleanOptions", &[])?;
        Ok(())
    };
    check(follow());
}
