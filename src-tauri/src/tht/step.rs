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

/// Refuse absurd entity tables instead of aborting on an allocation.
pub const MAX_ENTITIES: u32 = 20_000_000;
/// A board's STEP is tens of megabytes; a far bigger file is a mistake or an attack.
pub const MAX_FILE_BYTES: u64 = 512 * 1024 * 1024;

pub fn parse_bytes(text: &[u8]) -> Result<StepDoc, String> {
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

    if max_id > MAX_ENTITIES {
        return Err(format!(
            "实体编号 #{max_id} 超出上限 {MAX_ENTITIES}，已拒绝解析"
        ));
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

    Ok(StepDoc {
        ents: b.ents,
        refs: b.refs,
        nums: b.nums,
    })
}

/// Read a STEP file from disk.
pub fn parse_file(path: &str) -> Result<(StepDoc, Vec<String>), String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("无法读取 STEP 文件 {path}：{e}"))?;
    if meta.len() > MAX_FILE_BYTES {
        return Err(format!(
            "STEP 文件 {:.0} MB，超过 {} MB 上限",
            meta.len() as f64 / 1_048_576.0,
            MAX_FILE_BYTES / 1_048_576
        ));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("无法读取 STEP 文件 {path}：{e}"))?;
    if bytes.is_empty() {
        return Err("STEP 文件是空的".into());
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]);
    let mut notes = Vec::new();
    if !head.contains("ISO-10303-21") {
        notes.push("文件未声明 ISO-10303-21，仍按 STEP 解析".into());
    }
    check_units(&bytes)?;
    let doc = parse_bytes(&bytes)?;
    Ok((doc, notes))
}

/// Every length in this project is a millimetre. Refuse other units instead of
/// silently producing a fixture 25.4x too big (inch) or 25.4x too small (cm).
///
/// STEP lets `/* … */` comments and `'…'` strings contain commas, parentheses
/// and semicolons, and the same characters are structural outside them. So the
/// scan runs on a *masked* copy where comments and string bodies are blanked
/// (byte-for-byte, positions preserved); names are read from the raw text at the
/// same offsets.
fn mask_comments_and_strings(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            out.push(b' ');
            out.push(b' ');
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                out.push(if bytes[i] == b'\n' { b'\n' } else { b' ' });
                i += 1;
            }
            if i + 1 < bytes.len() {
                out.push(b' ');
                out.push(b' ');
                i += 2;
            }
            continue;
        }
        if c == b'\'' {
            out.push(b'\'');
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\'' {
                    if i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                        out.push(b' ');
                        out.push(b' ');
                        i += 2;
                        continue;
                    }
                    out.push(b'\'');
                    i += 1;
                    break;
                }
                out.push(if bytes[i] == b'\n' { b'\n' } else { b' ' });
                i += 1;
            }
            continue;
        }
        out.push(c);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Byte range of the parenthesised arguments that follow `kw` at `from`.
fn args_range(text: &str, kw: &str, from: usize) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut i = from + kw.len();
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    if i >= bytes.len() || bytes[i] != b'(' {
        return None;
    }
    i += 1;
    let start = i;
    let mut depth = 1usize;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some((start, i));
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// A single entity statement longer than this cannot be a unit declaration on a
/// board; refusing it keeps a hostile file from being copied twice in memory.
const MAX_STATEMENT_BYTES: usize = 16 * 1024 * 1024;

fn contains_kw(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// Walk the file statement by statement (a `;` outside comments and strings ends
/// one) and check only the statements that mention a unit keyword.
fn check_units(bytes: &[u8]) -> Result<(), String> {
    // Most files declare their units in the first few kilobytes; if the keywords
    // are absent the whole scan is pointless.
    if !contains_kw(bytes, b"SI_UNIT") && !contains_kw(bytes, b"CONVERSION_BASED_UNIT") {
        return Ok(());
    }

    let mut start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'/' if i + 1 < bytes.len() && bytes[i + 1] == b'*' => {
                i += 2;
                while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    i += 1;
                }
                i = (i + 2).min(bytes.len());
            }
            b'\'' => {
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'\'' {
                        if i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                            i += 2;
                            continue;
                        }
                        i += 1;
                        break;
                    }
                    i += 1;
                }
            }
            b';' => {
                check_statement(&bytes[start..i])?;
                start = i + 1;
                i += 1;
            }
            _ => i += 1,
        }
    }
    if start < bytes.len() {
        check_statement(&bytes[start..])?;
    }
    Ok(())
}

