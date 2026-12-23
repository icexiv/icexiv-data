//! Top-level environment objects in single-LGP1 Win32 layer groups.
//! Retain unbound spaces (ID zero), duplicate IDs and unknown shape codes.
//! Layer flags describe static layout data, not runtime activation.
use crate::{
    binary::{slice, u16_at, u32_at},
    sgb::Transform,
};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    InvalidData(&'static str),
    BudgetExceeded,
    AllocationFailed,
}
impl From<&'static str> for Error {
    fn from(reason: &'static str) -> Self {
        Self::InvalidData(reason)
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "LGB: {self:?}")
    }
}
impl std::error::Error for Error {}

#[derive(Debug, Default)]
pub struct Environment<'a> {
    pub spaces: Vec<EnvSpace<'a>>,
    pub locations: Vec<EnvLocation<'a>>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvSpace<'a> {
    pub id: u32,
    pub layer_id: u32,
    pub active: bool,
    pub festival_id: u16,
    pub transform: Transform,
    pub bound_instance_id: u32,
    pub envb: &'a str,
    pub essb: &'a str,
    /// Raw shape code. Cuboids use 2.
    pub shape: u32,
    pub is_env_map_shooting_point: bool,
    pub priority: u8,
    pub effective_range: f32,
    pub interpolation_time: u32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvLocation<'a> {
    pub id: u32,
    pub layer_id: u32,
    pub active: bool,
    pub festival_id: u16,
    pub transform: Transform,
    pub amb: &'a str,
    pub tex: &'a str,
}

fn offset(data: &[u8], base: usize, field: usize) -> Result<usize, Error> {
    base.checked_add_signed(u32_at(data, field)? as i32 as isize)
        .filter(|&n| n <= data.len())
        .ok_or("invalid offset".into())
}

fn offsets<'a>(
    data: &'a [u8],
    base: usize,
    budget: &mut usize,
) -> Result<impl Iterator<Item = Result<usize, Error>> + 'a, Error> {
    let count = u32_at(data, base + 12)? as usize;
    *budget = budget.checked_sub(count).ok_or(Error::BudgetExceeded)?;
    let table = offset(data, base, base + 8)?;
    slice(data, table, count * 4)?;
    Ok((0..count).map(move |i| offset(data, table, table + i * 4)))
}

fn path(data: &[u8], base: usize, field: usize) -> Result<&str, Error> {
    if u32_at(data, field)? == 0 {
        return Ok("");
    }
    let tail = &data[offset(data, base, field)?..];
    let end = tail
        .iter()
        .take(1024)
        .position(|&c| c == 0)
        .ok_or("invalid path")?;
    Ok(std::str::from_utf8(&tail[..end]).map_err(|_| "invalid UTF-8 path")?)
}

/// Parse at most 64 MiB, 65,536 layers, one million instances and 65,536
/// environment objects. Resource paths include at most 1023 bytes before NUL.
pub fn environment(data: &[u8]) -> Result<Environment<'_>, Error> {
    if data.len() > 64 << 20 {
        return Err(Error::BudgetExceeded);
    }
    if slice(data, 0, 4)? != b"LGB1"
        || u32_at(data, 4)? as usize != data.len()
        || u32_at(data, 8)? != 1
        || slice(data, 12, 4)? != b"LGP1"
        || u32_at(data, 16)? != 24
    {
        return Err("unsupported file header".into());
    }
    let mut env = Environment::default();
    let mut instances = 1_000_000;
    let mut layers = 65536;
    for layer in offsets(data, 20, &mut layers)? {
        let layer = layer?;
        let header = slice(data, layer, 52)?;
        let layer_id = u32_at(header, 0)?;
        let active = header[16] != 0;
        let festival_id = u16_at(header, 24)?;
        for object in offsets(data, layer, &mut instances)? {
            let p = object?;
            let header = slice(data, p, 48)?;
            let kind = u32_at(header, 0)?;
            if !matches!(kind, 13 | 47) {
                continue;
            }
            if env.locations.len() + env.spaces.len() >= 65536 {
                return Err(Error::BudgetExceeded);
            }
            let id = u32_at(header, 4)?;
            let transform = Transform::read(header)?;
            if kind == 13 {
                let body = slice(data, p, 84)?;
                let effective_range = f32::from_bits(u32_at(body, 64)?);
                if !effective_range.is_finite() {
                    return Err("nonfinite effective range".into());
                }
                env.spaces
                    .try_reserve(1)
                    .map_err(|_| Error::AllocationFailed)?;
                env.spaces.push(EnvSpace {
                    id,
                    layer_id,
                    active,
                    festival_id,
                    transform,
                    envb: path(data, p, p + 48)?,
                    bound_instance_id: u32_at(body, 52)?,
                    shape: u32_at(body, 56)?,
                    is_env_map_shooting_point: body[60] != 0,
                    priority: body[61],
                    effective_range,
                    interpolation_time: u32_at(body, 68)?,
                    essb: path(data, p, p + 80)?,
                });
            } else {
                slice(data, p, 56)?;
                env.locations
                    .try_reserve(1)
                    .map_err(|_| Error::AllocationFailed)?;
                env.locations.push(EnvLocation {
                    id,
                    layer_id,
                    active,
                    festival_id,
                    transform,
                    amb: path(data, p, p + 48)?,
                    tex: path(data, p, p + 52)?,
                });
            }
        }
    }
    Ok(env)
}
