//! JigSmith's fixture engine: a STEP board in, a printable fixture out.

pub mod kernel;
pub mod recipe;
pub mod step;
pub mod step_assembly;

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::Manager;

use kernel::{Plate, Rect};
use step::{SolidBox, StepDoc};
use step_assembly::PlacedSolid;

#[derive(Default)]
pub struct Engine {
    cache: Mutex<Option<(String, u64, Parsed)>>,
}

struct Parsed {
    doc: StepDoc,
    solids: Vec<PlacedSolid>,
    notes: Vec<String>,
}

impl Engine {
    /// Parse `path` (if the cache does not already hold it) and run `f` on the
    /// result with the cache locked. The lock is held for the whole operation:
    /// generation takes well under a second, and serialising the commands is
    /// what keeps a "generate A while analysing B" from silently using B's
    /// geometry for A.
    fn with_parsed<T>(
        &self,
        path: &str,
        f: impl FnOnce(&Parsed) -> Result<T, String>,
    ) -> Result<T, String> {
        let meta = std::fs::metadata(path).map_err(|e| format!("无法打开 {path}：{e}"))?;
        // Modified time in nanoseconds, folded with the file size: a file edited
        // twice within the same second still invalidates the cache.
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0)
            ^ meta.len().wrapping_mul(1_000_003);
        let mut guard = self
            .cache
            .lock()
            .map_err(|_| "STEP 缓存已损坏，请重启 JigSmith".to_string())?;
        let fresh = match guard.as_ref() {
            Some((cached, cached_mtime, _)) => cached == path && *cached_mtime == mtime,
            None => false,
        };
        if !fresh {
            let (doc, mut notes) = step::parse_file(path)?;
            let (mut solids, more) = step_assembly::world_solids(&doc);
            if solids.is_empty() {
                let (flat, flat_notes) = doc.solids();
                solids = flat
                    .into_iter()
                    .enumerate()
                    .map(|(i, bounds)| PlacedSolid {
                        bounds,
                        component: i as u32,
                        world: identity_mat(),
                    })
                    .collect();
                notes.extend(flat_notes);
            }
            notes.extend(more);
            if solids.len() < 2 {
                return Err(format!(
                    "found only {} closed solid(s) in {path}; export the board's 3D model (STEP) with components",
                    solids.len()
                ));
            }
            *guard = Some((path.to_string(), mtime, Parsed { doc, solids, notes }));
        }
        let (_, _, parsed) = guard.as_ref().ok_or("STEP 缓存为空")?;
        f(parsed)
    }
}

// ---------------------------------------------------------------------------
// Board frame
// ---------------------------------------------------------------------------

/// A human-readable warning when several solids could be the board.
fn board_note(parsed: &Parsed, chosen: usize) -> Option<String> {
    let candidates = board_candidates(&parsed.solids);
    if candidates.len() <= 1 {
        return None;
    }
    // Rank by footprint area, the same rule detect_board uses, so "the 1st" means
    // "the biggest candidate" rather than "the lowest solid index".
    let mut by_area: Vec<(usize, f64)> = candidates
        .iter()
        .map(|i| {
            let size = parsed.solids[*i].bounds.size();
            (*i, size[0] * size[1])
        })
        .collect();
    by_area.sort_by(|a, b| b.1.total_cmp(&a.1));
    let rank = by_area.iter().position(|(i, _)| *i == chosen)? + 1;
    Some(format!(
        "有 {} 个又薄又大的实体，按面积把第 {} 大的当成了板体；如果选错了，请先裁掉干扰实体再导入",
        candidates.len(),
        rank
    ))
}

fn detect_board(solids: &[PlacedSolid]) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    for (i, s) in solids.iter().enumerate() {
        let size = s.bounds.size();
        if size[2] <= 0.4 || size[2] > 5.0 {
            continue;
        }
        let area = size[0] * size[1];
        if best.is_none_or(|(_, a)| area > a) {
            best = Some((i, area));
        }
    }
    best.map(|(i, _)| i)
}

/// Thin, board-sized solids that could plausibly be the board. When more than
/// one qualifies, the biggest wins but the others are worth mentioning: a large
/// shield can out-measure the real board and there is no manual override yet.
fn board_candidates(solids: &[PlacedSolid]) -> Vec<usize> {
    solids
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            let size = s.bounds.size();
            let area = size[0] * size[1];
            size[2] > 0.4 && size[2] <= 5.0 && area > 25.0
        })
        .map(|(i, _)| i)
        .collect()
}

