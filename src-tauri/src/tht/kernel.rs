//! A slim parametric kernel for the one shape JigSmith builds: a plate with
//! axis-aligned pockets.
//!
//! Instead of a general B-rep and boolean engine (hundreds of megabytes of
//! dependencies), a fixture is a *stepped plate*: the top surface is constant
//! inside every rectangle of a rectilinear arrangement. Compressing the
//! rectangle edges into a grid gives the exact solid, and the triangle mesh is
//! written straight out — no boolean operations at all.

use std::collections::BTreeSet;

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
    /// A rectangle grown by `m` on every side.
    pub fn grown(&self, m: f64) -> Self {
        Self::new(self.x0 - m, self.y0 - m, self.x1 + m, self.y1 + m)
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

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub tris: Vec<[[f64; 3]; 3]>,
}

impl Mesh {
    fn tri(&mut self, a: [f64; 3], b: [f64; 3], c: [f64; 3]) {
        // Skip degenerate triangles (zero area would only confuse slicers).
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        if n[0] * n[0] + n[1] * n[1] + n[2] * n[2] < 1e-12 {
            return;
        }
        self.tris.push([a, b, c]);
    }
    fn quad(&mut self, a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]) {
        self.tri(a, b, c);
        self.tri(a, c, d);
    }
    /// Signed volume (positive when the winding is outward).
    pub fn volume(&self) -> f64 {
        let mut v = 0.0;
        for t in &self.tris {
            let [a, b, c] = *t;
            v += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                + a[2] * (b[0] * c[1] - b[1] * c[0]))
                / 6.0;
        }
        v
    }
    pub fn to_stl(&self, solid_name: &str) -> Vec<u8> {
        let mut out = Vec::with_capacity(84 + self.tris.len() * 50);
        let mut header = [0u8; 80];
        let name = solid_name.as_bytes();
        let n = name.len().min(79);
        header[..n].copy_from_slice(&name[..n]);
        out.extend_from_slice(&header);
        out.extend_from_slice(&(self.tris.len() as u32).to_le_bytes());
        for t in &self.tris {
            let [a, b, c] = *t;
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

/// The fixture body: a plate of thickness `t` with pockets cut down from the
/// top face. `w` runs along X, `d` along Y, the plate is centred on the origin
/// and its bottom face is at Z = 0.
#[derive(Clone, Debug)]
pub struct Plate {
    pub w: f64,
    pub d: f64,
    pub t: f64,
    pub pockets: Vec<Pocket>,
}

pub struct Built {
    pub mesh: Mesh,
    /// Bounding box of the mesh.
    pub size: [f64; 3],
}

const EPS: f64 = 1e-7;

pub fn build(plate: &Plate) -> Built {
    let hw = plate.w * 0.5;
    let hd = plate.d * 0.5;

    // Clip pockets to the plate and drop empty ones.
    let pockets: Vec<Pocket> = plate
        .pockets
        .iter()
        .filter_map(|p| {
            let r = Rect::new(
                p.rect.x0.max(-hw),
                p.rect.y0.max(-hd),
                p.rect.x1.min(hw),
                p.rect.y1.min(hd),
            );
            if r.width() > EPS && r.height() > EPS && p.top < plate.t - EPS {
                Some(Pocket { rect: r, top: p.top })
            } else {
                None
            }
        })
        .collect();

    // Coordinate compression.
    let mut xs: BTreeSet<i64> = BTreeSet::new();
    let mut ys: BTreeSet<i64> = BTreeSet::new();
    // f64 keys with 1e-6 mm quantisation: STEP coordinates are well below that.
    let key = |v: f64| -> i64 { (v * 1e6).round() as i64 };
    xs.insert(key(-hw));
    xs.insert(key(hw));
    ys.insert(key(-hd));
    ys.insert(key(hd));
    for p in &pockets {
        xs.insert(key(p.rect.x0));
        xs.insert(key(p.rect.x1));
        ys.insert(key(p.rect.y0));
        ys.insert(key(p.rect.y1));
    }
    let xv: Vec<f64> = xs.iter().map(|k| *k as f64 / 1e6).collect();
    let yv: Vec<f64> = ys.iter().map(|k| *k as f64 / 1e6).collect();
    let nx = xv.len().saturating_sub(1);
    let ny = yv.len().saturating_sub(1);
    if nx == 0 || ny == 0 {
        return Built {
            mesh: Mesh::default(),
            size: [0.0, 0.0, 0.0],
        };
    }

    // Top height per cell.
    let mut tops = vec![plate.t; nx * ny];
    for p in &pockets {
        let i0 = xv.partition_point(|v| *v < p.rect.x0 - EPS);
        let i1 = xv.partition_point(|v| *v < p.rect.x1 - EPS);
        let j0 = yv.partition_point(|v| *v < p.rect.y0 - EPS);
        let j1 = yv.partition_point(|v| *v < p.rect.y1 - EPS);
        for j in j0..j1.min(ny) {
            for i in i0..i1.min(nx) {
                let idx = j * nx + i;
                if p.top < tops[idx] {
                    tops[idx] = p.top;
                }
            }
        }
    }

    let mut mesh = Mesh::default();

    // Top faces: greedily merge equal-height cells into rectangles.
    let mut used = vec![false; nx * ny];
    for j in 0..ny {
        for i in 0..nx {
            let idx = j * nx + i;
            if used[idx] {
                continue;
            }
            let h = tops[idx];
            // Extend right while the height matches.
            let mut i1 = i + 1;
            while i1 < nx && !used[j * nx + i1] && (tops[j * nx + i1] - h).abs() < EPS {
                i1 += 1;
            }
            // Extend down while the whole row range matches.
            let mut j1 = j + 1;
            'grow: while j1 < ny {
                for ii in i..i1 {
                    let k = j1 * nx + ii;
                    if used[k] || (tops[k] - h).abs() >= EPS {
                        break 'grow;
                    }
                }
                j1 += 1;
            }
            for jj in j..j1 {
                for ii in i..i1 {
                    used[jj * nx + ii] = true;
                }
            }
            let (xa, xb) = (xv[i], xv[i1]);
            let (ya, yb) = (yv[j], yv[j1]);
            let z = h;
            mesh.quad([xa, ya, z], [xb, ya, z], [xb, yb, z], [xa, yb, z]);
        }
    }

    // Walls: every cell tells its lower neighbours (and the outside) about the step.
    let z0 = 0.0;
    for j in 0..ny {
        for i in 0..nx {
            let idx = j * nx + i;
            let h = tops[idx];
            let (xa, xb) = (xv[i], xv[i + 1]);
            let (ya, yb) = (yv[j], yv[j + 1]);
            // Left (towards -X): faces the neighbour at (i-1, j) or the outside.
            let nh = if i > 0 { tops[j * nx + i - 1] } else { z0 };
            if h > nh + EPS {
                mesh.quad([xa, ya, nh], [xa, ya, h], [xa, yb, h], [xa, yb, nh]);
            }
            // Right (towards +X).
            let nh = if i + 1 < nx { tops[j * nx + i + 1] } else { z0 };
            if h > nh + EPS {
                mesh.quad([xb, yb, nh], [xb, yb, h], [xb, ya, h], [xb, ya, nh]);
            }
            // Front (towards -Y).
            let nh = if j > 0 { tops[(j - 1) * nx + i] } else { z0 };
            if h > nh + EPS {
                mesh.quad([xb, ya, nh], [xb, ya, h], [xa, ya, h], [xa, ya, nh]);
            }
            // Back (towards +Y).
            let nh = if j + 1 < ny { tops[(j + 1) * nx + i] } else { z0 };
            if h > nh + EPS {
                mesh.quad([xa, yb, nh], [xa, yb, h], [xb, yb, h], [xb, yb, nh]);
            }
        }
    }

    // Bottom face.
    mesh.quad(
        [-hw, -hd, z0],
        [-hw, hd, z0],
        [hw, hd, z0],
        [hw, -hd, z0],
    );

    Built {
        mesh,
        size: [plate.w, plate.d, plate.t],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn closed_area(mesh: &Mesh) -> f64 {
        // Total area of every triangle: a sanity number for the tests.
        mesh.tris
            .iter()
            .map(|t| {
                let u = [t[1][0] - t[0][0], t[1][1] - t[0][1], t[1][2] - t[0][2]];
                let v = [t[2][0] - t[0][0], t[2][1] - t[0][1], t[2][2] - t[0][2]];
                let n = [
                    u[1] * v[2] - u[2] * v[1],
                    u[2] * v[0] - u[0] * v[2],
                    u[0] * v[1] - u[1] * v[0],
                ];
                0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt()
            })
            .sum()
    }

    #[test]
    fn plate_without_pockets_is_a_box() {
        let built = build(&Plate {
            w: 10.0,
            d: 8.0,
            t: 5.0,
            pockets: vec![],
        });
        let v = built.mesh.volume();
        assert!((v - 400.0).abs() < 1e-6, "volume {v}");
        // 2 top, 2 bottom, 4 sides of two triangles each.
        assert_eq!(built.mesh.tris.len(), 12);
    }

    #[test]
    fn pocket_removes_its_volume() {
        let built = build(&Plate {
            w: 10.0,
            d: 8.0,
            t: 5.0,
            pockets: vec![Pocket {
                rect: Rect::new(-1.0, -1.0, 1.0, 1.0),
                top: 3.0,
            }],
        });
        let v = built.mesh.volume();
        assert!((v - (400.0 - 4.0 * 2.0)).abs() < 1e-6, "volume {v}");
        assert!(closed_area(&built.mesh) > 0.0);
    }

    #[test]
    fn overlapping_pockets_take_the_deeper_one() {
        let built = build(&Plate {
            w: 10.0,
            d: 8.0,
            t: 5.0,
            pockets: vec![
                Pocket {
                    rect: Rect::new(-2.0, -2.0, 2.0, 2.0),
                    top: 4.0,
                },
                Pocket {
                    rect: Rect::new(-1.0, -1.0, 1.0, 1.0),
                    top: 2.0,
                },
            ],
        });
        let v = built.mesh.volume();
        // 16 mm² at 1 deep, 4 mm² at 3 deep.
        assert!((v - (400.0 - 16.0 - 4.0 * 3.0 + 4.0)).abs() < 1e-6, "volume {v}");
    }
}