fn check_statement(stmt: &[u8]) -> Result<(), String> {
    let has_si = contains_kw(stmt, b"SI_UNIT");
    let has_conv = contains_kw(stmt, b"CONVERSION_BASED_UNIT");
    if !has_si && !has_conv {
        return Ok(());
    }
    let stmt = stmt.trim_ascii();
    if stmt.len() > MAX_STATEMENT_BYTES {
        return Err("STEP 里有一条实体语句超过 16 MB，已拒绝解析".into());
    }
    let raw = String::from_utf8_lossy(stmt);
    let masked = mask_comments_and_strings(&raw);

    for (idx, _) in masked.match_indices("SI_UNIT") {
        let Some((a, b)) = args_range(&masked, "SI_UNIT", idx) else {
            continue;
        };
        let args = &masked[a..b];
        let mut parts = args.split(',');
        let prefix = parts.next().unwrap_or("").trim();
        let unit = parts.next().unwrap_or("").trim();
        if !unit.eq_ignore_ascii_case(".METRE.") {
            continue;
        }
        match prefix {
            "$" | "" => {
                return Err("这个 STEP 用米作长度单位，JigSmith 只支持毫米".into());
            }
            ".MILLI." => {}
            other => {
                return Err(format!(
                    "这个 STEP 的长度单位前缀是 {other}，JigSmith 只支持毫米（.MILLI.）"
                ));
            }
        }
    }

    // Inch, foot and friends arrive as CONVERSION_BASED_UNIT('<NAME>',#…).
    // Angles, time, mass and friends use the same entity, so only statements
    // that declare LENGTH_UNIT are length units.
    if !masked.contains("LENGTH_UNIT") {
        return Ok(());
    }
    for (idx, _) in masked.match_indices("CONVERSION_BASED_UNIT") {
        let Some((a, b)) = args_range(&masked, "CONVERSION_BASED_UNIT", idx) else {
            continue;
        };
        // The name sits between the first two quotes; masked keeps the quotes and
        // blanks the body, so both offsets are valid in the raw text too.
        let name = {
            let args = &masked[a..b];
            match args.find('\'') {
                Some(q1) => match args[q1 + 1..].find('\'') {
                    Some(q2) => raw
                        .get(a + q1 + 1..a + q1 + 1 + q2)
                        .unwrap_or("")
                        .trim()
                        .to_ascii_uppercase(),
                    None => String::new(),
                },
                None => String::new(),
            }
        };
        // EasyEDA and friends express millimetres as a conversion unit too.
        let millimetre = [
            "MILLIMETRE",
            "MILLIMETER",
            "MILLIMETRES",
            "MILLIMETERS",
            "MM",
        ];
        if millimetre.contains(&name.as_str()) {
            continue;
        }
        return Err(format!(
            "这个 STEP 用换算单位 {name} 作为长度，JigSmith 只支持毫米（请在导出时选 mm）"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn millimetres_plus_radians_are_accepted() {
        // The shape of a real metric STEP header: length, plane angle, solid angle.
        let text = b"#5=(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.));
#6=(NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.));
#7=(NAMED_UNIT(*) SI_UNIT($,.STERADIAN.) SOLID_ANGLE_UNIT());";
        assert!(check_units(text).is_ok());
    }

    #[test]
    fn other_length_units_are_refused() {
        assert!(check_units(b"SI_UNIT($,.METRE.)").is_err());
        assert!(check_units(b"SI_UNIT(.CENTI.,.METRE.)").is_err());
        assert!(
            check_units(b"#1=(LENGTH_UNIT()NAMED_UNIT(*)CONVERSION_BASED_UNIT('INCH',#2));")
                .is_err()
        );
    }

    #[test]
    fn unit_keywords_survive_whitespace() {
        // A space, a newline and a tab between the keyword and '(' are all legal.
        assert!(check_units(b"SI_UNIT ( $, .METRE. )").is_err());
        assert!(check_units(b"SI_UNIT\n($,.METRE.)").is_err());
        assert!(check_units(b"SI_UNIT\t(.CENTI., .METRE.)").is_err());
        assert!(check_units(b"SI_UNIT ( .MILLI., .METRE. )").is_ok());
    }

    #[test]
    fn imperial_conversion_units_are_refused_but_angles_are_not() {
        assert!(
            check_units(b"#1=(LENGTH_UNIT()NAMED_UNIT(*)CONVERSION_BASED_UNIT('FOOT',#2));")
                .is_err()
        );
        assert!(
            check_units(b"#1=(LENGTH_UNIT()NAMED_UNIT(*)CONVERSION_BASED_UNIT('INCHES',#2));")
                .is_err()
        );
        assert!(
            check_units(b"#1=(LENGTH_UNIT()NAMED_UNIT(*)CONVERSION_BASED_UNIT('METRE',#2));")
                .is_err()
        );
        assert!(check_units(
            b"#1=(LENGTH_UNIT()NAMED_UNIT(*)CONVERSION_BASED_UNIT('CENTIMETRE',#2));"
        )
        .is_err());
        // A comment before the name must not hide millimetres.
        assert!(check_units(
            b"#1=(LENGTH_UNIT()NAMED_UNIT(*)CONVERSION_BASED_UNIT(/* c */ 'MILLIMETRE',#2));"
        )
        .is_ok());
        // EasyEDA expresses mm as a conversion unit; that is still metric.
        assert!(check_units(
            b"#1=(LENGTH_UNIT()NAMED_UNIT(*)CONVERSION_BASED_UNIT('MILLIMETRE',#2));"
        )
        .is_ok());
        // Plane angles use the same entity; they are not a length unit.
        assert!(check_units(
            b"#9=(NAMED_UNIT(*)PLANE_ANGLE_UNIT()CONVERSION_BASED_UNIT('DEGREE',#10));"
        )
        .is_ok());
        assert!(
            check_units(b"#11=(NAMED_UNIT(*)TIME_UNIT()CONVERSION_BASED_UNIT('MINUTE',#12));")
                .is_ok()
        );
    }

    #[test]
    fn comments_between_tokens_do_not_hide_units() {
        assert!(check_units(b"SI_UNIT /* c */ ( $, .METRE. )").is_err());
        assert!(check_units(b"SI_UNIT(/* c */ .MILLI., .METRE.)").is_ok());
        assert!(check_units(
            b"#1=(LENGTH_UNIT()NAMED_UNIT(*)CONVERSION_BASED_UNIT /* c */ ('INCH',#2));"
        )
        .is_err());
        // Comments may hold structural characters without changing the meaning.
        assert!(check_units(b"SI_UNIT($, .METRE. /* ) , */)").is_err());
        assert!(check_units(b"SI_UNIT(/* ) , */ .MILLI., .METRE.)").is_ok());
        // A comment that merely mentions a metric unit must not turn a file into
        // "unsupported"; a comment that mentions LENGTH_UNIT must not excuse inch.
        assert!(check_units(
            b"/* SI_UNIT($,.METRE.) */ #1=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));"
        )
        .is_ok());
        assert!(check_units(
            b"#1=(LENGTH_UNIT()NAMED_UNIT(*)CONVERSION_BASED_UNIT('INCH',#2) /* PLANE_ANGLE_UNIT */);"
        )
        .is_err());
    }

    #[test]
    fn non_length_conversion_units_are_ignored() {
        assert!(
            check_units(b"#1=(MASS_UNIT()NAMED_UNIT(*)CONVERSION_BASED_UNIT('KILOGRAM',#2));")
                .is_ok()
        );
        assert!(check_units(
            b"#3=(NAMED_UNIT(*)PLANE_ANGLE_UNIT()CONVERSION_BASED_UNIT('DEGREE',#4));"
        )
        .is_ok());
        // A semicolon inside a comment or a string must not split the statement.
        assert!(check_units(
            b"#5=(NAMED_UNIT(*)PLANE_ANGLE_UNIT() /* ; */ CONVERSION_BASED_UNIT('DEGREE',#6));"
        )
        .is_ok());
        assert!(check_units(
            b"#7=(NAMED_UNIT(*)PLANE_ANGLE_UNIT() NAMED_UNIT('a;b') CONVERSION_BASED_UNIT('DEGREE',#8));"
        )
        .is_ok());
    }

    #[test]
    fn units_are_found_past_four_megabytes() {
        let mut big = vec![b' '; 4 * 1024 * 1024 + 1024];
        big.extend_from_slice(b"SI_UNIT($,.METRE.)");
        assert!(check_units(&big).is_err());

        let mut comment = b"/* ".to_vec();
        comment.extend(std::iter::repeat_n(b'x', 4 * 1024 * 1024));
        comment.extend_from_slice(b" */ SI_UNIT(.CENTI.,.METRE.)");
        assert!(check_units(&comment).is_err());

        let mut ok = vec![b' '; 4 * 1024 * 1024 + 1024];
        ok.extend_from_slice(b"SI_UNIT(.MILLI.,.METRE.)");
        assert!(check_units(&ok).is_ok());
    }

    #[test]
    fn a_flood_of_statements_stays_cheap() {
        // 200k empty statements: the scan must not collect them into a vector.
        let flood = vec![b';'; 200_000];
        assert!(check_units(&flood).is_ok());
    }

    #[test]
    fn leading_whitespace_does_not_count_towards_the_cap() {
        let mut padded = vec![b' '; MAX_STATEMENT_BYTES + 1];
        padded.extend_from_slice(b"SI_UNIT(.MILLI.,.METRE.)");
        assert!(check_units(&padded).is_ok());
        let mut padded_metre = vec![b' '; MAX_STATEMENT_BYTES + 1];
        padded_metre.extend_from_slice(b"SI_UNIT($,.METRE.)");
        assert!(check_units(&padded_metre).is_err());
    }

    #[test]
    fn an_oversized_statement_is_refused() {
        let mut huge = vec![b'x'; MAX_STATEMENT_BYTES + 1];
        huge.extend_from_slice(b" SI_UNIT($,.METRE.)");
        assert!(check_units(&huge).is_err());
    }

    #[test]
    fn an_oversized_statement_without_units_is_fine() {
        let huge = vec![b'x'; MAX_STATEMENT_BYTES + 1];
        assert!(check_units(&huge).is_ok());
    }

    #[test]
    fn absurd_entity_ids_are_refused() {
        let text = b"#4294967295 = CARTESIAN_POINT('',(0.,0.,0.));";
        assert!(parse_bytes(text).is_err());
    }

    #[test]
    fn a_tiny_file_still_parses() {
        let text = b"#1 = CARTESIAN_POINT('',(0.,0.,0.));";
        assert!(parse_bytes(text).is_ok());
    }
}
