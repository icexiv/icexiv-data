//! Bounded readers for Win32 PCB collision directories (`collision/list.pcb`)
//! and binary-tree collision meshes (`*.pcb`, versions 0, 1, and 4).
//!
//! A `list.pcb` file stores a 32-byte header (entry count and zone AABB) followed
//! by `count` 32-byte block descriptors pointing to sibling `tr{id:04}.pcb` files.
//!
//! A PCB collision mesh begins with a 16-byte header (`kind == 0`, `version` in
//! `{0, 1, 4}`, `node_count_minus_one`, `primitive_count`), followed by a binary
//! tree of 48-byte nodes with inline float vertices, quantized `u16` vertices
//! relative to each node's AABB, and local-indexed triangles.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DIRECTORY_RECORD_BYTES: usize = 32;
const MESH_HEADER_BYTES: usize = 16;
const NODE_HEADER_BYTES: usize = 48;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Error {
    InvalidData(&'static str),
    UnsupportedVersion(u32),
    DuplicateEntry(u32),
    BudgetExceeded(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidData(reason) => write!(f, "invalid PCB data: {reason}"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported PCB version {v}"),
            Self::DuplicateEntry(id) => write!(f, "duplicate PCB directory entry {id}"),
            Self::BudgetExceeded(what) => write!(f, "PCB {what} budget exceeded"),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_input_bytes: usize,
    pub max_directory_entries: usize,
    pub max_nodes: usize,
    pub max_primitives: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_input_bytes: 64 * 1024 * 1024,
            max_directory_entries: 16_384,
            max_nodes: 262_144,
            max_primitives: 4 * 1024 * 1024,
        }
    }
}

/// Axis-aligned bounding box in FFXIV world/local metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Aabb {
    pub fn contains_point(self, p: [f32; 3]) -> bool {
        (0..3).all(|k| p[k] >= self.min[k] && p[k] <= self.max[k])
    }

    pub fn intersects(self, other: Self) -> bool {
        (0..3).all(|k| self.min[k] <= other.max[k] && other.min[k] <= self.max[k])
    }
}

/// One terrain collision block descriptor inside `collision/list.pcb`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DirectoryEntry {
    pub id: u32,
    pub bounds: Aabb,
}

impl DirectoryEntry {
    /// Sibling collision block filename (`"tr{id:04}.pcb"`).
    pub fn filename(self) -> String {
        format!("tr{:04}.pcb", self.id)
    }

    /// Full SqPack path given the zone's `collision` directory.
    pub fn path(self, collision_dir: &str) -> String {
        let trimmed = collision_dir.trim_end_matches('/');
        if trimmed.is_empty() {
            self.filename()
        } else {
            format!("{trimmed}/tr{:04}.pcb", self.id)
        }
    }
}

/// Format a `collision/list.pcb` SqPack path given a zone root.
pub fn list_path(zone_root: &str) -> String {
    let trimmed = zone_root.trim_end_matches('/');
    if trimmed.is_empty() {
        "collision/list.pcb".to_owned()
    } else {
        format!("{trimmed}/collision/list.pcb")
    }
}

/// Derive a `collision/tr{id:04}.pcb` path from its sibling `.../collision/list.pcb` path.
pub fn block_path_from_list(list_pcb_path: &str, id: u32) -> Option<String> {
    let dir = list_pcb_path.strip_suffix("/list.pcb")?;
    Some(format!("{dir}/tr{id:04}.pcb"))
}

/// Borrowed view over a validated terrain `collision/list.pcb` directory.
#[derive(Clone, Copy, Debug)]
pub struct Directory<'a> {
    bytes: &'a [u8],
    count: usize,
    bounds: Option<Aabb>,
}

