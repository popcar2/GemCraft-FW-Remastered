<p align="center">
  <img src="crates/runtime/assets/icon.png" width="128" height="128" alt="Gemcraft Frostborn Wrath Remastered icon">
</p>

<h1 align="center">Gemcraft Frostborn Wrath Remastered</h1>

<p align="center">A fan-made remaster of <i>GemCraft: Frostborn Wrath</i> for Windows and Linux.</p>

---

## Improvements Included

- **Uncapped FPS** - The game is no longer capped at 30fps. All movement is interpolated and runs as smoothly as your screen allows.
- **Better performance** - The picture is drawn by the graphics card and the heaviest parts of the game run on several cores. A field with 5,000 monsters keeps running at full speed.
- **Sharper graphics** - Everything runs at your native resolution with sharper text and vector art. Bitmaps are smoothed with the Lanczos filter.
- **Native Linux version**
- **Remaster Options** - A new section in the game's Options menu: vertical sync, max FPS, the Lanczos filter, sharper trees, skipping the wait for loading hints, and exclusive or borderless fullscreen.

The game itself is unchanged: same rules, same numbers, same saves.

## Installation

1. Put `Gemcraft-FW-Remastered` (`.exe` on Windows) inside the game folder, next to the old EXE. You can find it on Steam by Right Click --> Manage --> Browse Local Files.
2. Run it. The first launch takes a few seconds longer as it recompiles the game's old code. The result is kept in a `gcfw-cache` folder.

Alt+Enter or F11 toggles fullscreen.

## How it works

This is a Rust recompilation of GemCraft, using Ruffle as a base. On first launch it translates the game's ActionScript 3 bytecode into native x86-64 code with Cranelift and caches the result. After that it runs the game directly, with no Adobe Flash or AIR runtime. The functions that slowed the game down most are rewritten in Rust and were checked against the translated originals, frame by frame, for identical results.

Vector art is drawn at native resolution, while bitmap art is smoothed with the Lanczos filter. The game logic still runs at 30 ticks per second, and movement is interpolated to your screen's refresh rate.

## Building

```sh
cargo build --release
```

Copy `target/release/Gemcraft-FW-Remastered` (`.exe` on Windows) into the game's folder, next to `GemCraft Frostborn Wrath.swf`, and run it.

Run `Gemcraft-FW-Remastered --help` to list developer options.

## License

MIT. See [LICENSE](LICENSE) for the Ruffle credit, and [THIRD-PARTY-LICENSES.md](THIRD-PARTY-LICENSES.md) for the dependencies.

This repository contains no part of the game. You need your own copy of *GemCraft: Frostborn Wrath*. The program reads it on your machine.

---

🤖 Yes, AI was used to make this 🤖
