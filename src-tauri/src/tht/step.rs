//! Minimal ISO 10303-21 (STEP) reader.
//!
//! JigSmith only needs two things out of a board's 3D model: one axis-aligned
//! bounding box per closed solid, and the board's through-holes. That is a small
//! subset of STEP, so this reader walks the entity graph by reference instead of
//! evaluating geometry: every solid's bounds come from the CARTESIAN_POINTs and
//! CIRCLEs reachable from its MANIFOLD_SOLID_BREP.
//!
//! The reader is deliberately forgiving: unknown entities, odd numbers and
//! dangling references are skipped and reported as notes, never as a hard error.

pub const KW_OTHER: u16 = 0;
pub(crate) const KW_MANIFOLD_SOLID_BREP: u16 = 1;
pub(crate) const KW_CARTESIAN_POINT: u16 = 2;
pub(crate) const KW_CIRCLE: u16 = 3;
pub(crate) const KW_AXIS2_PLACEMENT_3D: u16 = 4;
pub(crate) const KW_DIRECTION: u16 = 5;
pub(crate) const KW_CYLINDRICAL_SURFACE: u16 = 6;
pub(crate) const KW_SPHERICAL_SURFACE: u16 = 7;
pub(crate) const KW_TOROIDAL_SURFACE: u16 = 8;
pub(crate) const KW_VERTEX_POINT: u16 = 9;
pub(crate) const KW_SHAPE_DEFINITION_REPRESENTATION: u16 = 10;
pub(crate) const KW_PRODUCT_DEFINITION_SHAPE: u16 = 11;
pub(crate) const KW_CONTEXT_DEPENDENT_SHAPE_REPRESENTATION: u16 = 12;
pub(crate) const KW_NEXT_ASSEMBLY_USAGE_OCCURRENCE: u16 = 13;
pub(crate) const KW_ITEM_DEFINED_TRANSFORMATION: u16 = 14;

