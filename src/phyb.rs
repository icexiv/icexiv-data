//! Bounded reader for Win32 little-endian character physics definitions (`*.phyb`).
//!
//! A `.phyb` file describes bone-attached collision shapes (`Capsule`, `Sphere`,
//! `Plane`, `Ellipsoid`, `ThreePointPlane`) and spring/chain simulators.
//! Simulator-internal table offsets are relative to the start of the simulator
//! header array (4 bytes after the simulator section offset), not the file header.
//! Fixed 32-byte bone/collider names may contain non-UTF-8 trailing bytes after the
//! first NUL terminator.

use std::fmt;

/// Expected little-endian version word (`0x0100_0001`).
pub const VERSION: u32 = 0x0100_0001;

const EMPTY_PHYB_SENTINEL: [u8; 12] = [0, 0, 0, 0, 12, 0, 0, 0, 12, 0, 0, 0];

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Error {
    InvalidData(&'static str),
    UnsupportedHeader,
    BudgetExceeded(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidData(reason) => write!(f, "invalid PHYB data: {reason}"),
            Self::UnsupportedHeader => write!(f, "unsupported PHYB header"),
            Self::BudgetExceeded(what) => write!(f, "PHYB {what} budget exceeded"),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_input_bytes: usize,
    pub max_simulators: usize,
    pub max_chain_budget: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_input_bytes: 16 * 1024 * 1024,
            max_simulators: 256,
            max_chain_budget: 65_536,
        }
    }
}

