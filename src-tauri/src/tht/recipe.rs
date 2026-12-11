//! The fixture recipe: turn one board's components into a plate with pockets.
//!
//! The rule the tool exists for:
//! * through-hole (THT) parts get their own tight pocket each, exactly where the
//!   part sits, so a populated board drops in and every lead is reachable;
//! * surface-mount (SMD) parts are handled coarsely: parts of the same height
//!   that sit next to each other are merged into one shallow pocket, because
//!   nobody solders an 0402 through the fixture.

use crate::tht::kernel::{Plate, Pocket, Rect};

#[derive(Clone, Debug)]
pub struct Params {
    /// Extra room around the board outline in the locating well (mm).
    pub well_clearance: f64,
    /// Room around a merged SMD pocket (mm).
    pub smd_clearance: f64,
    /// Room around a THT pocket (mm).
    pub tht_clearance: f64,
    /// Extra depth under every part (mm).
    pub depth_clearance: f64,
    /// Pocket floors are rounded up to this step so nearby depths share one
    /// level instead of leaving thin ledges everywhere (mm).
    pub depth_step: f64,
    /// SMD parts nearer than this (edge to edge) share a pocket (mm).
    pub merge_gap: f64,
    /// A merged pocket never grows past this size in either direction (mm):
    /// without the cap, same-height parts chain into long strips.
    pub merge_extent: f64,
    /// One pocket floor for every SMD part (recommended: the plate reads as one
    /// clean level instead of a staircase of per-height steps).
    pub smd_single_level: bool,
    /// Heights closer than this count as the same height (mm).
    pub height_tol: f64,
    /// Rim width around the well (mm).
    pub rim: f64,
    /// Solid material kept under the deepest pocket (mm).
    pub floor: f64,
    /// Plate thickness; 0 means "as thick as the tallest part needs".
    pub thickness: f64,
    /// Radius of the four outer plate corners; 0 keeps them square (mm).
    pub corner_radius: f64,
    /// Cut finger notches next to the board edge.
    pub notch: bool,
    pub notch_width: f64,
    pub notch_depth: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            well_clearance: 0.25,
            smd_clearance: 0.35,
            tht_clearance: 0.15,
            depth_clearance: 0.4,
            depth_step: 0.5,
            merge_gap: 1.0,
            merge_extent: 12.0,
            smd_single_level: true,
            height_tol: 0.2,
            rim: 12.0,
            floor: 4.0,
            thickness: 0.0,
            corner_radius: 3.0,
            notch: true,
            notch_width: 10.0,
            notch_depth: 3.0,
        }
    }
}

/// A component as the fixture sees it, in fixture coordinates.
#[derive(Clone, Debug)]
pub struct Component {
    pub rect: Rect,
    /// How deep the part reaches below the board's component face (mm).
    pub height: f64,
    /// True when the part is a through-hole part.
    pub tht: bool,
    /// Height bucket used for merging (mm).
    pub bucket: f64,
}

#[derive(Clone, Debug)]
pub struct Board {
    pub rect: Rect,
    pub thickness: f64,
}

#[derive(Clone, Debug)]
pub struct Design {
    pub plate: Plate,
    pub board: Board,
    pub components: Vec<Component>,
    pub smd_pockets: usize,
    pub tht_pockets: usize,
    pub holes: usize,
    pub notes: Vec<String>,
}

fn quantize(v: f64, step: f64) -> f64 {
    if step <= 1e-6 {
        v
    } else {
        (v / step).ceil() * step
    }
}

/// Union-find over rectangles that touch once grown by `gap`, refusing merges
/// that would grow the cluster past `max_extent` in either direction.
pub fn cluster(rects: &[Rect], gap: f64, max_extent: f64) -> Vec<Vec<usize>> {
    let n = rects.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    // gap is the edge-to-edge distance: each rectangle grows by half of it.
    let grown: Vec<Rect> = rects.iter().map(|r| r.grown(gap * 0.5)).collect();
    let mut bounds: Vec<Rect> = rects.to_vec();
    for i in 0..n {
        for j in (i + 1)..n {
            if !grown[i].intersects(&grown[j]) {
                continue;
            }
            let (a, b) = (find(&mut parent, i), find(&mut parent, j));
            if a == b {
                continue;
            }
            let merged = bounds[a].union(&bounds[b]);
            if max_extent > 0.0 && (merged.width() > max_extent || merged.height() > max_extent) {
                continue;
            }
            parent[a] = b;
            bounds[b] = merged;
        }
    }
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut slot: Vec<Option<usize>> = vec![None; n];
    for i in 0..n {
        let root = find(&mut parent, i);
        match slot[root] {
            Some(g) => groups[g].push(i),
            None => {
                slot[root] = Some(groups.len());
                groups.push(vec![i]);
            }
        }
    }
    groups
}

