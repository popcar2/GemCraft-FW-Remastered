<p align="center">
  <img src="crates/runtime/assets/icon.png" width="128" height="128" alt="Gemcraft Frostborn Wrath Remastered icon">
</p>

<h1 align="center">Gemcraft Frostborn Wrath Remastered</h1>

<p align="center">A fan-made remaster of <i>GemCraft: Frostborn Wrath</i> for Windows and Linux.</p>

---

This repository contains no part of the game. You need your own copy of *GemCraft: Frostborn Wrath*. The program reads your copy and runs it.

## Improvements Included

- **Uncapped FPS** - The game is no longer capped at 30fps, all movement is interpolated and the game runs smoothly at 60+ FPS.
- **Significantly better performance** - Runs smoothly even with tens of thousands of monsters onscreen. No longer a powerpoint presentation in your endless runs.
- **Sharper Graphics** - Everything runs at your native resolution with sharper text and vector art. Bitmaps are smoothed with the Lanczos filter.
- **Faster load times**
- **Native Linux version**

## Installation

1. Download the EXE from [releases](https://github.com/popcar2/Gemcraft-CS-Remastered/releases/latest)
2. Put it inside the game folder, next to the old EXE. You can find it on Steam by Right Click --> Manage --> Browse Local Files.
3. Run it. The first launch might take a minute as it recompiles the game's old code.

## Simple benchmark (yes, it really is faster)

With 50,000 monsters on screen at the exact same time:

| --- | Original | Remaster, uncapped |
|---|---|---|
| Frame rate | ~3 fps | ~280 fps average |
| Game logic | ~3 steps/s | ~30 steps/s (full speed) |
| Time per game step | ~338 ms* | ~19 ms |

## How it works

Essentially, this is a Rust recompilation of Gemcraft, using Ruffle as a base. On first launch it translates the game's ActionScript 3 bytecode into native x86-64 code with Cranelift and caches the result. After that it runs the game directly with no Adobe Flash or AIR runtime, leading to much better performance. Functions that bottlenecked the whole game are rewritten in Rust but checked frame-by-frame to output exactly the same values, and parallelized so intensive parts of the game run off the main thread.

The base game logic still runs at 30 ticks per second, but all movement is interpolated to your screen's refresh rate for much smoother visuals. Vector art is drawn at native resolution, while bitmap art is smoothed with the Lanczos filter.

## Building

```sh
cargo build --release
```

Copy `Gemcraft-FW-Remastered` (`.exe` on Windows) into the game's folder, next to `GemCraft Frostborn Wrath.swf`, and run it.

Run `Gemcraft-FW-Remastered --help` to list developer options.

## License

MIT. See [LICENSE](LICENSE) for the Ruffle credit, and [THIRD-PARTY-LICENSES.md](THIRD-PARTY-LICENSES.md) for the dependencies.

---

🤖 Yes, AI was used to make this 🤖