impl<'a> Directory<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, Error> {
        Self::parse_with_limits(bytes, Limits::default())
    }

    pub fn parse_with_limits(bytes: &'a [u8], limits: Limits) -> Result<Self, Error> {
        if bytes.len() > limits.max_input_bytes {
            return Err(Error::BudgetExceeded("input"));
        }
        let head = bytes
            .get(..DIRECTORY_RECORD_BYTES)
            .ok_or(Error::InvalidData("truncated PCB directory header"))?;
        let count = read_u32(head, 0) as usize;
        if count > limits.max_directory_entries {
            return Err(Error::BudgetExceeded("directory entry count"));
        }
        let expected_len = count
            .checked_add(1)
            .and_then(|n| n.checked_mul(DIRECTORY_RECORD_BYTES))
            .ok_or(Error::InvalidData("PCB directory size overflow"))?;
        if bytes.len() != expected_len {
            return Err(Error::InvalidData(
                "PCB directory length does not match entry count",
            ));
        }
        let bounds = if count == 0 {
            let raw = read_aabb_unchecked(head, 4);
            if !raw.min.iter().chain(raw.max.iter()).all(|v| v.is_finite()) {
                return Err(Error::InvalidData("non-finite PCB directory bounds"));
            }
            None
        } else {
            Some(read_aabb(head, 4)?)
        };
        let mut seen = BTreeSet::new();
        for row in bytes[DIRECTORY_RECORD_BYTES..].chunks_exact(DIRECTORY_RECORD_BYTES) {
            let id = read_u32(row, 0);
            if !seen.insert(id) {
                return Err(Error::DuplicateEntry(id));
            }
            read_aabb(row, 4)?;
        }
        Ok(Self {
            bytes,
            count,
            bounds,
        })
    }

    /// Overall zone collision AABB from the 32-byte directory header, or `None`
    /// when `is_empty()` (empty retail files store `[+f32::MAX, -f32::MAX]` sentinels).
    pub fn bounds(self) -> Option<Aabb> {
        self.bounds
    }

    pub fn len(self) -> usize {
        self.count
    }

    pub fn is_empty(self) -> bool {
        self.count == 0
    }

    pub fn entry(self, index: usize) -> Option<DirectoryEntry> {
        if index >= self.count {
            return None;
        }
        let off = (index + 1) * DIRECTORY_RECORD_BYTES;
        let row = &self.bytes[off..off + DIRECTORY_RECORD_BYTES];
        Some(DirectoryEntry {
            id: read_u32(row, 0),
            bounds: read_aabb_unchecked(row, 4),
        })
    }

    pub fn entries(self) -> impl ExactSizeIterator<Item = DirectoryEntry> + 'a {
        let bytes = self.bytes;
        (0..self.count).map(move |index| {
            let off = (index + 1) * DIRECTORY_RECORD_BYTES;
            let row = &bytes[off..off + DIRECTORY_RECORD_BYTES];
            DirectoryEntry {
                id: read_u32(row, 0),
                bounds: read_aabb_unchecked(row, 4),
            }
        })
    }
}

/// On-disk byte stride of each triangle primitive in a [`PcbMesh`].
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum PrimitiveWidth {
    /// 6 bytes: 3 local vertex indices + 3 trailing material/flag bytes.
    Compact6,
    /// 12 bytes: 3 local vertex indices + 9 trailing material/flag bytes.
    Wide12,
}

impl PrimitiveWidth {
    pub fn byte_len(self) -> usize {
        match self {
            Self::Compact6 => 6,
            Self::Wide12 => 12,
        }
    }
}

/// One local-indexed collision triangle inside a [`PcbNode`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PcbPrimitive {
    /// Local indices into [`PcbNode::vertices`].
    pub indices: [u8; 3],
    extra_len: u8,
    extra: [u8; 9],
}

impl PcbPrimitive {
    /// Trailing material/flag bytes following the 3 vertex indices (3 bytes for
    /// [`PrimitiveWidth::Compact6`] or 9 bytes for [`PrimitiveWidth::Wide12`]).
    pub fn extra_bytes(&self) -> &[u8] {
        &self.extra[..usize::from(self.extra_len)]
    }
}