/// Decoded character physics file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Phyb {
    pub colliders: Vec<Collider>,
    pub simulators: Vec<Simulator>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Collider {
    pub name: String,
    pub bone: String,
    pub offset: [f32; 3],
    pub radius: f32,
    pub shape: Shape,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Capsule {
        end_bone: String,
        end_offset: [f32; 3],
    },
    Sphere,
    Plane {
        normal: [f32; 3],
    },
    Ellipsoid {
        axes: [[f32; 3]; 3],
    },
    ThreePointPlane {
        points: [[f32; 3]; 2],
        bindings: [u8; 64],
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Filter {
    pub name: String,
    pub side: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Simulator {
    pub group: u8,
    pub flags: u8,
    pub gravity: [f32; 3],
    pub wind: [f32; 3],
    pub iterations: u16,
    pub collision_iterations: u16,
    pub filters: Vec<Filter>,
    pub chains: Vec<Chain>,
    pub springs: Vec<Spring>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub chains: [u16; 2],
    pub nodes: [u16; 2],
    pub stretch: f32,
    pub compress: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chain {
    pub damping: f32,
    pub speed: f32,
    pub friction: f32,
    pub collision_damping: f32,
    pub repulsion: f32,
    pub tip: [f32; 3],
    pub kind: u32,
    pub filters: Vec<Filter>,
    pub nodes: Vec<Node>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node {
    pub bone: String,
    pub radius: f32,
    pub attraction: f32,
    pub wind: f32,
    pub gravity: f32,
    pub cone: f32,
    pub axis: [f32; 3],
    pub plane: [f32; 3],
    pub mask: u32,
    pub continuous: u32,
}

impl Phyb {
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        Self::parse_with_limits(bytes, Limits::default())
    }

    pub fn parse_with_limits(bytes: &[u8], limits: Limits) -> Result<Self, Error> {
        if bytes.len() > limits.max_input_bytes {
            return Err(Error::BudgetExceeded("input"));
        }
        let mut out = Self::default();
        if bytes == EMPTY_PHYB_SENTINEL {
            return Ok(out);
        }
        if bytes.len() < 16 || read_u32(bytes, 0) != VERSION || read_u32(bytes, 8) != 16 {
            return Err(Error::UnsupportedHeader);
        }
        let sim_offset = read_u32(bytes, 12) as usize;
        let collision = bytes
            .get(16..sim_offset)
            .ok_or(Error::InvalidData("invalid PHYB simulator offset"))?;
        if !collision.is_empty() {
            if collision.len() < 8 {
                return Err(Error::InvalidData("short PHYB collision header"));
            }
            let mut at = 8usize;
            for (kind, stride) in [124usize, 116, 92, 168, 80].into_iter().enumerate() {
                let count = usize::from(collision[kind]);
                for rec in records(collision, at as u32, count, stride)? {
                    let (pos_off, shape) = match kind {
                        0 => (
                            96,
                            Shape::Capsule {
                                end_bone: read_name(rec, 64),
                                end_offset: read_vec3(rec, 108)?,
                            },
                        ),
                        1 => (
                            100,
                            Shape::Ellipsoid {
                                axes: [
                                    read_vec3(rec, 64)?,
                                    read_vec3(rec, 76)?,
                                    read_vec3(rec, 88)?,
                                ],
                            },
                        ),
                        2 => (
                            64,
                            Shape::Plane {
                                normal: read_vec3(rec, 76)?,
                            },
                        ),
                        3 => (
                            128,
                            Shape::ThreePointPlane {
                                bindings: rec[64..128].try_into().unwrap(),
                                points: [read_vec3(rec, 140)?, read_vec3(rec, 152)?],
                            },
                        ),
                        _ => (64, Shape::Sphere),
                    };
                    out.colliders.push(Collider {
                        name: read_name(rec, 0),
                        bone: read_name(rec, 32),
                        offset: read_vec3(rec, pos_off)?,
                        radius: read_f32(rec, stride - 4)?,
                        shape,
                    });
                }
                at = at
                    .checked_add(count * stride)
                    .ok_or(Error::InvalidData("PHYB collision offset overflow"))?;
            }
            if at != collision.len() {
                return Err(Error::InvalidData("unexpected PHYB collision length"));
            }
        }

        if read_u32(bytes, 4) & 2 == 0 {
            return Ok(out);
        }
        let table = &bytes[sim_offset..];
        if table.len() < 4 {
            return Err(Error::InvalidData("missing PHYB simulator count"));
        }
        let sim_count = read_u32(table, 0) as usize;
        if sim_count > limits.max_simulators {
            return Err(Error::BudgetExceeded("simulator count"));
        }
        let body = &table[4..];
        let mut budget = limits.max_chain_budget;
        for sim in records(body, 0, sim_count, 72)? {
            let mut chains = Vec::new();
            for ch in records(body, read_u32(sim, 48), usize::from(sim[2]), 48)? {
                let node_count = usize::from(read_u16(ch, 2));
                let filter_count = usize::from(read_u16(ch, 0));
                let cost = 1usize
                    .checked_add(node_count)
                    .and_then(|v| v.checked_add(filter_count))
                    .ok_or(Error::BudgetExceeded("chain nodes"))?;
                budget = budget
                    .checked_sub(cost)
                    .ok_or(Error::BudgetExceeded("chain nodes"))?;
                let mut nodes = Vec::with_capacity(node_count);
                for node in records(body, read_u32(ch, 44), node_count, 84)? {
                    nodes.push(Node {
                        bone: read_name(node, 0),
                        radius: read_f32(node, 32)?,
                        attraction: read_f32(node, 36)?,
                        wind: read_f32(node, 40)?,
                        gravity: read_f32(node, 44)?,
                        cone: read_f32(node, 48)?,
                        axis: read_vec3(node, 52)?,
                        plane: read_vec3(node, 64)?,
                        mask: read_u32(node, 76),
                        continuous: read_u32(node, 80),
                    });
                }
                chains.push(Chain {
                    damping: read_f32(ch, 4)?,
                    speed: read_f32(ch, 8)?,
                    friction: read_f32(ch, 12)?,
                    collision_damping: read_f32(ch, 16)?,
                    repulsion: read_f32(ch, 20)?,
                    tip: read_vec3(ch, 24)?,
                    kind: read_u32(ch, 36),
                    filters: read_filters(body, read_u32(ch, 40), filter_count)?,
                    nodes,
                });
            }
            let mut springs = Vec::new();
            for sp in records(body, read_u32(sim, 64), usize::from(sim[6]), 16)? {
                for k in [0usize, 2] {
                    let chain = chains
                        .get(usize::from(read_u16(sp, k)))
                        .ok_or(Error::InvalidData("invalid PHYB spring chain index"))?;
                    if usize::from(read_u16(sp, k + 4)) >= chain.nodes.len() {
                        return Err(Error::InvalidData("invalid PHYB spring node index"));
                    }
                }
                springs.push(Spring {
                    chains: [read_u16(sp, 0), read_u16(sp, 2)],
                    nodes: [read_u16(sp, 4), read_u16(sp, 6)],
                    stretch: read_f32(sp, 8)?,
                    compress: read_f32(sp, 12)?,
                });
            }
            out.simulators.push(Simulator {
                group: sim[37],
                flags: sim[36],
                gravity: read_vec3(sim, 8)?,
                wind: read_vec3(sim, 20)?,
                iterations: read_u16(sim, 32),
                collision_iterations: read_u16(sim, 34),
                filters: read_filters(body, read_u32(sim, 40), usize::from(sim[0]))?,
                chains,
                springs,
            });
        }
        Ok(out)
    }
}

fn read_u16(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

fn read_u32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn read_f32(b: &[u8], off: usize) -> Result<f32, Error> {
    let v = f32::from_bits(read_u32(b, off));
    if !v.is_finite() {
        return Err(Error::InvalidData("non-finite PHYB float"));
    }
    Ok(v)
}

fn read_vec3(b: &[u8], off: usize) -> Result<[f32; 3], Error> {
    Ok([
        read_f32(b, off)?,
        read_f32(b, off + 4)?,
        read_f32(b, off + 8)?,
    ])
}

fn read_name(b: &[u8], off: usize) -> String {
    let slot = &b[off..off + 32];
    let end = slot.iter().position(|&c| c == 0).unwrap_or(slot.len());
    String::from_utf8_lossy(&slot[..end]).into_owned()
}

fn records(
    b: &[u8],
    off: u32,
    count: usize,
    stride: usize,
) -> Result<std::slice::ChunksExact<'_, u8>, Error> {
    let data = if count == 0 {
        &[][..]
    } else {
        let len = count
            .checked_mul(stride)
            .ok_or(Error::InvalidData("PHYB table size overflow"))?;
        b.get(off as usize..)
            .and_then(|s| s.get(..len))
            .ok_or(Error::InvalidData("truncated PHYB table"))?
    };
    Ok(data.chunks_exact(stride))
}

fn read_filters(b: &[u8], off: u32, count: usize) -> Result<Vec<Filter>, Error> {
    if count > 32 {
        return Err(Error::InvalidData("PHYB collision filter mask overflow"));
    }
    Ok(records(b, off, count, 36)?
        .map(|r| Filter {
            name: read_name(r, 0),
            side: read_u32(r, 32),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_empty_sentinel_and_rejects_wrapping_offsets() {
        let empty = Phyb::parse(&EMPTY_PHYB_SENTINEL).unwrap();
        assert!(empty.colliders.is_empty() && empty.simulators.is_empty());

        let mut b = [0u8; 92];
        b[0] = 1;
        b[3] = 1;
        b[4] = 2;
        b[8] = 16;
        b[12] = 16;
        b[16] = 1;
        b[22] = 1;
        b[68..72].fill(255);
        for end in 0..=b.len() {
            assert!(Phyb::parse(&b[..end]).is_err());
        }
    }
}
