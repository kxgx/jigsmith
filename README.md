<div align="center">

<img src="./public/logo.svg" height="64" alt="JigSmith logo" />

# JigSmith

**Turn a PCB 3D model into a 3D-printable through-hole soldering fixture**
*STEP assembly parsing · real B-rep booleans · live three.js preview · no cloud*

[简体中文](README.zh-CN.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [🐛 Issues](https://github.com/kxgx/jigsmith/issues) · [📝 Releases](https://github.com/kxgx/jigsmith/releases) · [📄 License](./LICENSE)

[![CI](https://github.com/kxgx/jigsmith/actions/workflows/ci.yml/badge.svg)](https://github.com/kxgx/jigsmith/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-3E7D62.svg)](./LICENSE)
[![Tauri 2](https://img.shields.io/badge/Tauri-2.x-24C8DB.svg)](https://tauri.app)
[![Vue 3](https://img.shields.io/badge/Vue-3-42b883.svg)](https://vuejs.org)
[![Rust](https://img.shields.io/badge/Rust-stable-DEA584.svg)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20macOS%20%7C%20Linux-3E7D62)](#-quick-start)

</div>

---

## 📌 Overview

JigSmith is a desktop tool that generates a **through-hole soldering fixture from a
PCB's 3D STEP model**. Drop the board's 3D model onto the window and get a base
that holds the board component-side down, solder-side up and flush with the
fixture's top surface.

The problem is specific: hand-soldering THT parts is not hard because of the
soldering, it is hard because **the board will not sit flat or stay still** — the
parts underneath prop it up and it rocks as soon as you press. Doing this in CAD
means hundreds of boolean cuts, slow and prone to undercuts. JigSmith changes the
rule:

- **THT parts** (pins going through the board, or a board hole under the part) →
  must be exact: one snug pocket per part, 0.4 mm of clearance from the pocket
  floor to the lowest point of the part;
- **SMD parts** (everything else) → no need for precision: parts on the same level
  that are closer than the merge gap are merged into one large pocket. Fewer
  booleans, and dropping the board in becomes trivial (straight walls, no
  undercuts).

A board with 70 components takes **about 2 seconds** (0.25 s parsing + 1.7 s
booleans and meshing) and exports a sliceable STL.

> JigSmith is a rebuild of [Mason](https://github.com/NingZiXi/mason) (MIT): the
> Tauri 2 + Vue 3 shell stays, while the Python "stencil / tray" geometry engine is
> replaced by **[solidcore](https://github.com/tangency-labs/solidcore)**, the
> B-rep kernel used by SolidCraft and a Rust port of NVIDIA's SMLib.

## ✨ Features

### Tight pockets for THT parts

- THT parts are detected automatically: **pins crossing the board** (the part's
  bounding box spans the board plane) or **a board hole under the part's
  footprint** — either condition is enough;
- One pocket per THT part, 0.15 mm clearance per side by default, 0.40 mm from the
  pocket floor to the lowest point of the part;
- Pocket floors snap up to a 0.5 mm step, so a hundred 0.1 mm ledges do not shred
  the surface.

### Merged pockets for SMD parts

- SMD pockets on the same level (with "single SMD level" on, every SMD part shares
  one floor) that are closer than 1.0 mm edge-to-edge are merged;
- Merged pockets have a size cap (12 mm by default) so a row does not turn into one
  long channel;
- With "single SMD level" off, parts are bucketed by height and each bucket gets
  its own floor — better for boards with very different part heights.

### A real B-rep kernel

- The plate and every pocket are `solidcore` boxes, cut with a real
  `boolean_difference`, then welded by `TessPlan::welded` into a **single closed
  shell** (the unit test checks that every edge is shared by exactly two triangles,
  see `kernel.rs`);
- Pocket boxes are clipped to the plate first, degenerate and out-of-bounds boxes
  are dropped, and a pocket the kernel refuses is reported and stops further cuts
  instead of silently producing bad geometry;
- The dependency is pinned to one `solidcore` revision, so the app builds offline
  after the first build.

### UI and engineering

- Three steps: **drop a STEP → tune parameters → generate / export**; after
  analysis the board is shown as green/orange boxes before the solid is built;
- Live three.js preview, grid and axes aligned with the part's bottom face (Z = 0);
- Startup failures are never silent: a log is written next to the exe (then
  `%TEMP%`, then `%LOCALAPPDATA%`) and a native message box explains the failure;
- WebView2 data directory falls back three times (`%LOCALAPPDATA%` → `%TEMP%` →
  `JigSmithData` next to the exe), so it also starts under a restricted token;
- Every pocket parameter is adjustable: clearances, depth clearance, step, merge
  gap, merge cap, rim, floor, plate thickness, outer corner radius (0 = square),
  board notch.

## 🖼️ Interface

![JigSmith interface](docs/gui.png)

Source model, parameters and actions on the left, three.js viewport on the right;
the status bar reports "THT parts → tight pockets / SMD parts → merged pockets /
triangle count".

## 🛠️ Quick start

### Requirements

| Dependency | Version | Notes |
|---|---|---|
| Rust | ≥ 1.100 | stable, MSVC toolchain on Windows |
| Node.js | ≥ 22 | builds the frontend |
| WebView2 | installed | ships with Windows 10/11 |

### Development

```bash
npm ci
npm run tauri dev
```

### Packaging

```bash
npm run tauri build                 # installers + exe
npm run tauri build -- --no-bundle  # exe only
```

> The first build takes 10–20 minutes (`solidcore` is a full B-rep kernel);
> incremental builds are fast. On Windows the unsigned exe triggers SmartScreen's
> "unknown publisher" prompt; run `scripts/sign-local.ps1` to self-sign it once
> (after every rebuild).

### Command line (no window)

```bash
cd src-tauri
cargo run --release --example report -- "board.step"                 # parse report
cargo run --release --example report -- "board.step" --jig out.stl   # fixture STL
```

## 📖 Workflow

1. **Insert the parts first**: push every THT part into the board on the bench;
2. Open JigSmith and pick (or drop) the board's 3D STEP model;
3. Check the analysis: board size, solid count, component count, THT/SMD split,
   hole count;
4. Adjust parameters if needed (defaults fit most 1.6 mm boards);
5. Click "Generate", inspect the pockets in the viewport, then "Export STL";
6. Flip the board and lower it onto the alignment pocket — the board face is flush
   with the fixture top;
7. Solder the pins one by one, then lift the board from the notches on both sides.

## 🏗️ Architecture

```
STEP file
  │  tht/step.rs           minimal ISO-10303-21 parser: entity table + reference walk, bboxes only
  │  tht/step_assembly.rs  assembly tree: NEXT_ASSEMBLY_USAGE_OCCURRENCE + ITEM_DEFINED_TRANSFORMATION
  │  tht/recipe.rs         component grouping, THT/SMD decision, pocket merging, plate thickness
  │  tht/kernel.rs         plate - N pocket boxes = Brep (solidcore boolean_difference) → welded mesh
  │  tht/mod.rs            Tauri commands, STEP cache, preview files (with restricted-token fallback)
  ▼
STL
```

### Key files

| File | Purpose |
|---|---|
| `src-tauri/src/tht/step.rs` | STEP reading: entity table, reference walk, bounding boxes |
| `src-tauri/src/tht/step_assembly.rs` | Assembly transforms and instance grouping |
| `src-tauri/src/tht/recipe.rs` | Fixture recipe: who gets a tight pocket, what merges, plate thickness |
| `src-tauri/src/tht/kernel.rs` | solidcore booleans + tessellation + welding |
| `src-tauri/src/lib.rs` | Startup, crash log, window and WebView2 data directory |
| `src/App.vue` | Main screen and flow |
| `src/components/StlViewer.vue` | three.js preview (grid, axes, camera framing) |

## 🧪 Tests

```bash
cd src-tauri
cargo test --release --lib     # 28 unit tests: parser caps, path checks, parameters, recipe, booleans, closed shell
npm run build                  # frontend build (vite)
```

## 📁 Project layout

```
jigsmith/
├─ src/                  Vue 3 UI (App.vue, components/, api.ts)
├─ src-tauri/
│  ├─ src/lib.rs         startup, logging, window
│  ├─ src/tht/           fixture engine (STEP → recipe → solidcore → STL)
│  ├─ examples/report.rs CLI example
│  └─ tauri.conf.json    window, bundling, asset protocol scope
├─ docs/                 screenshots and an example fixture
├─ scripts/              local signing script
└─ public/, index.html   frontend entry
```

## ❓ FAQ

**The window never appears after a double click.**
Check `jigsmith-startup.log` next to the exe (then `%TEMP%\jigsmith-startup.log`).
If not even the log exists, SmartScreen or an antivirus blocked the process before
it started — click "More info → Run anyway", or run `scripts/sign-local.ps1`.

**"Unknown publisher / unknown signature".**
The exe is not code-signed. Windows blocks every new build without reputation;
use `scripts/sign-local.ps1` locally, and an OV/EV certificate for public
releases.

**The pockets are larger than the parts.**
Bounding box plus per-side clearance: 0.15 mm for THT, 0.35 mm for merged SMD
pockets by default. Both are adjustable.

**Will an irregular board (notches, rounded corners) wobble?**
The alignment pocket follows the board's **bounding box** (+0.25 mm), so irregular
boards keep a small margin. Add dowel pins if you need more precision.

**The component side was detected the wrong way round.**
Set "Component side" to "components on top / on bottom" to force it; auto mode
votes by the centres of the component bounding boxes.

**Double-sided boards?**
Single-sided fixtures for now: only the downward face is processed, and parts on
the other side are reported as a count in the notes.

## ⚠️ Known limitations

- The alignment pocket uses the board bounding box, so irregular boards keep a
  small margin;
- SMD merging works on bounding boxes, so large modules leave extra space around
  them;
- The STEP file must be an **assembly** (EasyEDA/JLCPCB, Altium and KiCad exports
  all are); parts are approximated by AABBs (rotated parts are slightly larger),
  and files in inches or metres are rejected;
- Only STL export. `solidcore` can write STEP; wiring in
  `solidcore-step-export` would add it.

## 📄 License

[MIT](./LICENSE). The desktop shell and build chain come from
[Mason](https://github.com/NingZiXi/mason) (MIT), the icon from `public/logo.svg`; the geometry kernel is
[solidcore](https://github.com/tangency-labs/solidcore) (Apache-2.0). See
[THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md).

## 🙏 Credits

- [Mason](https://github.com/NingZiXi/mason) — desktop shell and build chain;
- The application icon is generated from `public/logo.svg`;
- [solidcore](https://github.com/tangency-labs/solidcore) — B-rep kernel (Rust port
  of NVIDIA SMLib, Apache-2.0);
- [Tauri](https://tauri.app), [Vue 3](https://vuejs.org),
  [Element Plus](https://element-plus.org), [three.js](https://threejs.org).

<div align="center">

If this tool saved you a few hours, a ⭐ is welcome.

</div>