struct Frame {
    cx: f64,
    cy: f64,
    flip: bool,
    board_min_z: f64,
    board_max_z: f64,
}

impl Frame {
    /// `side`: `None` decides from the solids (majority above the board's top),
    /// `Some(true)` always flips (components on +Z), `Some(false)` never does.
    fn new(board: &SolidBox, components: &[SolidBox], side: Option<bool>) -> Self {
        let mut above = 0usize;
        let mut below = 0usize;
        for s in components {
            // Skip wafer-thin geometry (silk, paste, pads): it used to outvote
            // the real parts and flip the whole fixture onto the wrong face.
            let size = s.size();
            if size[2] < 0.12 || size[0] * size[1] < 0.2 {
                continue;
            }
            let c = s.center()[2];
            if c > board.max[2] {
                above += 1;
            } else if c < board.min[2] {
                below += 1;
            }
        }
        let flip = side.unwrap_or(above >= below);
        Self {
            cx: (board.min[0] + board.max[0]) * 0.5,
            cy: (board.min[1] + board.max[1]) * 0.5,
            flip,
            board_min_z: board.min[2],
            board_max_z: board.max[2],
        }
    }
    /// X of a STEP point in fixture coordinates.
    fn x(&self, s: &SolidBox) -> (f64, f64) {
        (s.min[0] - self.cx, s.max[0] - self.cx)
    }
    /// Y of a STEP point in fixture coordinates (mirrored when the board flips).
    fn y(&self, s: &SolidBox) -> (f64, f64) {
        if self.flip {
            (self.cy - s.max[1], self.cy - s.min[1])
        } else {
            (s.min[1] - self.cy, s.max[1] - self.cy)
        }
    }
    /// (closest, deepest) distance of the solid below the board's component face.
    fn depth(&self, s: &SolidBox) -> (f64, f64) {
        if self.flip {
            (s.min[2] - self.board_max_z, s.max[2] - self.board_max_z)
        } else {
            (self.board_min_z - s.max[2], self.board_min_z - s.min[2])
        }
    }
    fn point(&self, p: [f64; 3]) -> [f64; 2] {
        let x = p[0] - self.cx;
        let y = if self.flip {
            self.cy - p[1]
        } else {
            p[1] - self.cy
        };
        [x, y]
    }
}

// ---------------------------------------------------------------------------
// Parameters from the UI
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ParamsDto {
    pub well_clearance: f64,
    pub smd_clearance: f64,
    pub tht_clearance: f64,
    pub depth_clearance: f64,
    pub depth_step: f64,
    pub merge_gap: f64,
    pub merge_extent: f64,
    pub smd_single_level: bool,
    pub height_tol: f64,
    pub rim: f64,
    pub floor: f64,
    pub thickness: f64,
    pub corner_radius: f64,
    pub notch: bool,
    /// "auto" (default) decides from the model; "top"/"bottom" force the face.
    pub component_side: Option<String>,
}

impl Default for ParamsDto {
    fn default() -> Self {
        let p = recipe::Params::default();
        Self {
            well_clearance: p.well_clearance,
            smd_clearance: p.smd_clearance,
            tht_clearance: p.tht_clearance,
            depth_clearance: p.depth_clearance,
            depth_step: p.depth_step,
            merge_gap: p.merge_gap,
            merge_extent: p.merge_extent,
            smd_single_level: p.smd_single_level,
            height_tol: p.height_tol,
            rim: p.rim,
            floor: p.floor,
            thickness: p.thickness,
            corner_radius: p.corner_radius,
            notch: p.notch,
            component_side: None,
        }
    }
}

impl ParamsDto {
    fn to_recipe(&self) -> recipe::Params {
        recipe::Params {
            well_clearance: self.well_clearance.clamp(0.05, 5.0),
            smd_clearance: self.smd_clearance.clamp(0.0, 5.0),
            tht_clearance: self.tht_clearance.clamp(0.0, 5.0),
            depth_clearance: self.depth_clearance.clamp(0.0, 20.0),
            depth_step: if self.depth_step > 0.0 {
                self.depth_step.min(20.0)
            } else {
                0.01
            },
            merge_gap: self.merge_gap.clamp(0.0, 20.0),
            merge_extent: if self.merge_extent <= 0.0 {
                0.0
            } else {
                self.merge_extent.clamp(2.0, 500.0)
            },
            smd_single_level: self.smd_single_level,
            height_tol: self.height_tol.clamp(0.01, 5.0),
            // Upper bounds keep a hostile or fat-fingered value from asking the
            // kernel for a table-sized plate.
            rim: self.rim.clamp(2.0, 100.0),
            floor: self.floor.clamp(1.0, 50.0),
            thickness: self.thickness.clamp(0.0, 200.0),
            corner_radius: self.corner_radius.clamp(0.0, 50.0),
            notch: self.notch,
            notch_width: 10.0,
            notch_depth: 3.0,
        }
    }
}

