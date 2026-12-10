//! Assembly placement for STEP files.
//!
//! A PCB export is an assembly: every component's geometry is stored in its own
//! coordinate system and placed by NEXT_ASSEMBLY_USAGE_OCCURRENCE +
//! REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION pairs. Reading the solids
//! without those placements puts every part at the origin, so this walks the
//! occurrence tree and composes the transforms.

use super::step::*;
use std::collections::{HashMap, HashSet};

/// One closed solid, placed in world coordinates, tagged with the component
/// occurrence it belongs to (the top-level child of the board assembly).
#[derive(Clone, Copy, Debug)]
pub struct PlacedSolid {
    pub bounds: SolidBox,
    pub component: u32,
    /// The occurrence's world transform: local geometry -> what ounds shows.
    pub world: Mat4,
}

pub type Mat4 = [[f64; 4]; 4];

fn identity() -> Mat4 {
    let mut m = [[0.0; 4]; 4];
    for (i, row) in m.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    m
}

fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [[0.0; 4]; 4];
    for (i, row) in out.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            let mut s = 0.0;
            for k in 0..4 {
                s += a[i][k] * b[k][j];
            }
            *cell = s;
        }
    }
    out
}

/// Inverse of a rigid transform (rotation + translation).
pub fn inv_rigid(m: &Mat4) -> Mat4 {
    let mut out = identity();
    for (i, row) in out.iter_mut().enumerate().take(3) {
        for j in 0..3 {
            row[j] = m[j][i];
        }
    }
    for row in out.iter_mut().take(3) {
        let mut t = 0.0;
        for (j, value) in row.iter().enumerate().take(3) {
            t -= value * m[j][3];
        }
        row[3] = t;
    }
    out
}

pub fn apply(m: &Mat4, p: [f64; 3]) -> [f64; 3] {
    [
        m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2] + m[0][3],
        m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2] + m[1][3],
        m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2] + m[2][3],
    ]
}

fn frame(doc: &StepDoc, placement: u32) -> Option<Mat4> {
    let (origin, axis, refd) = doc.placement(placement)?;
    let n = StepDoc::normalize(axis);
    let u = StepDoc::normalize(refd);
    let v = StepDoc::normalize(StepDoc::cross(n, u));
    Some([
        [u[0], v[0], n[0], origin[0]],
        [u[1], v[1], n[1], origin[1]],
        [u[2], v[2], n[2], origin[2]],
        [0.0, 0.0, 0.0, 1.0],
    ])
}

/// MANIFOLD_SOLID_BREPs reachable from a shape representation.
fn solids_in(doc: &StepDoc, rep: u32) -> Vec<u32> {
    let mut out = Vec::new();
    let mut seen = vec![false; doc.ents.len()];
    if (rep as usize) >= seen.len() {
        return out;
    }
    let mut stack = vec![rep];
    if let Some(e) = doc.ent(rep) {
        let _ = e;
    }
    seen[rep as usize] = true;
    while let Some(cur) = stack.pop() {
        let Some(e) = doc.ent(cur) else { continue };
        if e.kw == KW_MANIFOLD_SOLID_BREP {
            out.push(cur);
        }
        for &r in doc.ent_refs(e) {
            if (r as usize) < seen.len() && !seen[r as usize] {
                seen[r as usize] = true;
                stack.push(r);
            }
        }
    }
    out
}

/// Bounds of one solid in its own coordinates (vertices + circle extents).
fn solid_bounds(doc: &StepDoc, id: u32) -> SolidBox {
    let mut bb = SolidBox::empty();
    let mut seen = vec![false; doc.ents.len()];
    let mut stack = vec![id];
    seen[id as usize] = true;
    while let Some(cur) = stack.pop() {
        let Some(e) = doc.ent(cur) else { continue };
        match e.kw {
            KW_VERTEX_POINT => {
                if let Some(&v) = doc.ent_refs(e).first() {
                    if let Some(p) = doc.point(v) {
                        bb.expand_point(p);
                    }
                }
            }
            KW_CIRCLE => {
                let r = doc.ent_refs(e);
                let n = doc.ent_nums(e);
                if let (Some(&pl), Some(&radius)) = (r.first(), n.first()) {
                    if let Some((origin, axis, refd)) = doc.placement(pl) {
                        let u = StepDoc::normalize(refd);
                        let v = StepDoc::normalize(StepDoc::cross(StepDoc::normalize(axis), u));
                        let ex = radius * (u[0].abs() + v[0].abs());
                        let ey = radius * (u[1].abs() + v[1].abs());
                        let ez = radius * (u[2].abs() + v[2].abs());
                        bb.expand_point([origin[0] - ex, origin[1] - ey, origin[2] - ez]);
                        bb.expand_point([origin[0] + ex, origin[1] + ey, origin[2] + ez]);
                    }
                }
            }
            KW_SPHERICAL_SURFACE | KW_TOROIDAL_SURFACE => {
                let r = doc.ent_refs(e);
                let n = doc.ent_nums(e);
                if let (Some(&pl), Some(&radius)) = (r.first(), n.first()) {
                    if let Some((origin, _, _)) = doc.placement(pl) {
                        let rr = radius.abs();
                        bb.expand_point([origin[0] - rr, origin[1] - rr, origin[2] - rr]);
                        bb.expand_point([origin[0] + rr, origin[1] + rr, origin[2] + rr]);
                    }
                }
            }
            _ => {}
        }
        for &r in doc.ent_refs(e) {
            if (r as usize) < seen.len() && !seen[r as usize] {
                seen[r as usize] = true;
                stack.push(r);
            }
        }
    }
    bb
}

