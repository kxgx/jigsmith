//! The fixture recipe: turn one board's solids into a plate with pockets.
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
    /// SMD parts nearer than this (edge to edge) share a pocket (mm).
    pub merge_gap: f64,
    /// Heights closer than this count as the same height (mm).
    pub height_tol: f64,
    /// Rim width around the well (mm).
    pub rim: f64,
    /// Solid material kept under the deepest pocket (mm).
    pub floor: f64,
    /// Plate thickness; 0 means "as thick as the tallest part needs".
    pub thickness: f64,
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
            merge_gap: 0.6,
            height_tol: 0.2,
            rim: 12.0,
            floor: 4.0,
            thickness: 0.0,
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
    /// Solids that were merged into this component.
    pub solids: usize,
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

/// Merge the solids of one board into components (by footprint proximity).
pub fn cluster(rects: &[Rect], gap: f64) -> Vec<Vec<usize>> {
    let n = rects.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(p: &mut Vec<usize>, mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    let grown: Vec<Rect> = rects.iter().map(|r| r.grown(gap)).collect();
    for i in 0..n {
        for j in (i + 1)..n {
            if grown[i].intersects(&grown[j]) {
                let (a, b) = (find(&mut parent, i), find(&mut parent, j));
                if a != b {
                    parent[a] = b;
                }
            }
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

/// Group solids into components (by footprint proximity) without building a plate.
pub fn group_components(
    parts: &[(Rect, f64, f64)],
    holes: &[[f64; 2]],
    height_tol: f64,
) -> Vec<Component> {
    let rects: Vec<Rect> = parts.iter().map(|(r, _, _)| *r).collect();
    // One component per solid: EDA exporters split a part into several solids
    // (body, pins, pads) and their footprints overlap unrelated neighbours, so
    // grouping them by proximity would glue the whole board into one blob.
    let mut components: Vec<Component> = Vec::new();
    for (idx, _) in parts.iter().enumerate() {
        let group = vec![idx];
        let mut rect = rects[group[0]];
        let mut h: f64 = 0.0;
        let mut near: f64 = f64::INFINITY;
        for &i in &group {
            rect = rect.union(&rects[i]);
            h = h.max(parts[i].1);
            near = near.min(parts[i].2);
        }
        // A part is through-hole when it runs through the board, or when one of
        // the board's plated holes sits under it.
        let mut tht = near < -0.25;
        if !tht {
            let probe = rect.grown(-0.05);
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
            (h / height_tol).round() * height_tol
        } else {
            h
        };
        components.push(Component {
            rect,
            height: h.max(0.0),
            tht,
            solids: group.len(),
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

pub struct Geometry {
    /// Rect + protrusion of every solid, in fixture coordinates.
    pub parts: Vec<(Rect, f64, f64)>,
}

/// Build the fixture from the board and its parts.
///
/// `parts` holds, for every non-board solid, its footprint, how far it reaches
/// below the board's component face, and how close it comes to that face
/// (negative when the solid runs through the board).
pub fn design(
    board: Board,
    parts: &[(Rect, f64, f64)],
    holes: &[[f64; 2]],
    p: &Params,
) -> Design {
    let mut notes = Vec::new();

    // 1. Group solids into components.
    let components = group_components(parts, holes, p.height_tol);

    // 2. Pocket plan.
    let mut pockets: Vec<Pocket> = Vec::new();
    let mut smd_pockets = 0usize;
    let mut tht_pockets = 0usize;
    let mut max_depth: f64 = 0.0;

    // Board well: the board's component face rests on its floor.
    let well = board.rect.grown(p.well_clearance);
    let well_depth = board.thickness;
    max_depth = max_depth.max(well_depth);

    // THT parts: one tight pocket each.
    for c in components.iter().filter(|c| c.tht) {
        let depth = c.height + p.depth_clearance;
        max_depth = max_depth.max(depth);
        pockets.push(Pocket {
            rect: c.rect.grown(p.tht_clearance),
            // Filled in once the plate thickness is known.
            top: -depth,
        });
        tht_pockets += 1;
    }

    // SMD parts: merge equal-height neighbours into coarse pockets.
    let mut buckets: Vec<(f64, Vec<&Component>)> = Vec::new();
    for c in components.iter().filter(|c| !c.tht) {
        match buckets
            .iter_mut()
            .find(|(b, _)| (b - c.bucket).abs() < 1e-6)
        {
            Some((_, v)) => v.push(c),
            None => buckets.push((c.bucket, vec![c])),
        }
    }
    for (bucket, group) in buckets {
        let rects: Vec<Rect> = group.iter().map(|c| c.rect).collect();
        let merges = cluster(&rects, p.merge_gap);
        for merge in merges {
            let mut rect = rects[merge[0]];
            let mut h: f64 = 0.0;
            for &i in &merge {
                rect = rect.union(&rects[i]);
                h = h.max(group[i].height);
            }
            let depth = h + p.depth_clearance;
            max_depth = max_depth.max(depth);
            pockets.push(Pocket {
                rect: rect.grown(p.smd_clearance),
                top: -depth,
            });
            smd_pockets += 1;
        }
        let _ = bucket;
    }

    // 3. Plate thickness and world Z of every pocket floor.
    let t = if p.thickness > 0.0 {
        p.thickness
    } else {
        (board.thickness + max_depth + p.floor).ceil().max(8.0)
    };
    let support = t - board.thickness; // Z of the board's component face
    for pocket in pockets.iter_mut() {
        pocket.top += support;
    }
    // The well itself: the board sits flush with the plate top.
    let well_pocket = Pocket {
        rect: well,
        top: support,
    };

    // 4. Finger notches beside the board edge.
    if p.notch {
        let notch_top = support - p.notch_depth;
        let half_w = p.notch_width * 0.5;
        let cy = board.rect.y0 + board.rect.height() * 0.5;
        let left = Pocket {
            rect: Rect::new(well.x0 - 6.0, cy - half_w, well.x0 + 1.0, cy + half_w),
            top: notch_top,
        };
        let right = Pocket {
            rect: Rect::new(well.x1 - 1.0, cy - half_w, well.x1 + 6.0, cy + half_w),
            top: notch_top,
        };
        pockets.push(left);
        pockets.push(right);
    }

    // 5. Plate outline and the finished plan.
    let mut all: Vec<Pocket> = Vec::with_capacity(pockets.len() + 1);
    all.push(well_pocket);
    all.extend(pockets);

    let outer = well.grown(p.rim);
    if t < board.thickness + max_depth + 1.0 {
        notes.push(format!(
            "plate is {t:.1} mm thick but the tallest part needs {:.1} mm below the board face",
            max_depth
        ));
    }

    Design {
        plate: Plate {
            w: outer.width(),
            d: outer.height(),
            t,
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