// ---------------------------------------------------------------------------
// Replies
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone)]
pub struct BoardDto {
    pub w: f64,
    pub d: f64,
    pub t: f64,
}

#[derive(Serialize, Clone)]
pub struct ComponentDto {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub d: f64,
    pub h: f64,
    pub tht: bool,
}

#[derive(Serialize)]
pub struct Analysis {
    pub board: BoardDto,
    pub solids: usize,
    pub components: usize,
    pub tht: usize,
    pub smd: usize,
    pub holes: usize,
    pub frame_flipped: bool,
    pub notes: Vec<String>,
    pub preview: Vec<ComponentDto>,
}

#[derive(Serialize)]
pub struct FixtureStats {
    pub plate_w: f64,
    pub plate_d: f64,
    pub plate_t: f64,
    pub board_w: f64,
    pub board_d: f64,
    pub board_t: f64,
    pub components: usize,
    pub tht: usize,
    pub smd: usize,
    pub smd_pockets: usize,
    pub tht_pockets: usize,
    pub holes: usize,
    pub triangles: usize,
    pub volume_mm3: f64,
    pub mass_g: f64,
    /// Preview STL, always inside the app cache (the asset protocol's scope).
    pub stl_path: String,
    /// Where the last export went, when the last call was `save_fixture`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saved_path: Option<String>,
    pub notes: Vec<String>,
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

/// Identity transform for solids that were never placed by an assembly.
fn identity_mat() -> step_assembly::Mat4 {
    let mut m = [[0.0f64; 4]; 4];
    for (i, row) in m.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    m
}

/// Network shares, device paths and DOS device names are never where a user
/// means to read a board from or write a fixture to, and a `\\server\share`
/// write can spray credentials at whatever answers.
fn reject_odd_path(raw: &str) -> Result<(), String> {
    if raw.starts_with("\\\\") || raw.starts_with("//") {
        return Err("不支持网络路径或设备路径".into());
    }
    // Take the final segment by hand: on Linux a Windows path is a single
    // component, and this check has to behave the same on every runner.
    let last = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let stem = last
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"];
    let numbered = ["COM", "LPT"]
        .iter()
        .any(|p| stem.starts_with(p) && stem.len() == 4 && stem.as_bytes()[3].is_ascii_digit());
    if reserved.contains(&stem.as_str()) || numbered {
        return Err("文件名是 Windows 保留设备名".into());
    }
    Ok(())
}
/// A STEP path the UI handed us: absolute, the right extension, no traversal.
fn check_step_path(path: &str) -> Result<(), String> {
    reject_odd_path(path)?;
    let p = PathBuf::from(path);
    if !p.is_absolute() {
        return Err("请提供 STEP 文件的绝对路径".into());
    }
    if p.components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err("路径里不允许出现 ..".into());
    }
    let ext = p
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if ext != "step" && ext != "stp" {
        return Err("只支持 .step / .stp 文件".into());
    }
    Ok(())
}

/// Where the user asked to save: absolute, an existing folder, `.stl` only.
fn check_target(target: &str) -> Result<PathBuf, String> {
    reject_odd_path(target)?;
    let p = PathBuf::from(target);
    if !p.is_absolute() {
        return Err("请提供保存位置的绝对路径".into());
    }
    if p.components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err("保存路径里不允许出现 ..".into());
    }
    let ext = p
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if ext != "stl" {
        return Err("只能导出 .stl 文件".into());
    }
    let parent = p.parent().ok_or("保存路径没有目录部分")?;
    if !parent.is_dir() {
        return Err(format!("保存目录不存在：{}", parent.display()));
    }
    Ok(p)
}