/// One node of a [`PcbMesh`] binary bounding-volume tree.
#[derive(Clone, Debug, PartialEq)]
pub struct PcbNode {
    /// Byte offset of this node in the source `.pcb` buffer.
    pub offset: usize,
    /// Node bounding box in mesh-local (BGPart) or world (terrain) metres.
    pub bounds: Aabb,
    /// Index of left child in [`PcbMesh::nodes`], if present.
    pub left_child: Option<usize>,
    /// Index of right child in [`PcbMesh::nodes`], if present.
    pub right_child: Option<usize>,
    /// Decompressed node vertices (raw `f32` vertices followed by dequantized `u16` vertices).
    pub vertices: Vec<[f32; 3]>,
    /// Triangles referencing [`Self::vertices`].
    pub primitives: Vec<PcbPrimitive>,
}

impl PcbNode {
    /// Iterate over decoded 3D triangles `[[f32; 3]; 3]` owned by this node.
    pub fn triangles(&self) -> impl ExactSizeIterator<Item = [[f32; 3]; 3]> + '_ {
        self.primitives.iter().map(|p| {
            [
                self.vertices[usize::from(p.indices[0])],
                self.vertices[usize::from(p.indices[1])],
                self.vertices[usize::from(p.indices[2])],
            ]
        })
    }
}

/// Decoded Win32 PCB collision mesh (versions 0, 1, and 4).
#[derive(Clone, Debug, PartialEq)]
pub struct PcbMesh {
    pub version: u32,
    /// Primitive count recorded in the 16-byte file header. Note that some retail
    /// v1 resources record a stale count larger than the sum of node primitives.
    pub header_primitive_count: u32,
    pub primitive_width: PrimitiveWidth,
    /// Tree nodes in traversal order (root at index `0`).
    pub nodes: Vec<PcbNode>,
}

