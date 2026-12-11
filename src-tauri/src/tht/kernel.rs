//! The fixture solid, built with solidcore — the B-rep kernel SolidCraft uses.
//!
//! The plate is a box; every pocket is a box cut out of it with solidcore's exact
//! boolean difference. The finish is solidcore's mesher, welded so the STL is a
//! single closed shell rather than a pile of coincident faces.

use solidcore::boolean::api_brep::boolean_difference;
use solidcore::math::Point3;
use solidcore::primitive::api_primitives as api;
use solidcore::Kernel;
use solidcore_tess::{mesh, MeshSpec};

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Rect {
    pub fn new(x0: f64, y0: f64, x1: f64, y1: f64) -> Self {
        Self {
            x0: x0.min(x1),
            y0: y0.min(y1),
            x1: x0.max(x1),
            y1: y0.max(y1),
        }
    }
    pub fn width(&self) -> f64 {
        self.x1 - self.x0
    }
    pub fn height(&self) -> f64 {
        self.y1 - self.y0
    }
    pub fn grown(&self, m: f64) -> Self {
        Self::new(self.x0 - m, self.y0 - m, self.x1 + m, self.y1 + m)
    }
    /// Inset every side; never inverted (a too-small rectangle keeps its centre).
    pub fn shrink(&self, m: f64) -> Self {
        let cx = (self.x0 + self.x1) * 0.5;
        let cy = (self.y0 + self.y1) * 0.5;
        Self::new(
            self.x0 + m.min((self.x1 - self.x0) * 0.5),
            self.y0 + m.min((self.y1 - self.y0) * 0.5),
            self.x1 - m.min((self.x1 - self.x0) * 0.5),
            self.y1 - m.min((self.y1 - self.y0) * 0.5),
        )
        .with_center(cx, cy)
    }
    fn with_center(self, cx: f64, cy: f64) -> Self {
        let hw = (self.x1 - self.x0) * 0.5;
        let hh = (self.y1 - self.y0) * 0.5;
        Self {
            x0: cx - hw,
            y0: cy - hh,
            x1: cx + hw,
            y1: cy + hh,
        }
    }
    pub fn union(&self, other: &Rect) -> Self {
        Self {
            x0: self.x0.min(other.x0),
            y0: self.y0.min(other.y0),
            x1: self.x1.max(other.x1),
            y1: self.y1.max(other.y1),
        }
    }
    pub fn intersects(&self, other: &Rect) -> bool {
        self.x0 < other.x1 && other.x0 < self.x1 && self.y0 < other.y1 && other.y0 < self.y1
    }
}

/// One pocket: the plate loses material under `rect` down to `top`.
#[derive(Clone, Copy, Debug)]
pub struct Pocket {
    pub rect: Rect,
    /// World Z of the pocket floor.
    pub top: f64,
}

/// The fixture body: a plate of thickness `t` with pockets cut down from the
/// top face. `w` runs along X, `d` along Y, the plate is centred on the origin
/// and its bottom face is at Z = 0.
#[derive(Clone, Debug)]
pub struct Plate {
    pub w: f64,
    pub d: f64,
    pub t: f64,
    /// Radius of the four outer corners; 0 keeps them square.
    pub corner_radius: f64,
    pub pockets: Vec<Pocket>,
}

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub positions: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

impl Mesh {
    pub fn triangle_points(&self) -> impl Iterator<Item = [[f64; 3]; 3]> + '_ {
        self.triangles.iter().map(|t| {
            [
                self.positions[t[0] as usize],
                self.positions[t[1] as usize],
                self.positions[t[2] as usize],
            ]
        })
    }

    /// Signed volume; positive when the triangles face outwards.
    pub fn volume(&self) -> f64 {
        let mut v = 0.0;
        for t in self.triangle_points() {
            let [a, b, c] = t;
            v += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                + a[2] * (b[0] * c[1] - b[1] * c[0]))
                / 6.0;
        }
        v
    }

    /// Binary STL.
    pub fn to_stl(&self, name: &str) -> Vec<u8> {
        let mut out = Vec::with_capacity(84 + self.triangles.len() * 50);
        let mut header = [0u8; 80];
        let bytes = name.as_bytes();
        let n = bytes.len().min(79);
        header[..n].copy_from_slice(&bytes[..n]);
        out.extend_from_slice(&header);
        out.extend_from_slice(&(self.triangles.len() as u32).to_le_bytes());
        for t in self.triangle_points() {
            let [a, b, c] = t;
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let mut nrm = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let l = (nrm[0] * nrm[0] + nrm[1] * nrm[1] + nrm[2] * nrm[2]).sqrt();
            if l > 0.0 {
                nrm = [nrm[0] / l, nrm[1] / l, nrm[2] / l];
            }
            for value in nrm {
                out.extend_from_slice(&(value as f32).to_le_bytes());
            }
            for p in [a, b, c] {
                for value in p {
                    out.extend_from_slice(&(value as f32).to_le_bytes());
                }
            }
            out.extend_from_slice(&0u16.to_le_bytes());
        }
        out
    }
}