fn board_and_parts(
    parsed: &Parsed,
    side: Option<bool>,
) -> Result<(usize, Frame, Vec<usize>), String> {
    let idx = detect_board(&parsed.solids).ok_or("没有找到板体：这个 STEP 里没有又薄又大的实体")?;
    let board = parsed.solids[idx].bounds;
    let others: Vec<usize> = (0..parsed.solids.len()).filter(|i| *i != idx).collect();
    let comps: Vec<SolidBox> = others.iter().map(|i| parsed.solids[*i].bounds).collect();
    let frame = Frame::new(&board, &comps, side);
    Ok((idx, frame, others))
}

/// `"auto"` / `"top"` / `"bottom"` → the frame's side override.
fn side_override(value: Option<&str>) -> Option<bool> {
    match value.unwrap_or("auto").to_ascii_lowercase().as_str() {
        "top" => Some(true),
        "bottom" => Some(false),
        _ => None,
    }
}

fn holes_for(parsed: &Parsed, board_idx: usize, frame: &Frame) -> Vec<[f64; 2]> {
    let placed = parsed.solids[board_idx];
    let board = placed.bounds;
    // The board's own occurrence may translate or rotate it: cylinders live in
    // the board's local space, so look them up there and map them to world.
    let inv = step_assembly::inv_rigid(&placed.world);
    let mut local = SolidBox::empty();
    for i in 0..8 {
        let p = [
            if i & 1 == 0 {
                board.min[0]
            } else {
                board.max[0]
            },
            if i & 2 == 0 {
                board.min[1]
            } else {
                board.max[1]
            },
            if i & 4 == 0 {
                board.min[2]
            } else {
                board.max[2]
            },
        ];
        local.expand_point(step_assembly::apply(&inv, p));
    }
    let mut out: Vec<([f64; 2], f64)> = Vec::new();
    for cyl in parsed.doc.vertical_cylinders(&local) {
        let center = step_assembly::apply(&placed.world, cyl.center);
        let mut axis = [0.0f64; 3];
        for (i, row) in axis.iter_mut().enumerate() {
            *row = placed.world[i][0] * cyl.axis[0]
                + placed.world[i][1] * cyl.axis[1]
                + placed.world[i][2] * cyl.axis[2];
        }
        if axis[2].abs() < 0.95 {
            continue;
        }
        if !(0.2..=2.6).contains(&cyl.radius) {
            continue;
        }
        if center[2] < board.min[2] - 0.5 || center[2] > board.max[2] + 0.5 {
            continue;
        }
        let p = frame.point(center);
        let key = ((p[0] * 100.0).round(), (p[1] * 100.0).round());
        if !out
            .iter()
            .any(|(q, _)| ((q[0] * 100.0).round(), (q[1] * 100.0).round()) == key)
        {
            out.push((p, cyl.radius));
        }
    }
    out.into_iter().map(|(p, _)| p).collect()
}

/// One entry per physical component in fixture coordinates:
/// (footprint, how deep it reaches below the board face, how close it comes —
/// negative when the part runs through the board).
fn component_parts(parsed: &Parsed, frame: &Frame, others: &[usize]) -> Vec<(Rect, f64, f64)> {
    let mut merged: std::collections::HashMap<u32, (Rect, f64, f64)> =
        std::collections::HashMap::new();
    for &i in others {
        let s = &parsed.solids[i];
        let (x0, x1) = frame.x(&s.bounds);
        let (y0, y1) = frame.y(&s.bounds);
        let (near, far) = frame.depth(&s.bounds);
        let r = Rect::new(x0, y0, x1, y1);
        if r.width() <= 0.0 || r.height() <= 0.0 {
            continue;
        }
        merged
            .entry(s.component)
            .and_modify(|e| {
                e.0 = e.0.union(&r);
                e.1 = e.1.max(far);
                e.2 = e.2.min(near);
            })
            .or_insert((r, far, near));
    }
    let mut out: Vec<(Rect, f64, f64)> = merged.into_values().collect();
    out.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    out
}
fn build_design(
    parsed: &Parsed,
    params: &ParamsDto,
) -> Result<(recipe::Design, FixtureStats), String> {
    let (board_idx, frame, others) =
        board_and_parts(parsed, side_override(params.component_side.as_deref()))?;
    let board = parsed.solids[board_idx].bounds;
    let size = board.size();
    let parts = component_parts(parsed, &frame, &others);

    let holes = holes_for(parsed, board_idx, &frame);
    let board_rect = Rect::new(-size[0] * 0.5, -size[1] * 0.5, size[0] * 0.5, size[1] * 0.5);
    let design = recipe::design(
        recipe::Board {
            rect: board_rect,
            thickness: size[2],
        },
        &parts,
        &holes,
        &params.to_recipe(),
    );

    let mut notes = parsed.notes.clone();
    notes.extend(design.notes.clone());
    if let Some(note) = board_note(parsed, board_idx) {
        notes.push(note);
    }
    let stats = FixtureStats {
        plate_w: design.plate.w,
        plate_d: design.plate.d,
        plate_t: design.plate.t,
        board_w: size[0],
        board_d: size[1],
        board_t: size[2],
        components: design.components.len(),
        tht: design.components.iter().filter(|c| c.tht).count(),
        smd: design.components.iter().filter(|c| !c.tht).count(),
        smd_pockets: design.smd_pockets,
        tht_pockets: design.tht_pockets,
        holes: design.holes,
        // Filled from the one mesh the caller builds (see mesh_stats).
        triangles: 0,
        volume_mm3: 0.0,
        mass_g: 0.0,
        stl_path: String::new(),
        saved_path: None,
        notes,
    };
    Ok((design, stats))
}

