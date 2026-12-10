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

fn detect_board(solids: &[PlacedSolid]) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    for (i, s) in solids.iter().enumerate() {
        let size = s.bounds.size();
        if size[2] <= 0.4 || size[2] > 5.0 {
            continue;
        }
        let area = size[0] * size[1];
        if best.map_or(true, |(_, a)| area > a) {
            best = Some((i, area));
        }
    }
    best.map(|(i, _)| i)
}

struct Frame {
    cx: f64,
    cy: f64,
    flip: bool,
    board_min_z: f64,
    board_max_z: f64,
}

impl Frame {
    fn new(board: &SolidBox, components: &[SolidBox]) -> Self {
        let mut above = 0usize;
        let mut below = 0usize;
        for s in components {
            let c = s.center()[2];
            if c > board.max[2] {
                above += 1;
            } else if c < board.min[2] {
                below += 1;
            }
        }
        Self {
            cx: (board.min[0] + board.max[0]) * 0.5,
            cy: (board.min[1] + board.max[1]) * 0.5,
            flip: above >= below,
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
    pub notch: bool,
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
            notch: p.notch,
        }
    }
}

impl ParamsDto {
    fn to_recipe(&self) -> recipe::Params {
        recipe::Params {
            well_clearance: self.well_clearance.max(0.05),
            smd_clearance: self.smd_clearance.max(0.0),
            tht_clearance: self.tht_clearance.max(0.0),
            depth_clearance: self.depth_clearance.max(0.0),
            depth_step: if self.depth_step > 0.0 {
                self.depth_step
            } else {
                0.01
            },
            merge_gap: self.merge_gap.max(0.0),
            merge_extent: if self.merge_extent <= 0.0 {
                0.0
            } else {
                self.merge_extent.max(2.0)
            },
            smd_single_level: self.smd_single_level,
            height_tol: self.height_tol.max(0.01),
            rim: self.rim.max(2.0),
            floor: self.floor.max(1.0),
            thickness: self.thickness.max(0.0),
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

fn board_and_parts(parsed: &Parsed) -> Result<(usize, Frame, Vec<usize>), String> {
    let idx = detect_board(&parsed.solids).ok_or("没有找到板体：这个 STEP 里没有又薄又大的实体")?;
    let board = parsed.solids[idx].bounds;
    let others: Vec<usize> = (0..parsed.solids.len()).filter(|i| *i != idx).collect();
    let comps: Vec<SolidBox> = others.iter().map(|i| parsed.solids[*i].bounds).collect();
    let frame = Frame::new(&board, &comps);
    Ok((idx, frame, others))
}

fn holes_for(parsed: &Parsed, board_idx: usize, frame: &Frame) -> Vec<[f64; 2]> {
    let board = parsed.solids[board_idx].bounds;
    let mut out: Vec<([f64; 2], f64)> = Vec::new();
    for cyl in parsed.doc.vertical_cylinders(&board) {
        if cyl.axis[2].abs() < 0.95 {
            continue;
        }
        if !(0.2..=2.6).contains(&cyl.radius) {
            continue;
        }
        if cyl.center[2] < board.min[2] - 0.5 || cyl.center[2] > board.max[2] + 0.5 {
            continue;
        }
        let p = frame.point(cyl.center);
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
    let (board_idx, frame, others) = board_and_parts(parsed)?;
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
    let _ = app.asset_protocol_scope().allow_directory(&dir, false);
    Ok(stl.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn analyze_step(
    engine: tauri::State<'_, Engine>,
    path: String,
) -> Result<Analysis, String> {
    engine.with_parsed(&path, |parsed| {
        let (board_idx, frame, others) = board_and_parts(parsed)?;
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
            notes: parsed.notes.clone(),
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
    let (design, mut stats) = engine.with_parsed(&path, |parsed| build_design(parsed, &params))?;
    let mesh = mesh_stats(&design, &mut stats)?;
    let target_path = PathBuf::from(&target);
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
            })
            .collect();
        notes.extend(flat_notes);
    }
    let parsed = Parsed { doc, solids, notes };
    let (idx, frame, others) = board_and_parts(&parsed)?;
    let board = parsed.solids[idx].bounds;
    let size = board.size();
    let holes = holes_for(&parsed, idx, &frame);
    let parts = component_parts(&parsed, &frame, &others);
    let comps = recipe::group_components(&parts, &holes, 0.2);
    let tht = comps.iter().filter(|c| c.tht).count();
    let mut notes = parsed.notes;
    if !frame.flip {
        notes.push(
            "components sit on the board's underside; the plate was built without flipping".into(),
        );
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