/// Classify parts into components. `parts` already holds one entry per physical
/// component (the assembly walk groups an occurrence's solids), so this decides
/// through-hole vs surface-mount, drops junk, and fills the height bucket.
pub fn group_components(
    parts: &[(Rect, f64, f64)],
    holes: &[[f64; 2]],
    height_tol: f64,
) -> Vec<Component> {
    let mut components: Vec<Component> = Vec::new();
    for (rect, far, near) in parts {
        // Junk: silk-screen marks, paste layers and other wafer-thin geometry a
        // board export carries along. They are not parts and make the plate look
        // busy for no reason.
        if rect.width() < 0.15 || rect.height() < 0.15 || *far < 0.1 {
            continue;
        }
        let mut tht = *near < -0.25;
        if !tht {
            let probe = rect.shrink(0.05);
            for hole in holes {
                if hole[0] >= probe.x0
                    && hole[0] <= probe.x1
                    && hole[1] >= probe.y0
                    && hole[1] <= probe.y1
                {
                    tht = true;
                    break;
                }
            }
        }
        let bucket = if height_tol > 1e-6 {
            (*far / height_tol).round() * height_tol
        } else {
            *far
        };
        components.push(Component {
            rect: *rect,
            height: far.max(0.0),
            tht,
            bucket,
        });
    }
    components.sort_by(|a, b| {
        b.height
            .partial_cmp(&a.height)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    components
}

/// Build the fixture.
///
/// `parts` holds, for every component, its footprint, how far it reaches below
/// the board's component face, and how close it comes to that face (negative
/// when the part runs through the board).
pub fn design(board: Board, parts: &[(Rect, f64, f64)], holes: &[[f64; 2]], p: &Params) -> Design {
    let mut notes = Vec::new();
    // Parts that sit entirely on the board's other face cannot be cut into a
    // single-sided fixture; say so instead of dropping them silently.
    let far_side = parts.iter().filter(|(_, far, _)| *far <= 0.0).count();
    if far_side > 0 {
        notes.push(format!(
            "{far_side} 个元件在板的另一面（单面治具不开槽），需要双面治具请分两次生成"
        ));
    }
    let components = group_components(parts, holes, p.height_tol);

    let mut max_depth: f64 = board.thickness;
    let well = board.rect.grown(p.well_clearance);

    // 1. THT parts: one tight pocket each, at a level of its own.
    let mut tht_list: Vec<Pocket> = Vec::new();
    for c in components.iter().filter(|c| c.tht) {
        let depth = quantize(c.height + p.depth_clearance, p.depth_step);
        max_depth = max_depth.max(depth);
        tht_list.push(Pocket {
            rect: c.rect.grown(p.tht_clearance),
            top: -depth,
        });
    }

    // 2. SMD parts: neighbours merge into one coarse pocket per level.
    let smd: Vec<&Component> = components.iter().filter(|c| !c.tht).collect();
    let smd_max_height = smd.iter().fold(0.0_f64, |acc, c| acc.max(c.height));
    let mut smd_list: Vec<Pocket> = Vec::new();
    if p.smd_single_level {
        // One floor for every SMD part: the plate reads as a single level and
        // touching groups collapse into a handful of large pockets.
        let rects: Vec<Rect> = smd.iter().map(|c| c.rect).collect();
        for merge in cluster(&rects, p.merge_gap, p.merge_extent) {
            let mut rect = rects[merge[0]];
            for &i in &merge {
                rect = rect.union(&rects[i]);
            }
            let depth = quantize(smd_max_height + p.depth_clearance, p.depth_step);
            max_depth = max_depth.max(depth);
            smd_list.push(Pocket {
                rect: rect.grown(p.smd_clearance),
                top: -depth,
            });
        }
    } else {
        let mut buckets: Vec<(f64, Vec<&Component>)> = Vec::new();
        for c in &smd {
            match buckets
                .iter_mut()
                .find(|(b, _)| (b - c.bucket).abs() < 1e-6)
            {
                Some((_, v)) => v.push(c),
                None => buckets.push((c.bucket, vec![c])),
            }
        }
        for (_, group) in buckets {
            let rects: Vec<Rect> = group.iter().map(|c| c.rect).collect();
            for merge in cluster(&rects, p.merge_gap, p.merge_extent) {
                let mut rect = rects[merge[0]];
                let mut h: f64 = 0.0;
                for &i in &merge {
                    rect = rect.union(&rects[i]);
                    h = h.max(group[i].height);
                }
                let depth = quantize(h + p.depth_clearance, p.depth_step);
                max_depth = max_depth.max(depth);
                smd_list.push(Pocket {
                    rect: rect.grown(p.smd_clearance),
                    top: -depth,
                });
            }
        }
    }

    // 3. Pockets on the same level that still touch are one pocket: this
    //    removes the thin ledges that made the plate look busy.
    let mut by_depth: Vec<(f64, Vec<Rect>)> = Vec::new();
    for pk in smd_list.drain(..) {
        match by_depth.iter_mut().find(|(t, _)| (t - pk.top).abs() < 1e-6) {
            Some((_, v)) => v.push(pk.rect),
            None => by_depth.push((pk.top, vec![pk.rect])),
        }
    }
    let mut pockets: Vec<Pocket> = Vec::new();
    let mut smd_pockets = 0usize;
    for (top, rects) in by_depth {
        for group in cluster(&rects, 0.2, p.merge_extent) {
            let mut r = rects[group[0]];
            for &i in &group {
                r = r.union(&rects[i]);
            }
            pockets.push(Pocket { rect: r, top });
            smd_pockets += 1;
        }
    }
    let tht_pockets = tht_list.len();
    pockets.extend(tht_list);

    // 4. Plate thickness and the world Z of every pocket floor.
    let min_t = board.thickness + max_depth + p.floor.max(1.0);
    let t = if p.thickness > 0.0 {
        if p.thickness + 1e-6 < min_t {
            notes.push(format!(
                "板厚 {:.1} mm 不够（最高元件需要 {:.1} mm），已按 {:.1} mm 生成",
                p.thickness, min_t, min_t
            ));
            min_t
        } else {
            p.thickness
        }
    } else {
        min_t.ceil().max(8.0)
    };
    let support = t - board.thickness;
    for pocket in pockets.iter_mut() {
        pocket.top += support;
    }
    if t < board.thickness + max_depth + 1.0 {
        notes.push(format!(
            "plate is {t:.1} mm thick but the tallest part needs {max_depth:.1} mm below the board face"
        ));
    }

    // 5. The board well (the board sits flush with the plate top) and finger
    //    notches beside the board edge.
    let mut all: Vec<Pocket> = Vec::with_capacity(pockets.len() + 3);
    all.push(Pocket {
        rect: well,
        top: support,
    });
    all.extend(pockets);
    if p.notch {
        let notch_top = support - p.notch_depth;
        let half_w = p.notch_width * 0.5;
        let cy = board.rect.y0 + board.rect.height() * 0.5;
        all.push(Pocket {
            rect: Rect::new(well.x0 - 6.0, cy - half_w, well.x0 + 1.0, cy + half_w),
            top: notch_top,
        });
        all.push(Pocket {
            rect: Rect::new(well.x1 - 1.0, cy - half_w, well.x1 + 6.0, cy + half_w),
            top: notch_top,
        });
    }

    let outer = well.grown(p.rim);
    Design {
        plate: Plate {
            w: outer.width(),
            d: outer.height(),
            t,
            corner_radius: p.corner_radius,
            pockets: all,
        },
        board,
        components,
        smd_pockets,
        tht_pockets,
        holes: holes.len(),
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rects(groups: Vec<Vec<usize>>) -> usize {
        groups.len()
    }

    #[test]
    fn cluster_respects_the_extent_cap() {
        // A row of 4 x 1 mm squares that touch: with no cap they chain up.
        let r: Vec<Rect> = (0..4)
            .map(|i| Rect::new(i as f64, 0.0, i as f64 + 1.0, 1.0))
            .collect();
        assert_eq!(rects(cluster(&r, 0.2, 0.0)), 1);
        // A 2 mm cap forbids chaining past two squares.
        assert!(rects(cluster(&r, 0.2, 2.0)) >= 2);
    }

    #[test]
    fn through_hole_parts_are_flagged() {
        let parts = vec![
            (Rect::new(0.0, 0.0, 2.0, 2.0), 3.0, -0.8), // runs through the board
            (Rect::new(5.0, 0.0, 6.0, 1.0), 0.5, 0.1),  // sits on top
        ];
        let comps = group_components(&parts, &[], 0.2);
        assert_eq!(comps.len(), 2);
        assert_eq!(comps.iter().filter(|c| c.tht).count(), 1);
    }

    #[test]
    fn a_part_over_a_hole_is_through_hole() {
        let parts = vec![(Rect::new(0.0, 0.0, 4.0, 4.0), 2.0, 0.1)];
        let holes = vec![[2.0, 2.0]];
        let comps = group_components(&parts, &holes, 0.2);
        assert!(comps[0].tht);
    }

    #[test]
    fn junk_solids_are_dropped() {
        let parts = vec![
            (Rect::new(0.0, 0.0, 0.05, 0.05), 0.5, 0.1),
            (Rect::new(1.0, 0.0, 2.0, 1.0), 0.02, 0.01),
        ];
        assert!(group_components(&parts, &[], 0.2).is_empty());
    }

    #[test]
    fn same_level_pockets_take_the_deeper_one_and_plate_is_thick_enough() {
        let board = Board {
            rect: Rect::new(-10.0, -5.0, 10.0, 5.0),
            thickness: 1.6,
        };
        let parts = vec![(Rect::new(-2.0, -1.0, 2.0, 1.0), 6.0, -0.5)];
        let p = Params::default();
        let d = design(board, &parts, &[], &p);
        assert!(d.plate.t >= 1.6 + 6.0 + p.depth_clearance);
        // Well + one THT pocket (+ two notches).
        assert_eq!(d.tht_pockets, 1);
        assert!(d.plate.pockets.len() >= 2);
    }
}