/// Cut the design once and fold the kernel's own notes into the stats.
fn mesh_stats(design: &recipe::Design, stats: &mut FixtureStats) -> Result<kernel::Mesh, String> {
    let built = kernel::build(&design.plate);
    stats.notes.extend(built.notes.iter().cloned());
    if built.skipped > 0 {
        stats
            .notes
            .push(format!("{} 个槽被跳过（越界或退化）", built.skipped));
    }
    if built.mesh.triangles.is_empty() {
        let why = if built.notes.is_empty() {
            "内核没有产出任何三角面".to_string()
        } else {
            built.notes.join("；")
        };
        return Err(format!("生成失败：{why}"));
    }
    stats.triangles = built.mesh.triangles.len();
    let volume = built.mesh.volume().abs();
    stats.volume_mm3 = volume;
    stats.mass_g = volume * 1.24 / 1000.0;
    Ok(built.mesh)
}

/// Build a fixture straight from a STEP path (used by the CLI example).
pub fn design_from_step(
    path: &str,
    params: &ParamsDto,
) -> Result<(recipe::Design, FixtureStats), String> {
    let (doc, mut notes) = step::parse_file(path)?;
    let (mut solids, more) = step_assembly::world_solids(&doc);
    notes.extend(more);
    if solids.is_empty() {
        let (flat, flat_notes) = doc.solids();
        solids = flat
            .into_iter()
            .enumerate()
            .map(|(i, bounds)| PlacedSolid {
                bounds,
                component: i as u32,
                world: identity_mat(),
            })
            .collect();
        notes.extend(flat_notes);
    }
    if solids.len() < 2 {
        return Err("这个 STEP 文件里没有元件".into());
    }
    let parsed = Parsed { doc, solids, notes };
    build_design(&parsed, params)
}

/// Mesh a design and write it as STL; returns the triangle count.
pub fn save_design_stl(design: &recipe::Design, out: &str) -> Result<usize, String> {
    let built = kernel::build(&design.plate);
    if built.mesh.triangles.is_empty() {
        let why = if built.notes.is_empty() {
            "内核没有产出三角面".to_string()
        } else {
            built.notes.join("；")
        };
        return Err(format!("生成失败：{why}"));
    }
    write_stl(&built.mesh, &PathBuf::from(out))?;
    for note in &built.notes {
        eprintln!("提示：{note}");
    }
    if built.skipped > 0 {
        eprintln!("提示：{} 个槽被跳过", built.skipped);
    }
    Ok(built.mesh.triangles.len())
}
fn write_stl(mesh: &kernel::Mesh, path: &PathBuf) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    let bytes = mesh.to_stl("JigSmith");
    std::fs::write(path, bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// A directory JigSmith can actually write this preview into.
///
/// The app cache lives under `%LOCALAPPDATA%\cn.local.jigsmith`, which a
/// restricted token (SmartScreen's "run anyway", an antivirus jail, a locked
/// down profile) cannot write. Falling back to a temp folder and then to the
/// exe's own folder keeps generation working there, and the folder is added to
/// the asset protocol's scope so the preview can still be loaded.
fn writable_dir(app: &tauri::AppHandle) -> PathBuf {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(dir) = app.path().app_cache_dir() {
        candidates.push(dir);
    }
    candidates.push(std::env::temp_dir().join("JigSmith"));
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("JigSmithData"));
        }
    }
    for dir in candidates {
        if std::fs::create_dir_all(&dir).is_err() {
            continue;
        }
        let probe = dir.join(".jigsmith-write-test");
        let ok = std::fs::write(&probe, b"x").is_ok();
        let _ = std::fs::remove_file(&probe);
        if ok {
            return dir;
        }
    }
    std::env::temp_dir()
}