impl PcbMesh {
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        Self::parse_with_limits(bytes, Limits::default())
    }

    pub fn parse_with_limits(bytes: &[u8], limits: Limits) -> Result<Self, Error> {
        if bytes.len() > limits.max_input_bytes {
            return Err(Error::BudgetExceeded("input"));
        }
        let header = bytes
            .get(..MESH_HEADER_BYTES)
            .ok_or(Error::InvalidData("truncated PCB header"))?;
        if read_u32(header, 0) != 0 {
            return Err(Error::InvalidData("expected PCB mesh kind 0"));
        }
        let version = read_u32(header, 4);
        if !matches!(version, 0 | 1 | 4) {
            return Err(Error::UnsupportedVersion(version));
        }
        let node_count = u64::from(read_u32(header, 8)) + 1;
        let header_primitive_count = read_u32(header, 12);
        let prim_count = header_primitive_count as usize;
        if node_count > limits.max_nodes as u64 {
            return Err(Error::BudgetExceeded("node count"));
        }
        if prim_count > limits.max_primitives {
            return Err(Error::BudgetExceeded("primitive count"));
        }
        if node_count > (bytes.len() / NODE_HEADER_BYTES) as u64 || prim_count > bytes.len() / 6 {
            return Err(Error::InvalidData("invalid PCB header counts"));
        }

        // Walk child pointers to find every reachable node start and bound each node's byte extent.
        let mut starts = BTreeSet::new();
        let mut pending = vec![MESH_HEADER_BYTES];
        let mut traversal = Vec::new();
        let mut child_offsets: Vec<(Option<usize>, Option<usize>)> = Vec::new();

        while let Some(start) = pending.pop() {
            let node = bytes
                .get(start..)
                .and_then(|b| b.get(..NODE_HEADER_BYTES))
                .ok_or(Error::InvalidData("truncated PCB node"))?;
            if !starts.insert(start) || (starts.len() as u64) > node_count {
                return Err(Error::InvalidData("repeated or excessive PCB node"));
            }
            let left_rel = read_u32(node, 8) as usize;
            let right_rel = read_u32(node, 12) as usize;
            let left_abs = if left_rel != 0 {
                if left_rel < NODE_HEADER_BYTES {
                    return Err(Error::InvalidData("overlapping PCB left child"));
                }
                Some(
                    start
                        .checked_add(left_rel)
                        .ok_or(Error::InvalidData("PCB child offset overflow"))?,
                )
            } else {
                None
            };
            let right_abs = if right_rel != 0 {
                if right_rel < NODE_HEADER_BYTES {
                    return Err(Error::InvalidData("overlapping PCB right child"));
                }
                Some(
                    start
                        .checked_add(right_rel)
                        .ok_or(Error::InvalidData("PCB child offset overflow"))?,
                )
            } else {
                None
            };
            traversal.push(start);
            child_offsets.push((left_abs, right_abs));
            // Push right then left so left is popped first (matching DFS order).
            if let Some(r) = right_abs {
                pending.push(r);
            }
            if let Some(l) = left_abs {
                pending.push(l);
            }
        }
        if (starts.len() as u64) != node_count {
            return Err(Error::InvalidData("inconsistent PCB node count"));
        }

        let offset_to_index: BTreeMap<usize, usize> = traversal
            .iter()
            .enumerate()
            .map(|(idx, &off)| (off, idx))
            .collect();
        starts.insert(bytes.len());

        // Retail v1 meshes contain both 6-byte and 12-byte polygons without a distinct version word.
        let mut total_faces = 0usize;
        let mut compact = false;
        let mut wide = false;
        let mut raw_nodes = Vec::with_capacity(traversal.len());
        for (idx, &start) in traversal.iter().enumerate() {
            let limit = *starts
                .range((start + 1)..)
                .next()
                .ok_or(Error::InvalidData("missing PCB node extent"))?;
            let data = &bytes[start..limit];
            let node = data
                .get(..NODE_HEADER_BYTES)
                .ok_or(Error::InvalidData("overlapping PCB nodes"))?;
            let (raw_v, packed_v, count) = if version == 0 {
                (0, read_u32(node, 40) as usize, read_u32(node, 44) as usize)
            } else {
                (
                    usize::from(read_u16(node, 44)),
                    usize::from(read_u16(node, 40)),
                    usize::from(read_u16(node, 42)),
                )
            };
            if raw_v + packed_v > 256 || count > prim_count - total_faces {
                return Err(Error::InvalidData("invalid PCB node vertex/face counts"));
            }
            total_faces += count;
            let raw_end = NODE_HEADER_BYTES + raw_v * 12;
            let packed_end = raw_end + packed_v * 6;
            let primitives = data
                .get(packed_end..)
                .ok_or(Error::InvalidData("truncated PCB vertices"))?;
            if version == 1 && count > 0 {
                let short_end = count * 6;
                let long_end = count * 12;
                if primitives.len() < long_end {
                    compact = true;
                } else if primitives[short_end..long_end].iter().any(|&b| b != 0) {
                    wide = true;
                }
            }
            raw_nodes.push((
                idx, start, data, raw_v, packed_v, count, raw_end, packed_end,
            ));
        }
        if compact && wide {
            return Err(Error::InvalidData("inconsistent PCB polygon widths"));
        }

        let primitive_width = if version == 4 || wide {
            PrimitiveWidth::Wide12
        } else {
            PrimitiveWidth::Compact6
        };
        let prim_stride = primitive_width.byte_len();

        let mut nodes = Vec::with_capacity(raw_nodes.len());
        let mut decoded_faces = 0usize;
        for (idx, start, data, raw_v, packed_v, count, raw_end, packed_end) in raw_nodes {
            let node = &data[..NODE_HEADER_BYTES];
            let bounds = read_aabb(node, 16)?;
            let prim_bytes = data
                .get(packed_end..)
                .and_then(|p| p.get(..count * prim_stride))
                .ok_or(Error::InvalidData("truncated PCB polygons"))?;

            let mut vertices = Vec::with_capacity(raw_v + packed_v);
            for v in data[NODE_HEADER_BYTES..raw_end].chunks_exact(12) {
                vertices.push([read_f32(v, 0), read_f32(v, 4), read_f32(v, 8)]);
            }
            let scale = [
                (bounds.max[0] - bounds.min[0]) / 65535.0,
                (bounds.max[1] - bounds.min[1]) / 65535.0,
                (bounds.max[2] - bounds.min[2]) / 65535.0,
            ];
            for v in data[raw_end..packed_end].chunks_exact(6) {
                vertices.push([
                    f32::from(read_u16(v, 0)) * scale[0] + bounds.min[0],
                    f32::from(read_u16(v, 2)) * scale[1] + bounds.min[1],
                    f32::from(read_u16(v, 4)) * scale[2] + bounds.min[2],
                ]);
            }
            if !vertices.iter().flatten().all(|x| x.is_finite()) {
                return Err(Error::InvalidData("non-finite PCB vertex"));
            }

            let mut primitives = Vec::with_capacity(count);
            for raw_prim in prim_bytes.chunks_exact(prim_stride) {
                let indices = [raw_prim[0], raw_prim[1], raw_prim[2]];
                if indices.iter().any(|&i| usize::from(i) >= vertices.len()) {
                    return Err(Error::InvalidData("PCB vertex index out of range"));
                }
                let mut extra = [0u8; 9];
                let extra_len = prim_stride - 3;
                extra[..extra_len].copy_from_slice(&raw_prim[3..prim_stride]);
                primitives.push(PcbPrimitive {
                    indices,
                    extra_len: extra_len as u8,
                    extra,
                });
            }
            decoded_faces += primitives.len();

            let (left_abs, right_abs) = child_offsets[idx];
            nodes.push(PcbNode {
                offset: start,
                bounds,
                left_child: left_abs.map(|o| offset_to_index[&o]),
                right_child: right_abs.map(|o| offset_to_index[&o]),
                vertices,
                primitives,
            });
        }

        if version != 1 && decoded_faces != prim_count {
            return Err(Error::InvalidData("inconsistent PCB primitive count"));
        }

        Ok(Self {
            version,
            header_primitive_count,
            primitive_width,
            nodes,
        })
    }

    /// Root node bounding box.
    pub fn bounds(&self) -> Option<Aabb> {
        self.nodes.first().map(|n| n.bounds)
    }

    /// Total number of collision triangles across all nodes.
    pub fn triangle_count(&self) -> usize {
        self.nodes.iter().map(|n| n.primitives.len()).sum()
    }

    /// Iterate over every decoded triangle `[[f32; 3]; 3]` across all nodes.
    pub fn triangles(&self) -> impl Iterator<Item = [[f32; 3]; 3]> + '_ {
        self.nodes.iter().flat_map(|node| node.triangles())
    }
}