struct Occurrence {
    parent: u32,
    child: u32,
    /// Child coordinates -> parent coordinates.
    xform: Mat4,
}

/// Every closed solid of the file, placed where the assembly puts it.
pub fn world_solids(doc: &StepDoc) -> (Vec<PlacedSolid>, Vec<String>) {
    let n = doc.ents.len() as u32;
    let mut notes = Vec::new();

    // 1. product definition -> shape representation.
    let mut rep_of_pd: HashMap<u32, u32> = HashMap::new();
    for id in 0..n {
        let Some(e) = doc.ent(id) else { continue };
        if e.kw != KW_SHAPE_DEFINITION_REPRESENTATION {
            continue;
        }
        let r = doc.ent_refs(e);
        if r.len() < 2 {
            continue;
        }
        let Some(pds) = doc.ent(r[0]) else { continue };
        if pds.kw != KW_PRODUCT_DEFINITION_SHAPE {
            continue;
        }
        let pr = doc.ent_refs(pds);
        if pr.is_empty() {
            continue;
        }
        rep_of_pd.entry(pr[0]).or_insert(r[1]);
    }

    // 2. occurrence id -> (rep1, rep2, item1, item2).
    let mut rels: HashMap<u32, (u32, u32, u32, u32)> = HashMap::new();
    for id in 0..n {
        let Some(e) = doc.ent(id) else { continue };
        if e.kw != KW_CONTEXT_DEPENDENT_SHAPE_REPRESENTATION {
            continue;
        }
        let r = doc.ent_refs(e);
        if r.len() < 2 {
            continue;
        }
        let Some(pds) = doc.ent(r[1]) else { continue };
        if pds.kw != KW_PRODUCT_DEFINITION_SHAPE {
            continue;
        }
        let pr = doc.ent_refs(pds);
        if pr.is_empty() {
            continue;
        }
        let occurrence = pr[0];
        let Some(relation) = doc.ent(r[0]) else {
            continue;
        };
        let rr = doc.ent_refs(relation);
        if rr.len() < 3 {
            continue;
        }
        let mut operator = None;
        for &candidate in rr {
            if let Some(ce) = doc.ent(candidate) {
                if ce.kw == KW_ITEM_DEFINED_TRANSFORMATION {
                    operator = Some(candidate);
                    break;
                }
            }
        }
        let Some(op) = operator else { continue };
        let Some(ope) = doc.ent(op) else { continue };
        let or = doc.ent_refs(ope);
        if or.len() < 2 {
            continue;
        }
        rels.insert(occurrence, (rr[0], rr[1], or[0], or[1]));
    }

    // 3. occurrences.
    let mut occs: Vec<Occurrence> = Vec::new();
    for id in 0..n {
        let Some(e) = doc.ent(id) else { continue };
        if e.kw != KW_NEXT_ASSEMBLY_USAGE_OCCURRENCE {
            continue;
        }
        let r = doc.ent_refs(e);
        if r.len() < 2 {
            continue;
        }
        let (parent, child) = (r[0], r[1]);
        let Some(&(rep1, rep2, t1, t2)) = rels.get(&id) else {
            continue;
        };
        let (Some(a1), Some(a2)) = (frame(doc, t1), frame(doc, t2)) else {
            continue;
        };
        // The relationship names rep1 and rep2; the child's representation says
        // which side it is on. If neither matches, the file is unusual: keep the
        // forward reading and say so.
        let child_rep = rep_of_pd.get(&child).copied();
        let forward = match child_rep {
            Some(r) if r == rep1 => true,
            Some(r) if r == rep2 => false,
            _ => {
                notes.push(format!(
                    "放置 #{} 的子件表示无法与关系两端对应，按正向处理",
                    id
                ));
                true
            }
        };
        let xform = if forward {
            mul(&a2, &inv_rigid(&a1))
        } else {
            mul(&a1, &inv_rigid(&a2))
        };
        occs.push(Occurrence {
            parent,
            child,
            xform,
        });
    }

    if occs.is_empty() {
        return (Vec::new(), vec!["没有找到装配放置，改用平板实体".into()]);
    }
    notes.push(format!("装配：{} 个放置", occs.len()));

    // 4. Emit each product's own solids (not the ones its children carry).
    // A file may have several top-level products: walk from every one of them,
    // not just the first, or the rest of the board would silently vanish.
    let child_set: HashSet<u32> = occs.iter().map(|o| o.child).collect();
    let mut roots: Vec<u32> = occs
        .iter()
        .filter(|o| !child_set.contains(&o.parent))
        .map(|o| o.parent)
        .collect();
    roots.sort_unstable();
    roots.dedup();
    if roots.is_empty() {
        roots.push(rep_of_pd.keys().copied().next().unwrap_or(0));
    }
    if roots.len() > 1 {
        notes.push(format!("装配有 {} 个顶层产品，全部展开", roots.len()));
    }

    // Which solids belong to each product directly.
    let mut own: HashMap<u32, Vec<u32>> = HashMap::new();
    for (&pd, &rep) in &rep_of_pd {
        own.insert(pd, solids_in(doc, rep));
    }
    let children_of: HashMap<u32, Vec<u32>> = {
        let mut m: HashMap<u32, Vec<u32>> = HashMap::new();
        for o in &occs {
            m.entry(o.parent).or_default().push(o.child);
        }
        m
    };

    let mut out: Vec<PlacedSolid> = Vec::new();
    // The occurrence instance is the identity of a placed component: a product
    // definition can be shared by many placements, the occurrence cannot.
    // Root ids start past the occurrence indices so the two can never collide.
    let root_base = occs.len() as u32;
    let mut stack: Vec<(u32, Mat4, usize, u32)> = roots
        .iter()
        .enumerate()
        .map(|(i, &r)| (r, identity(), 0, root_base + i as u32))
        .collect();
    let mut visited = 0usize;
    while let Some((pd, world, depth, occurrence)) = stack.pop() {
        visited += 1;
        if visited > 2_000_000 {
            notes.push("装配节点超过 200 万，已停止遍历".into());
            break;
        }
        if depth > 64 {
            notes.push("装配超过 64 层，已停止".into());
            break;
        }
        let children = children_of.get(&pd).cloned().unwrap_or_default();
        let mut child_solids: HashSet<u32> = HashSet::new();
        for c in &children {
            if let Some(v) = own.get(c) {
                child_solids.extend(v.iter().copied());
            }
        }
        if let Some(v) = own.get(&pd) {
            for &s in v {
                if child_solids.contains(&s) {
                    continue;
                }
                let local = solid_bounds(doc, s);
                if local.is_empty() {
                    continue;
                }
                let mut placed = SolidBox::empty();
                for i in 0..8 {
                    let p = [
                        if i & 1 == 0 {
                            local.min[0]
                        } else {
                            local.max[0]
                        },
                        if i & 2 == 0 {
                            local.min[1]
                        } else {
                            local.max[1]
                        },
                        if i & 4 == 0 {
                            local.min[2]
                        } else {
                            local.max[2]
                        },
                    ];
                    placed.expand_point(apply(&world, p));
                }
                out.push(PlacedSolid {
                    bounds: placed,
                    component: occurrence,
                    world,
                });
            }
        }
        for (occ_id, o) in occs.iter().enumerate().filter(|(_, o)| o.parent == pd) {
            stack.push((o.child, mul(&world, &o.xform), depth + 1, occ_id as u32));
        }
    }

    if std::env::var_os("JIGSMITH_DEBUG").is_some() {
        eprintln!(
            "rep_of_pd={} rels={} occs={} emitted={}",
            rep_of_pd.len(),
            rels.len(),
            occs.len(),
            out.len()
        );
        for (i, b) in out.iter().take(4).enumerate() {
            eprintln!(
                "  [{}] x {:.2}..{:.2} y {:.2}..{:.2} z {:.2}..{:.2}",
                i,
                b.bounds.min[0],
                b.bounds.max[0],
                b.bounds.min[1],
                b.bounds.max[1],
                b.bounds.min[2],
                b.bounds.max[2]
            );
        }
    }
    (out, notes)
}