/// Write the preview STL somewhere writable and let the webview read it.
///
/// The name carries a stamp: the viewer reloads on a changed path, and a fixed
/// name would leave the old geometry on screen after "generate" again.
fn write_preview(app: &tauri::AppHandle, mesh: &kernel::Mesh) -> Result<String, String> {
    let dir = writable_dir(app);
    // Drop any earlier preview, so the folder does not grow without bound.
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("jigsmith-preview-") && name.ends_with(".stl") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let stl = dir.join(format!("jigsmith-preview-{stamp}.stl"));
    write_stl(mesh, &stl).map_err(|e| {
        format!(
            "无法写入预览文件（应用数据目录、%TEMP% 和 exe 同目录都被拒绝）。\n{e}\n请把 JigSmith 放到自己的用户目录下再运行。"
        )
    })?;
    app.asset_protocol_scope()
        .allow_directory(&dir, false)
        .map_err(|e| format!("无法授权预览目录 {}：{e}", dir.display()))?;
    Ok(stl.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn analyze_step(
    engine: tauri::State<'_, Engine>,
    path: String,
) -> Result<Analysis, String> {
    check_step_path(&path)?;
    engine.with_parsed(&path, |parsed| {
        let (board_idx, frame, others) = board_and_parts(parsed, None)?;
        let board = parsed.solids[board_idx].bounds;
        let size = board.size();
        let holes = holes_for(parsed, board_idx, &frame);
        let parts = component_parts(parsed, &frame, &others);
        let comps = recipe::group_components(&parts, &holes, 0.2);
        let tht = comps.iter().filter(|c| c.tht).count();
        Ok(Analysis {
            board: BoardDto {
                w: size[0],
                d: size[1],
                t: size[2],
            },
            solids: parsed.solids.len(),
            components: comps.len(),
            tht,
            smd: comps.len() - tht,
            holes: holes.len(),
            frame_flipped: frame.flip,
            notes: {
                let mut n = parsed.notes.clone();
                if let Some(note) = board_note(parsed, board_idx) {
                    n.push(note);
                }
                n
            },
            preview: comps
                .iter()
                .map(|c| ComponentDto {
                    x: c.rect.x0 + c.rect.width() * 0.5,
                    y: c.rect.y0 + c.rect.height() * 0.5,
                    w: c.rect.width(),
                    d: c.rect.height(),
                    h: c.height,
                    tht: c.tht,
                })
                .collect(),
        })
    })
}

#[tauri::command]
pub async fn generate_fixture(
    app: tauri::AppHandle,
    engine: tauri::State<'_, Engine>,
    path: String,
    params: ParamsDto,
) -> Result<FixtureStats, String> {
    check_step_path(&path)?;
    let (design, mut stats) = engine.with_parsed(&path, |parsed| build_design(parsed, &params))?;
    let mesh = mesh_stats(&design, &mut stats)?;
    stats.stl_path = write_preview(&app, &mesh)?;
    Ok(stats)
}

#[tauri::command]
pub async fn save_fixture(
    app: tauri::AppHandle,
    engine: tauri::State<'_, Engine>,
    path: String,
    target: String,
    params: ParamsDto,
) -> Result<FixtureStats, String> {
    check_step_path(&path)?;
    let (design, mut stats) = engine.with_parsed(&path, |parsed| build_design(parsed, &params))?;
    let mesh = mesh_stats(&design, &mut stats)?;
    let target_path = check_target(&target)?;
    write_stl(&mesh, &target_path)?;
    // Keep the preview where the webview may read it: exporting must not point
    // the viewer at a folder outside the asset protocol's scope.
    stats.stl_path = write_preview(&app, &mesh)?;
    stats.saved_path = Some(target.clone());
    if !target_path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase() == "stl")
        .unwrap_or(false)
    {
        stats
            .notes
            .push("已保存为 STL（JigSmith 目前只导出 STL）".into());
    }
    Ok(stats)
}

/// The same part grouping the design uses, without building a plate.
pub fn preview_plate(design: &recipe::Design) -> Plate {
    design.plate.clone()
}

/// What `report` finds in a STEP file; used by the `report` example and tests.
pub struct StepReport {
    pub solids: usize,
    pub board: Option<[f64; 3]>,
    pub components: usize,
    pub tht: usize,
    pub holes: usize,
    pub flipped: bool,
    pub millis: u128,
    pub notes: Vec<String>,
}

/// Parse a STEP file and summarise what the fixture would be built from.
pub fn report(path: &str) -> Result<StepReport, String> {
    let started = std::time::Instant::now();
    let (doc, mut notes) = step::parse_file(path)?;
    let (mut solids, more) = step_assembly::world_solids(&doc);
    notes.extend(more);
    if solids.is_empty() {
        let (flat, flat_notes) = doc.solids();
        solids = flat
            .into_iter()
            .enumerate()
            .map(|(i, bounds)| PlacedSolid {
                bounds,
                component: i as u32,
                world: identity_mat(),
            })
            .collect();
        notes.extend(flat_notes);
    }
    let parsed = Parsed { doc, solids, notes };
    let (idx, frame, others) = board_and_parts(&parsed, None)?;
    let board = parsed.solids[idx].bounds;
    let size = board.size();
    let holes = holes_for(&parsed, idx, &frame);
    let parts = component_parts(&parsed, &frame, &others);
    let comps = recipe::group_components(&parts, &holes, 0.2);
    let tht = comps.iter().filter(|c| c.tht).count();
    let mut notes = parsed.notes;
    if !frame.flip {
        notes.push("元件位于板子底面：治具没有翻转，槽开在当前朝下的一面".into());
    }
    Ok(StepReport {
        solids: parsed.solids.len(),
        board: Some(size),
        components: comps.len(),
        tht,
        holes: holes.len(),
        flipped: frame.flip,
        millis: started.elapsed().as_millis(),
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn side_override_reads_the_three_values() {
        assert_eq!(side_override(None), None);
        assert_eq!(side_override(Some("auto")), None);
        assert_eq!(side_override(Some("TOP")), Some(true));
        assert_eq!(side_override(Some("bottom")), Some(false));
        assert_eq!(side_override(Some("其它")), None);
    }

    #[test]
    fn step_paths_must_be_absolute_and_step() {
        let base = std::env::temp_dir();
        assert!(check_step_path(&base.join("demo.step").to_string_lossy()).is_ok());
        assert!(check_step_path(&base.join("demo.STP").to_string_lossy()).is_ok());
        assert!(check_step_path("demo.step").is_err());
        assert!(check_step_path(&base.join("demo.stl").to_string_lossy()).is_err());
        assert!(check_step_path(&base.join("..").join("demo.step").to_string_lossy()).is_err());
    }

    #[test]
    fn network_and_device_paths_are_refused() {
        assert!(reject_odd_path(r"\\server\share\out.stl").is_err());
        assert!(reject_odd_path(r"\\.\C:\out.stl").is_err());
        assert!(reject_odd_path(r"C:\boards\CON.stl").is_err());
        assert!(reject_odd_path(r"C:\boards\demo.stl").is_ok());
    }

    #[test]
    fn targets_must_be_stl_in_an_existing_folder() {
        let dir = std::env::temp_dir();
        let good = dir.join("jigsmith-test-target.stl");
        assert!(check_target(&good.to_string_lossy()).is_ok());
        assert!(check_target(&dir.join("jigsmith.step").to_string_lossy()).is_err());
        assert!(check_target("relative.stl").is_err());
        assert!(check_target(&dir.join("..").join("x.stl").to_string_lossy()).is_err());
        assert!(check_target(&dir.join("no-such-dir").join("x.stl").to_string_lossy()).is_err());
    }

    #[test]
    fn params_are_clamped_to_sane_bounds() {
        let p = ParamsDto {
            rim: 1.0e9,
            floor: -5.0,
            thickness: 1.0e9,
            merge_extent: -1.0,
            ..Default::default()
        };
        let r = p.to_recipe();
        assert!(r.rim <= 100.0 && r.rim >= 2.0);
        assert!(r.floor <= 50.0 && r.floor >= 1.0);
        assert!(r.thickness <= 200.0);
        assert_eq!(r.merge_extent, 0.0);
    }
}