fn read_u16(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

fn read_u32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn read_f32(b: &[u8], off: usize) -> f32 {
    f32::from_bits(read_u32(b, off))
}

fn read_aabb_unchecked(b: &[u8], off: usize) -> Aabb {
    Aabb {
        min: [read_f32(b, off), read_f32(b, off + 4), read_f32(b, off + 8)],
        max: [
            read_f32(b, off + 12),
            read_f32(b, off + 16),
            read_f32(b, off + 20),
        ],
    }
}

fn read_aabb(b: &[u8], off: usize) -> Result<Aabb, Error> {
    let aabb = read_aabb_unchecked(b, off);
    for axis in 0..3 {
        if !(aabb.min[axis].is_finite()
            && aabb.max[axis].is_finite()
            && aabb.min[axis] <= aabb.max[axis])
        {
            return Err(Error::InvalidData("invalid PCB bounding box"));
        }
    }
    Ok(aabb)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn single_node_v4() -> Vec<u8> {
        let mut pcb = vec![0u8; 16 + 48 + 3 * 12 + 12];
        pcb[4..8].copy_from_slice(&4u32.to_le_bytes());
        pcb[12..16].copy_from_slice(&1u32.to_le_bytes());
        // Node bounds: min=(0,0,0), max=(1,2,1)
        for (i, v) in [0.0f32, 0.0, 0.0, 1.0, 2.0, 1.0].into_iter().enumerate() {
            pcb[16 + 16 + i * 4..16 + 20 + i * 4].copy_from_slice(&v.to_le_bytes());
        }
        pcb[16 + 42..16 + 44].copy_from_slice(&1u16.to_le_bytes());
        pcb[16 + 44..16 + 46].copy_from_slice(&3u16.to_le_bytes());
        for (dst, value) in pcb[64..100]
            .chunks_exact_mut(4)
            .zip([0.0f32, 0.0, 0.0, 0.0, 2.0, 1.0, 1.0, 0.0, 0.0])
        {
            dst.copy_from_slice(&value.to_le_bytes());
        }
        pcb[100..103].copy_from_slice(&[0, 1, 2]);
        pcb[103..107].copy_from_slice(&[0x11, 0x22, 0x33, 0x44]);
        pcb
    }

    #[test]
    fn parses_mesh_and_validates_malformed_inputs() {
        let mesh = PcbMesh::parse(&single_node_v4()).unwrap();
        assert_eq!(mesh.version, 4);
        assert_eq!(mesh.primitive_width, PrimitiveWidth::Wide12);
        assert_eq!(mesh.triangle_count(), 1);
        assert_eq!(
            mesh.triangles().collect::<Vec<_>>(),
            [[[0.0, 0.0, 0.0], [0.0, 2.0, 1.0], [1.0, 0.0, 0.0]]]
        );
        assert_eq!(
            &mesh.nodes[0].primitives[0].extra_bytes()[..4],
            &[0x11, 0x22, 0x33, 0x44]
        );

        for (index, value) in [(4, 5), (12, 2), (24, 52), (101, 3)] {
            let mut malformed = single_node_v4();
            malformed[index] = value;
            assert!(PcbMesh::parse(&malformed).is_err());
        }
        let short = single_node_v4();
        for end in 0..short.len() {
            assert!(PcbMesh::parse(&short[..end]).is_err());
        }
    }

    #[test]
    fn parses_directory_and_formats_paths() {
        let mut dir = vec![0u8; 32 * 3];
        dir[0..4].copy_from_slice(&2u32.to_le_bytes());
        for (i, v) in [-10.0f32, 0.0, -20.0, 10.0, 5.0, 20.0]
            .into_iter()
            .enumerate()
        {
            dir[4 + i * 4..8 + i * 4].copy_from_slice(&v.to_le_bytes());
        }
        dir[32..36].copy_from_slice(&413u32.to_le_bytes());
        dir[64..68].copy_from_slice(&511u32.to_le_bytes());

        let parsed = Directory::parse(&dir).unwrap();
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed.bounds().unwrap().min, [-10.0, 0.0, -20.0]);
        assert_eq!(parsed.entry(0).unwrap().filename(), "tr0413.pcb");

        // Empty list.pcb with inverted [+f32::MAX, -f32::MAX] sentinel bounds.
        let mut empty = vec![0u8; 32];
        for i in 0..3 {
            empty[4 + i * 4..8 + i * 4].copy_from_slice(&f32::MAX.to_le_bytes());
            empty[16 + i * 4..20 + i * 4].copy_from_slice(&(-f32::MAX).to_le_bytes());
        }
        let empty_dir = Directory::parse(&empty).unwrap();
        assert!(empty_dir.is_empty());
        assert_eq!(empty_dir.bounds(), None);
        assert_eq!(
            list_path("bg/ffxiv/fst_f1/fld/f1f1"),
            "bg/ffxiv/fst_f1/fld/f1f1/collision/list.pcb"
        );
        assert_eq!(
            block_path_from_list("bg/ffxiv/fst_f1/fld/f1f1/collision/list.pcb", 413).as_deref(),
            Some("bg/ffxiv/fst_f1/fld/f1f1/collision/tr0413.pcb")
        );

        // Reject duplicate block ID.
        dir[64..68].copy_from_slice(&413u32.to_le_bytes());
        assert_eq!(
            Directory::parse(&dir).unwrap_err(),
            Error::DuplicateEntry(413)
        );
    }
}