pub struct Built {
    pub mesh: Mesh,
    pub size: [f64; 3],
    /// Pockets the kernel could not cut (out of the plate, or a boolean failure).
    pub skipped: usize,
    pub notes: Vec<String>,
}

fn box_of(
    k: &mut Kernel,
    x0: f64,
    y0: f64,
    z0: f64,
    dx: f64,
    dy: f64,
    dz: f64,
) -> Option<solidcore::Brep> {
    api::create_box(k, Point3::new(x0, y0, z0), dx, dy, dz).ok()
}

pub fn build(plate: &Plate) -> Built {
    let hw = plate.w * 0.5;
    let hd = plate.d * 0.5;
    let mut notes = Vec::new();
    let mut k = Kernel::default();

    let Some(body) = box_of(&mut k, -hw, -hd, 0.0, plate.w, plate.d, plate.t) else {
        return Built {
            mesh: Mesh::default(),
            size: [0.0, 0.0, 0.0],
            skipped: 0,
            notes: vec!["内核无法创建板体".into()],
        };
    };

    let mut skipped = 0usize;
    let mut body = Some(body);

    // Rounded outer corners: bite the square corner off and put a quarter
    // cylinder back, i.e. subtract (corner box − cylinder) at each corner.
    if plate.corner_radius > 0.05 {
        let limit = (plate.w.min(plate.d) * 0.5 - plate.t.min(1.0)).max(0.5);
        let r = plate.corner_radius.min(limit);
        let corners = [
            (-hw, -hd, 1.0, 1.0),
            (hw, -hd, -1.0, 1.0),
            (-hw, hd, 1.0, -1.0),
            (hw, hd, -1.0, -1.0),
        ];
        for (cx, cy, sx, sy) in corners {
            let Some(base) = body.take() else {
                break;
            };
            let bx = cx.min(cx + sx * r);
            let by = cy.min(cy + sy * r);
            let corner_box = box_of(&mut k, bx, by, 0.0, r, r, plate.t);
            let cylinder = api::create_cylinder(
                &mut k,
                Point3::new(cx + sx * r, cy + sy * r, 0.0),
                r,
                plate.t,
            )
            .ok();
            let (Some(corner_box), Some(cylinder)) = (corner_box, cylinder) else {
                body = Some(base);
                continue;
            };
            let Ok(corner_cut) = boolean_difference(&mut k, corner_box, cylinder) else {
                body = Some(base);
                continue;
            };
            match boolean_difference(&mut k, base, corner_cut) {
                Ok(next) => body = Some(next),
                Err(e) => {
                    notes.push(format!("圆角失败（{e}），外框保持直角"));
                    body = box_of(&mut k, -hw, -hd, 0.0, plate.w, plate.d, plate.t);
                    break;
                }
            }
        }
    }

    for p in &plate.pockets {
        // Clip to the plate and refuse anything degenerate: a pocket entirely
        // outside must not turn into a mirrored sliver inside the plate.
        let x0 = p.rect.x0.max(-hw);
        let x1 = p.rect.x1.min(hw);
        let y0 = p.rect.y0.max(-hd);
        let y1 = p.rect.y1.min(hd);
        let z0 = p.top.max(0.0);
        let z1 = plate.t;
        if x1 - x0 <= 1e-6 || y1 - y0 <= 1e-6 || z1 - z0 <= 1e-6 {
            skipped += 1;
            continue;
        }
        let Some(tool) = box_of(&mut k, x0, y0, z0, x1 - x0, y1 - y0, z1 - z0) else {
            skipped += 1;
            continue;
        };
        let Some(current) = body.take() else {
            skipped += 1;
            continue;
        };
        match boolean_difference(&mut k, current, tool) {
            Ok(next) => body = Some(next),
            Err(e) => {
                skipped += 1;
                notes.push(format!("内核拒绝了一个槽（{e}），其余槽未再切"));
                break;
            }
        }
    }
    let Some(mut body) = body else {
        return Built {
            mesh: Mesh::default(),
            size: [plate.w, plate.d, plate.t],
            skipped,
            notes,
        };
    };

    let spec = MeshSpec {
        chord: 0.01,
        size: Some((hw.max(hd) * 0.2).max(0.5)),
        min_angle: 25.0,
    };
    let record = match solidcore_convert::brep::to_record(&mut k, &mut body) {
        Ok((record, _order)) => record,
        Err(e) => {
            notes.push(format!("内核无法导出实体：{e}"));
            return Built {
                mesh: Mesh::default(),
                size: [plate.w, plate.d, plate.t],
                skipped,
                notes,
            };
        }
    };
    let welded = match mesh(&record, &spec, hw.max(hd), None) {
        Ok((plan, _stats)) => match plan.welded() {
            Ok((welded, refused)) => {
                if !refused.is_empty() {
                    notes.push(format!("{} 个面无法网格化", refused.len()));
                }
                welded
            }
            Err(e) => {
                notes.push(format!("网格无法焊接：{e}"));
                return Built {
                    mesh: Mesh::default(),
                    size: [plate.w, plate.d, plate.t],
                    skipped,
                    notes,
                };
            }
        },
        Err(e) => {
            notes.push(format!("内核无法网格化实体：{e}"));
            return Built {
                mesh: Mesh::default(),
                size: [plate.w, plate.d, plate.t],
                skipped,
                notes,
            };
        }
    };

    let positions: Vec<[f64; 3]> = welded.positions.iter().map(|p| [p.x, p.y, p.z]).collect();
    Built {
        mesh: Mesh {
            positions,
            triangles: welded.triangles,
        },
        size: [plate.w, plate.d, plate.t],
        skipped,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plate(w: f64, d: f64, t: f64, pockets: Vec<Pocket>) -> Plate {
        Plate {
            w,
            d,
            t,
            corner_radius: 0.0,
            pockets,
        }
    }

    #[test]
    fn plate_without_pockets_is_a_box() {
        let built = build(&plate(10.0, 8.0, 5.0, vec![]));
        assert_eq!(built.skipped, 0);
        let v = built.mesh.volume();
        assert!((v - 400.0).abs() < 1e-3, "volume {v}");
    }

    #[test]
    fn pocket_removes_its_volume() {
        let built = build(&plate(
            10.0,
            8.0,
            5.0,
            vec![Pocket {
                rect: Rect::new(-1.0, -1.0, 1.0, 1.0),
                top: 3.0,
            }],
        ));
        let v = built.mesh.volume();
        assert!((v - 392.0).abs() < 1e-3, "volume {v}");
    }

    #[test]
    fn rounded_corners_remove_the_four_corners_only() {
        let square = build(&plate(40.0, 30.0, 6.0, vec![])).mesh.volume().abs();
        let mut rounded = plate(40.0, 30.0, 6.0, vec![]);
        rounded.corner_radius = 4.0;
        let built = build(&rounded);
        let v = built.mesh.volume().abs();
        // 4 corners of (r^2 - pi r^2/4) * t, r = 4, t = 6.
        let expected = square - 4.0 * (16.0 - std::f64::consts::PI * 16.0 / 4.0) * 6.0;
        assert!((v - expected).abs() < 2.0, "volume {v} vs {expected}");
    }

    #[test]
    fn a_zero_corner_radius_keeps_the_plate_square() {
        let mut flat = plate(40.0, 30.0, 6.0, vec![]);
        flat.corner_radius = 0.0;
        let v = build(&flat).mesh.volume().abs();
        assert!((v - 40.0 * 30.0 * 6.0).abs() < 1e-3, "volume {v}");
    }

    #[test]
    fn a_pocket_outside_the_plate_is_skipped() {
        let built = build(&plate(
            10.0,
            8.0,
            5.0,
            vec![Pocket {
                rect: Rect::new(6.0, -1.0, 8.0, 1.0),
                top: 3.0,
            }],
        ));
        assert_eq!(built.skipped, 1);
        let v = built.mesh.volume();
        assert!((v - 400.0).abs() < 1e-3, "volume {v}");
    }

    #[test]
    fn overlapping_pockets_take_the_deeper_one() {
        let built = build(&plate(
            10.0,
            8.0,
            5.0,
            vec![
                Pocket {
                    rect: Rect::new(-2.0, -2.0, 2.0, 2.0),
                    top: 4.0,
                },
                Pocket {
                    rect: Rect::new(-1.0, -1.0, 1.0, 1.0),
                    top: 2.0,
                },
            ],
        ));
        let v = built.mesh.volume();
        // 16 mm² at 1 mm deep, of which 4 mm² is 3 mm deep instead.
        assert!((v - (400.0 - 12.0 - 12.0)).abs() < 1e-3, "volume {v}");
    }

    #[test]
    fn the_mesh_is_a_closed_shell() {
        let built = build(&plate(
            20.0,
            12.0,
            6.0,
            vec![Pocket {
                rect: Rect::new(-3.0, -2.0, 3.0, 2.0),
                top: 4.0,
            }],
        ));
        // Every undirected edge must be shared by exactly two triangles.
        let mut edges: std::collections::HashMap<([i32; 3], [i32; 3]), i32> =
            std::collections::HashMap::new();
        let key = |p: [f64; 3]| {
            [
                (p[0] * 1e5).round() as i32,
                (p[1] * 1e5).round() as i32,
                (p[2] * 1e5).round() as i32,
            ]
        };
        for t in &built.mesh.triangles {
            for i in 0..3 {
                let a = key(built.mesh.positions[t[i] as usize]);
                let b = key(built.mesh.positions[t[(i + 1) % 3] as usize]);
                let e = if a < b { (a, b) } else { (b, a) };
                *edges.entry(e).or_insert(0) += 1;
            }
        }
        let open = edges.values().filter(|c| **c != 2).count();
        assert_eq!(
            open, 0,
            "{open} edges are not shared by exactly two triangles"
        );
    }
}