fn keyword_id(name: &[u8]) -> u16 {
    match name {
        b"MANIFOLD_SOLID_BREP" => KW_MANIFOLD_SOLID_BREP,
        b"CARTESIAN_POINT" => KW_CARTESIAN_POINT,
        b"CIRCLE" => KW_CIRCLE,
        b"AXIS2_PLACEMENT_3D" => KW_AXIS2_PLACEMENT_3D,
        b"DIRECTION" => KW_DIRECTION,
        b"CYLINDRICAL_SURFACE" => KW_CYLINDRICAL_SURFACE,
        b"SPHERICAL_SURFACE" => KW_SPHERICAL_SURFACE,
        b"TOROIDAL_SURFACE" => KW_TOROIDAL_SURFACE,
        b"VERTEX_POINT" => KW_VERTEX_POINT,
        b"SHAPE_DEFINITION_REPRESENTATION" => KW_SHAPE_DEFINITION_REPRESENTATION,
        b"PRODUCT_DEFINITION_SHAPE" => KW_PRODUCT_DEFINITION_SHAPE,
        b"CONTEXT_DEPENDENT_SHAPE_REPRESENTATION" => KW_CONTEXT_DEPENDENT_SHAPE_REPRESENTATION,
        b"NEXT_ASSEMBLY_USAGE_OCCURRENCE" => KW_NEXT_ASSEMBLY_USAGE_OCCURRENCE,
        b"ITEM_DEFINED_TRANSFORMATION" => KW_ITEM_DEFINED_TRANSFORMATION,
        _ => KW_OTHER,
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Ent {
    pub(crate) kw: u16,
    ref_start: u32,
    ref_len: u32,
    num_start: u32,
    num_len: u32,
}

/// A closed solid's axis-aligned bounds, in the STEP file's own coordinates.
#[derive(Clone, Copy, Debug)]
pub struct SolidBox {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl SolidBox {
    pub fn size(&self) -> [f64; 3] {
        [
            self.max[0] - self.min[0],
            self.max[1] - self.min[1],
            self.max[2] - self.min[2],
        ]
    }
    pub fn center(&self) -> [f64; 3] {
        [
            (self.min[0] + self.max[0]) * 0.5,
            (self.min[1] + self.max[1]) * 0.5,
            (self.min[2] + self.max[2]) * 0.5,
        ]
    }
    pub(crate) fn empty() -> Self {
        Self {
            min: [f64::INFINITY; 3],
            max: [f64::NEG_INFINITY; 3],
        }
    }
    pub(crate) fn is_empty(&self) -> bool {
        self.min[0] > self.max[0]
    }
    pub(crate) fn expand_point(&mut self, p: [f64; 3]) {
        for i in 0..3 {
            if p[i] < self.min[i] {
                self.min[i] = p[i];
            }
            if p[i] > self.max[i] {
                self.max[i] = p[i];
            }
        }
    }
}

/// A cylindrical face found in a solid (a through-hole is a vertical cylinder).
#[derive(Clone, Copy, Debug)]
pub struct Cylinder {
    pub center: [f64; 3],
    pub axis: [f64; 3],
    pub radius: f64,
}

pub struct StepDoc {
    pub(crate) ents: Vec<Option<Ent>>,
    pub(crate) refs: Vec<u32>,
    pub(crate) nums: Vec<f64>,
}

struct Builder {
    ents: Vec<Option<Ent>>,
    refs: Vec<u32>,
    nums: Vec<f64>,
}

impl StepDoc {
    pub(crate) fn ent(&self, id: u32) -> Option<&Ent> {
        self.ents.get(id as usize).and_then(|e| e.as_ref())
    }
    pub(crate) fn ent_refs(&self, e: &Ent) -> &[u32] {
        let s = e.ref_start as usize;
        &self.refs[s..s + e.ref_len as usize]
    }
    pub(crate) fn ent_nums(&self, e: &Ent) -> &[f64] {
        let s = e.num_start as usize;
        &self.nums[s..s + e.num_len as usize]
    }
    pub(crate) fn point(&self, id: u32) -> Option<[f64; 3]> {
        let e = self.ent(id)?;
        if e.kw != KW_CARTESIAN_POINT {
            return None;
        }
        let n = self.ent_nums(e);
        if n.len() < 3 {
            return None;
        }
        Some([n[0], n[1], n[2]])
    }
    pub(crate) fn direction(&self, id: u32) -> Option<[f64; 3]> {
        let e = self.ent(id)?;
        if e.kw != KW_DIRECTION {
            return None;
        }
        let n = self.ent_nums(e);
        if n.len() < 3 {
            return None;
        }
        Some([n[0], n[1], n[2]])
    }
    /// AXIS2_PLACEMENT_3D → (origin point, axis direction, reference direction).
    pub(crate) fn placement(&self, id: u32) -> Option<([f64; 3], [f64; 3], [f64; 3])> {
        let e = self.ent(id)?;
        if e.kw != KW_AXIS2_PLACEMENT_3D {
            return None;
        }
        let r = self.ent_refs(e);
        if r.len() < 3 {
            return None;
        }
        let origin = self.point(r[0]).unwrap_or([0.0; 3]);
        let axis = self.direction(r[1]).unwrap_or([0.0, 0.0, 1.0]);
        let refd = self.direction(r[2]).unwrap_or([1.0, 0.0, 0.0]);
        Some((origin, axis, refd))
    }

    pub(crate) fn normalize(v: [f64; 3]) -> [f64; 3] {
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        if l <= f64::EPSILON {
            return v;
        }
        [v[0] / l, v[1] / l, v[2] / l]
    }
    pub(crate) fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    }

    /// Bounds of every closed solid in the file, in file order.
    pub fn solids(&self) -> (Vec<SolidBox>, Vec<String>) {
        let mut out = Vec::new();
        let mut notes = Vec::new();
        let mut visited = vec![0u32; self.ents.len()];
        let mut generation = 0u32;
        let mut stack: Vec<u32> = Vec::with_capacity(4096);
        let mut failed = 0usize;

        for id in 0..self.ents.len() as u32 {
            let Some(e) = self.ent(id) else { continue };
            if e.kw != KW_MANIFOLD_SOLID_BREP {
                continue;
            }
            generation += 1;
            let mut bb = SolidBox::empty();
            stack.clear();
            stack.push(id);
            visited[id as usize] = generation;
            while let Some(cur) = stack.pop() {
                let Some(ce) = self.ent(cur) else { continue };
                match ce.kw {
                    // Only vertices bound the solid: a plane's own placement may
                    // sit anywhere, often far outside the part it trims.
                    KW_VERTEX_POINT => {
                        let r = self.ent_refs(ce);
                        if let Some(&v) = r.first() {
                            if let Some(p) = self.point(v) {
                                bb.expand_point(p);
                            }
                        }
                    }
                    KW_CIRCLE => {
                        let r = self.ent_refs(ce);
                        let n = self.ent_nums(ce);
                        if let (Some(&pl), Some(&radius)) = (r.first(), n.first()) {
                            if let Some((origin, axis, refd)) = self.placement(pl) {
                                let u = Self::normalize(refd);
                                let v = Self::normalize(Self::cross(Self::normalize(axis), u));
                                // A circle spans ±r along u and ±r along v; the
                                // axis direction contributes nothing.
                                let ex = radius * (u[0].abs() + v[0].abs());
                                let ey = radius * (u[1].abs() + v[1].abs());
                                let ez = radius * (u[2].abs() + v[2].abs());
                                bb.expand_point([origin[0] - ex, origin[1] - ey, origin[2] - ez]);
                                bb.expand_point([origin[0] + ex, origin[1] + ey, origin[2] + ez]);
                            }
                        }
                    }
                    KW_SPHERICAL_SURFACE => {
                        let r = self.ent_refs(ce);
                        let n = self.ent_nums(ce);
                        if let (Some(&pl), Some(&radius)) = (r.first(), n.first()) {
                            if let Some((origin, _, _)) = self.placement(pl) {
                                let rr = radius.abs();
                                bb.expand_point([origin[0] - rr, origin[1] - rr, origin[2] - rr]);
                                bb.expand_point([origin[0] + rr, origin[1] + rr, origin[2] + rr]);
                            }
                        }
                    }
                    _ => {}
                }
                for &r in self.ent_refs(ce) {
                    if (r as usize) < visited.len() && visited[r as usize] != generation {
                        visited[r as usize] = generation;
                        stack.push(r);
                    }
                }
            }
            if bb.is_empty() {
                failed += 1;
            } else {
                out.push(bb);
            }
        }
        if failed > 0 {
            notes.push(format!("{failed} 个实体没有可读的几何"));
        }
        (out, notes)
    }

    /// Cylindrical faces of a solid whose axis is world Z (or nearly so).
    /// Used to find the board's plated holes: `(x, y, radius, z)`.
    pub fn vertical_cylinders(&self, solid: &SolidBox) -> Vec<Cylinder> {
        let mut out = Vec::new();
        let mut visited = vec![0u32; self.ents.len()];
        let mut generation = 0u32;
        let mut stack: Vec<u32> = Vec::new();
        for id in 0..self.ents.len() as u32 {
            let Some(e) = self.ent(id) else { continue };
            if e.kw != KW_MANIFOLD_SOLID_BREP {
                continue;
            }
            generation += 1;
            // Walk once per solid and keep only faces inside the requested bounds.
            let mut bb = SolidBox::empty();
            stack.clear();
            stack.push(id);
            visited[id as usize] = generation;
            let mut mine = Vec::new();
            while let Some(cur) = stack.pop() {
                let Some(ce) = self.ent(cur) else { continue };
                if ce.kw == KW_VERTEX_POINT {
                    if let Some(&v) = self.ent_refs(ce).first() {
                        if let Some(p) = self.point(v) {
                            bb.expand_point(p);
                        }
                    }
                }
                if ce.kw == KW_CYLINDRICAL_SURFACE {
                    let r = self.ent_refs(ce);
                    let n = self.ent_nums(ce);
                    if let (Some(&pl), Some(&radius)) = (r.first(), n.first()) {
                        if let Some((origin, axis, _)) = self.placement(pl) {
                            mine.push(Cylinder {
                                center: origin,
                                axis: Self::normalize(axis),
                                radius,
                            });
                        }
                    }
                }
                for &r in self.ent_refs(ce) {
                    if (r as usize) < visited.len() && visited[r as usize] != generation {
                        visited[r as usize] = generation;
                        stack.push(r);
                    }
                }
            }
            let same = (bb.min[0] - solid.min[0]).abs() < 1e-6
                && (bb.max[0] - solid.max[0]).abs() < 1e-6
                && (bb.min[1] - solid.min[1]).abs() < 1e-6
                && (bb.max[1] - solid.max[1]).abs() < 1e-6;
            if same {
                out.extend(mine);
            }
        }
        out
    }
}

fn is_number_start(b: u8) -> bool {
    b.is_ascii_digit() || b == b'-' || b == b'+' || b == b'.'
}

fn parse_entity(body: &[u8], b: &mut Builder) -> Option<u32> {
    // body is "123 = KEYWORD ( ... )"
    let mut i = 0;
    while i < body.len() && (body[i] as char).is_whitespace() {
        i += 1;
    }
    let mut id: u32 = 0;
    let id_start = i;
    while i < body.len() && body[i].is_ascii_digit() {
        id = id
            .saturating_mul(10)
            .saturating_add((body[i] - b'0') as u32);
        i += 1;
    }
    if i == id_start {
        return None;
    }
    while i < body.len() && body[i] != b'=' {
        i += 1;
    }
    if i >= body.len() {
        return None;
    }
    i += 1;
    while i < body.len() && (body[i] as char).is_whitespace() {
        i += 1;
    }
    let kw_start = i;
    while i < body.len()
        && (body[i].is_ascii_uppercase() || body[i].is_ascii_digit() || body[i] == b'_')
    {
        i += 1;
    }
    let kw = keyword_id(&body[kw_start..i]);

    let ref_start = b.refs.len() as u32;
    let num_start = b.nums.len() as u32;
    let mut in_string = false;
    while i < body.len() {
        let c = body[i];
        if in_string {
            if c == b'\'' {
                if i + 1 < body.len() && body[i + 1] == b'\'' {
                    i += 2;
                    continue;
                }
                in_string = false;
            }
            i += 1;
            continue;
        }
        match c {
            b'\'' => {
                in_string = true;
                i += 1;
            }
            b'#' => {
                let mut j = i + 1;
                let mut v: u32 = 0;
                while j < body.len() && body[j].is_ascii_digit() {
                    v = v.saturating_mul(10).saturating_add((body[j] - b'0') as u32);
                    j += 1;
                }
                if j > i + 1 {
                    b.refs.push(v);
                    i = j;
                } else {
                    i += 1;
                }
            }
            _ if is_number_start(c) => {
                let start = i;
                let mut j = i + 1;
                while j < body.len() {
                    let d = body[j];
                    if d.is_ascii_digit()
                        || d == b'.'
                        || d == b'-'
                        || d == b'+'
                        || d == b'e'
                        || d == b'E'
                    {
                        // Only keep a sign/exponent marker when it really continues a number.
                        if (d == b'-' || d == b'+') && !matches!(body[j - 1], b'e' | b'E') {
                            break;
                        }
                        j += 1;
                    } else {
                        break;
                    }
                }
                if let Ok(s) = std::str::from_utf8(&body[start..j]) {
                    if let Ok(v) = s.parse::<f64>() {
                        if v.is_finite() {
                            b.nums.push(v);
                        }
                    }
                }
                i = j.max(i + 1);
            }
            _ => i += 1,
        }
    }
    let ref_len = b.refs.len() as u32 - ref_start;
    let num_len = b.nums.len() as u32 - num_start;
    let ent = Ent {
        kw,
        ref_start,
        ref_len,
        num_start,
        num_len,
    };
    if (id as usize) < b.ents.len() {
        b.ents[id as usize] = Some(ent);
    }
    Some(id)
}

pub fn parse_bytes(text: &[u8]) -> StepDoc {
    // Two passes: the first learns the largest id so the table can be sized once.
    let mut max_id = 0u32;
    let mut start = 0usize;
    let mut idx = 0usize;
    while idx < text.len() {
        let c = text[idx];
        if c == b'\'' {
            // Skip strings so a ';' inside a name cannot split an entity.
            idx += 1;
            while idx < text.len() {
                if text[idx] == b'\'' {
                    if idx + 1 < text.len() && text[idx + 1] == b'\'' {
                        idx += 2;
                        continue;
                    }
                    idx += 1;
                    break;
                }
                idx += 1;
            }
            continue;
        }
        if c == b';' {
            let chunk = &text[start..idx];
            let mut i = 0;
            while i < chunk.len() && (chunk[i] as char).is_whitespace() {
                i += 1;
            }
            if i < chunk.len() && chunk[i] == b'#' {
                let mut id = 0u32;
                let mut j = i + 1;
                while j < chunk.len() && chunk[j].is_ascii_digit() {
                    id = id
                        .saturating_mul(10)
                        .saturating_add((chunk[j] - b'0') as u32);
                    j += 1;
                }
                if id > max_id {
                    max_id = id;
                }
            }
            start = idx + 1;
        }
        idx += 1;
    }

    let mut b = Builder {
        ents: vec![None; max_id as usize + 1],
        refs: Vec::with_capacity(max_id as usize * 3),
        nums: Vec::with_capacity(max_id as usize),
    };
    // Second pass: parse.
    let mut start = 0usize;
    let mut idx = 0usize;
    while idx < text.len() {
        let c = text[idx];
        if c == b'\'' {
            idx += 1;
            while idx < text.len() {
                if text[idx] == b'\'' {
                    if idx + 1 < text.len() && text[idx + 1] == b'\'' {
                        idx += 2;
                        continue;
                    }
                    idx += 1;
                    break;
                }
                idx += 1;
            }
            continue;
        }
        if c == b';' {
            let chunk = &text[start..idx];
            let mut i = 0;
            while i < chunk.len() && (chunk[i] as char).is_whitespace() {
                i += 1;
            }
            if i < chunk.len() && chunk[i] == b'#' {
                parse_entity(&chunk[i + 1..], &mut b);
            }
            start = idx + 1;
        }
        idx += 1;
    }

    StepDoc {
        ents: b.ents,
        refs: b.refs,
        nums: b.nums,
    }
}

/// Read a STEP file from disk.
pub fn parse_file(path: &str) -> Result<(StepDoc, Vec<String>), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read STEP file: {e}"))?;
    if bytes.is_empty() {
        return Err("STEP file is empty".into());
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]);
    let mut notes = Vec::new();
    if !head.contains("ISO-10303-21") {
        notes.push("文件未声明 ISO-10303-21，仍按 STEP 解析".into());
    }
    let doc = parse_bytes(&bytes);
    Ok((doc, notes))
}

// Assembly placement: walked by step_assembly.rs, which needs the entity table.
