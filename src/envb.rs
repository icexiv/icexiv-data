//! Bounded reader for little-endian ENVB/ENVS v6 tables. An unknown track
//! retains its numeric ID and key offsets; a key offset does not imply a
//! known record size. The reader does not select weather or interpolate.

use std::fmt;

const MAX_FILE: usize = 32 * 1024 * 1024;
const MAX_STRING_BYTES: usize = 1024;

pub const TRACK_GLOBAL_LIGHTING: u32 = 0;
pub const TRACK_AUXILIARY_LIGHTING: u32 = 1;
pub const TRACK_CLOUD: u32 = 2;
pub const TRACK_RAIN: u32 = 3;
pub const TRACK_SNOW: u32 = 4;
pub const TRACK_DUST: u32 = 5;
pub const TRACK_WIND: u32 = 6;
pub const TRACK_7: u32 = 7;
pub const TRACK_GLARE: u32 = 8;
pub const TRACK_TONE_MAPPING: u32 = 9;
pub const TRACK_COLOR_GRADING: u32 = 10;
pub const TRACK_WEATHER_VFX: u32 = 11;
pub const TRACK_STARFIELD: u32 = 12;
pub const TRACK_HEIGHT_FOG: u32 = 13;
pub const TRACK_14: u32 = 14;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Header,
    Range,
    NonFinite,
    TrackType,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ENVB: {self:?}")
    }
}

impl std::error::Error for Error {}

#[derive(Clone, Copy)]
pub struct Envb<'a> {
    bytes: &'a [u8],
    count: usize,
}

#[derive(Clone, Copy)]
pub struct Section<'a> {
    bytes: &'a [u8],
    tracks: usize,
    count: usize,
    pub owner_id: u32,
    pub cycle_seconds: f32,
    pub parameter: u32,
    pub weight: f32,
}

#[derive(Clone, Copy)]
pub struct Track<'a> {
    bytes: &'a [u8],
    offsets: usize,
    count: usize,
    pub id: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct ColorIntensity {
    pub rgba: [u8; 4],
    pub intensity: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct GlobalLighting {
    pub seconds: f32,
    pub ambient_scale: f32,
    pub ambient_saturation: f32,
    pub ambient_attenuation: f32,
    pub extra_ambient_weight: f32,
    pub sunlight: ColorIntensity,
    pub extra_ambient: ColorIntensity,
    pub moonlight: ColorIntensity,
}

/// Trailing fields of ENVS v6 track 0 (`+0x20..+0x2b` and optional `007V` `+0x30`).
#[derive(Clone, Copy, Debug)]
pub struct GlobalLightingExtension {
    pub seconds: f32,
    /// Raw float at `+0x20` (uploaded directly and squared in the global lighting pass).
    pub raw_20: f32,
    /// Raw float at `+0x24`.
    pub raw_24: f32,
    /// Raw float at `+0x28`.
    pub raw_28: f32,
    /// Optional `007V` float at `+0x30` when bytes `+0x2c..+0x30` are `b"007V"`.
    pub v007_30: Option<f32>,
}

/// ENVS v6 track 1: three directional auxiliary/character fill lights.
#[derive(Clone, Copy, Debug)]
pub struct AuxiliaryLighting {
    pub seconds: f32,
    pub lights: [ColorIntensity; 3],
    /// Per-light elevation/pitch angles in degrees (`+0x10`, `+0x14`, `+0x18`).
    pub elevation_degrees: [f32; 3],
    /// Shared azimuth/yaw base angle in degrees (`+0x1c`).
    pub azimuth_degrees: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Cloud {
    pub seconds: f32,
    pub primary: u32,
    pub secondary: u32,
    pub primary_intensity: f32,
    pub secondary_intensity: f32,
    pub diffuse: ColorIntensity,
    pub ambient: ColorIntensity,
}

/// ENVS v6 tracks 3 (rain), 4 (snow), and 5 (dust/ambient particles).
#[derive(Clone, Copy, Debug)]
pub struct WeatherParticle {
    pub seconds: f32,
    /// Particle density / spawn weight (`+0x04`).
    pub density: f32,
    /// Particle fall or drift speed (`+0x08`).
    pub speed: f32,
    /// Particle scale / size (`+0x0c`).
    pub size: f32,
    /// Raw float at `+0x10`.
    pub raw_10: f32,
    /// Raw float at `+0x14`.
    pub raw_14: f32,
    /// Raw float at `+0x18`.
    pub raw_18: f32,
    /// Raw float at `+0x1c`.
    pub raw_1c: f32,
    /// Referenced color record (`+0x20`); the client scales alpha by `intensity`.
    pub color: ColorIntensity,
    /// Raw texture/variant index at `+0x24` (`0` for rain/snow, `0..=10` for dust).
    pub texture_index: u32,
}

/// ENVS v6 track 6: global wind field with optional `007V` extension at `+0x10`.
#[derive(Clone, Copy, Debug)]
pub struct Wind {
    pub seconds: f32,
    /// Primary wind angle in degrees (`+0x04`); the client evaluates `(deg - 180) * pi / 180`.
    pub angle_degrees: f32,
    /// Raw 32-bit word at `+0x08` skipped by the client loader.
    pub raw_08: u32,
    /// Primary wind speed / strength (`+0x0c`).
    pub speed: f32,
    /// Optional `007V` extension starting at `+0x10`.
    pub v007: Option<WindV007>,
}

/// Optional `007V` extension payload of ENVS v6 track 6 (`+0x14..+0x2c`).
#[derive(Clone, Copy, Debug)]
pub struct WindV007 {
    /// Secondary/wave angle in degrees (`+0x14`); the client evaluates `(deg - 180) * pi / 180`.
    pub secondary_angle_degrees: f32,
    /// Raw float at `+0x18` (client default `512.0` when `007V` is absent).
    pub raw_18: f32,
    /// Raw float at `+0x1c` (client default `0.0` when `007V` is absent).
    pub raw_1c: f32,
    /// Raw float at `+0x20` (client default `512.0` when `007V` is absent).
    pub raw_20: f32,
    /// Raw float at `+0x24` (client default `0.0` when `007V` is absent).
    pub raw_24: f32,
    /// Raw float at `+0x28` (client default `0.0` when `007V` is absent).
    pub raw_28: f32,
}

/// ENVS v6 track 7: 24-byte key prefix with two color references.
#[derive(Clone, Copy, Debug)]
pub struct Track7 {
    pub seconds: f32,
    /// Raw 32-bit word at `+0x04` unread by the client loader.
    pub raw_04: u32,
    /// First referenced color record (`+0x08`); the client reads RGB bytes.
    pub primary_color: ColorIntensity,
    /// Second referenced color record (`+0x0c`); the client reads RGB bytes.
    pub secondary_color: ColorIntensity,
    /// Raw float at `+0x10`.
    pub raw_10: f32,
    /// Raw float at `+0x14`.
    pub raw_14: f32,
}

/// ENVS v6 track 8: 20-byte glare/bloom weight key.
#[derive(Clone, Copy, Debug)]
pub struct Glare {
    pub seconds: f32,
    /// Raw 32-bit word at `+0x04` unread by the client loader.
    pub raw_04: u32,
    /// Raw float at `+0x08` (stored in runtime slot 1).
    pub raw_08: f32,
    /// Raw float at `+0x0c` (stored in runtime slot 0).
    pub raw_0c: f32,
    /// Raw float at `+0x10` (stored in runtime slot 2).
    pub raw_10: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct ToneMapping {
    pub seconds: f32,
    pub adaptation_rate: f32,
    /// Raw (W, X, Y) fields. These are not UE exposure values.
    pub adapted_luminance_wxy: [f32; 3],
    /// Raw (Y, X) fields.
    pub tone_map_yx: [f32; 2],
}

/// ENVS v6 track 10: post-process color grading with optional `007V` extension at `+0x34`.
#[derive(Clone, Copy, Debug)]
pub struct ColorGrading {
    pub seconds: f32,
    /// Hue rotation in degrees (`+0x04`; divided by `180.0` before rotation matrix setup).
    pub hue_degrees: f32,
    /// Primary saturation adjustment (`+0x08`).
    pub saturation: f32,
    /// Brightness / lightness adjustment (`+0x0c`).
    pub brightness: f32,
    /// Contrast adjustment (`+0x10`).
    pub contrast: f32,
    /// Primary tint/filter color record (`+0x14`); the client reads RGB bytes.
    pub color_filter: ColorIntensity,
    /// Primary tint/filter blend weight (`+0x18`).
    pub color_filter_intensity: f32,
    /// Sepia matrix blend weight (`+0x1c`).
    pub sepia: f32,
    /// Rec.601 luminance monochrome blend weight (`+0x20`).
    pub monochrome: f32,
    /// Color inversion blend weight (`+0x24`).
    pub invert: f32,
    /// Raw float at `+0x28`.
    pub raw_28: f32,
    /// Raw float at `+0x2c`.
    pub raw_2c: f32,
    /// Mode byte at `+0x30`: `0` folds brightness/contrast into the color matrix;
    /// non-zero routes them to post-process uniforms.
    pub mode: u8,
    /// Optional `007V` secondary color-grading extension starting at `+0x34`.
    pub v007: Option<ColorGradingV007>,
}

/// Optional `007V` extension payload of ENVS v6 track 10 (`+0x38..+0x4c`).
#[derive(Clone, Copy, Debug)]
pub struct ColorGradingV007 {
    /// Secondary saturation adjustment (`+0x38`).
    pub secondary_saturation: f32,
    /// Raw float at `+0x3c`.
    pub raw_3c: f32,
    /// Raw float at `+0x40`.
    pub raw_40: f32,
    /// Secondary tint/filter blend weight (`+0x44`).
    pub secondary_color_filter_intensity: f32,
    /// Secondary tint/filter color record (`+0x48`); the client reads RGB bytes.
    pub secondary_color_filter: ColorIntensity,
}

/// ENVS v6 track 11: weather/atmospheric AVFX references and color parameters.
#[derive(Clone, Copy, Debug)]
pub struct WeatherVfx<'a> {
    bytes: &'a [u8],
    string_table: usize,
    effect_count: usize,
    pub seconds: f32,
    /// Per-effect colors referenced at `+0x0c` and `+0x10`.
    pub effect_colors: [ColorIntensity; 2],
    /// Raw flag byte at `+0x14`.
    pub flag_14: u8,
    /// Raw float at `+0x18`.
    pub raw_18: f32,
    /// Color record referenced at `+0x1c`.
    pub raw_color_1c: ColorIntensity,
    /// Color record referenced at `+0x20`.
    pub raw_color_20: ColorIntensity,
    /// Raw float at `+0x24`.
    pub raw_24: f32,
    /// Raw float at `+0x28`.
    pub raw_28: f32,
    /// Raw float at `+0x2c`.
    pub raw_2c: f32,
}

impl<'a> WeatherVfx<'a> {
    pub fn effect_count(&self) -> usize {
        self.effect_count
    }

    pub fn effect_path_bytes(&self, index: usize) -> Result<&'a [u8], Error> {
        if index >= self.effect_count {
            return Err(Error::Range);
        }
        let at = relative(
            self.string_table,
            word(self.bytes, self.string_table + index * 4)?,
        )?;
        cstr(self.bytes, at)
    }

    pub fn effect_path(&self, index: usize) -> Result<&'a str, Error> {
        std::str::from_utf8(self.effect_path_bytes(index)?).map_err(|_| Error::Header)
    }

    pub fn effect_paths(&self) -> impl ExactSizeIterator<Item = Result<&'a str, Error>> + '_ {
        (0..self.effect_count).map(|index| self.effect_path(index))
    }
}

/// ENVS v6 track 12: three star layer weights at the key start.
#[derive(Clone, Copy, Debug)]
pub struct Starfield {
    pub seconds: f32,
    pub layer_intensity: [f32; 3],
}

/// Trailing moon/celestial fields of ENVS v6 track 12 (`+0x10..+0x20`).
#[derive(Clone, Copy, Debug)]
pub struct StarfieldMoon {
    pub seconds: f32,
    /// Raw float at `+0x10`.
    pub raw_10: f32,
    /// Color record referenced at `+0x14`.
    pub color: ColorIntensity,
    /// Raw float at `+0x18`.
    pub raw_18: f32,
    /// Raw float at `+0x1c`.
    pub raw_1c: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct HeightFog {
    pub seconds: f32,
    pub color: ColorIntensity,
    /// Eye-space depth at the start of the first ramp, in metres.
    pub distance_start: f32,
    /// Opacity increase per 1,000 metres of view depth.
    pub distance_slope_per_km: f32,
    pub second_distance_start: f32,
    pub density: f32,
    pub height: f32,
    pub height_falloff: f32,
    pub start_distance: f32,
    /// Independent density in the same units as the first layer.
    pub second_density: f32,
    pub second_height_delta: f32,
    pub second_height_falloff: f32,
    pub directional_color: ColorIntensity,
    pub directional_start_distance: f32,
    pub directional_intensity: f32,
    pub directional_exponent: f32,
    pub update_height_fog: bool,
}

/// ENVS v6 track 14: 36-byte key with four scalar weights, two degree angles,
/// and interpolation weight.
#[derive(Clone, Copy, Debug)]
pub struct Track14 {
    pub seconds: f32,
    /// Raw floats at `+0x04..+0x14` (client defaults `[1.0; 4]`).
    pub raw_04: [f32; 4],
    /// Angle in degrees at `+0x14` (client converts `(deg - 180) * pi / 180`).
    pub angle_a_degrees: f32,
    /// Angle in degrees at `+0x18` (client converts `deg * pi / 180`).
    pub angle_b_degrees: f32,
    /// Interpolation weight / enable at `+0x1c` (`> 0.0` enables angle blending).
    pub weight: f32,
    /// Raw float at `+0x20` (client default `0.0`).
    pub raw_20: f32,
}

fn range(bytes: &[u8], at: usize, size: usize) -> Result<&[u8], Error> {
    let end = at.checked_add(size).ok_or(Error::Range)?;
    bytes.get(at..end).ok_or(Error::Range)
}

fn word(bytes: &[u8], at: usize) -> Result<u32, Error> {
    Ok(u32::from_le_bytes(range(bytes, at, 4)?.try_into().unwrap()))
}

fn float(bytes: &[u8], at: usize) -> Result<f32, Error> {
    let f = f32::from_bits(word(bytes, at)?);
    if f.is_finite() {
        Ok(f)
    } else {
        Err(Error::NonFinite)
    }
}

fn table(bytes: &[u8], start: usize, count: usize, stride: usize) -> Result<(), Error> {
    range(bytes, start, count.checked_mul(stride).ok_or(Error::Range)?)?;
    Ok(())
}

fn color(bytes: &[u8], base: usize, offset: u32) -> Result<ColorIntensity, Error> {
    let raw = range(bytes, relative(base, offset)?, 8)?;
    Ok(ColorIntensity {
        rgba: raw[..4].try_into().unwrap(),
        intensity: float(raw, 4)?,
    })
}

fn relative(base: usize, bits: u32) -> Result<usize, Error> {
    base.checked_add_signed(bits as i32 as isize)
        .ok_or(Error::Range)
}

fn cstr(bytes: &[u8], at: usize) -> Result<&[u8], Error> {
    let remaining = bytes.get(at..).ok_or(Error::Range)?;
    let end = remaining
        .iter()
        .take(MAX_STRING_BYTES)
        .position(|&b| b == 0)
        .ok_or(Error::Range)?;
    Ok(&remaining[..end])
}

impl<'a> Envb<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, Error> {
        if !bytes.starts_with(b"ENVB")
            || bytes.len() > MAX_FILE
            || word(bytes, 4)? as usize != bytes.len()
        {
            return Err(Error::Header);
        }
        let count = word(bytes, 8)? as usize;
        table(bytes, 12, count, 24)?;
        Ok(Self { bytes, count })
    }

    pub fn environment_count(&self) -> usize {
        self.count
    }

    /// Environment headers are followed by section data addressed relative to
    /// the header's offset field. Values are checked when traversed.
    pub fn sections(
        &self,
        environment: usize,
    ) -> Result<impl ExactSizeIterator<Item = Result<Section<'a>, Error>>, Error> {
        if environment >= self.count {
            return Err(Error::Range);
        }
        let bytes = self.bytes;
        let at = 12 + environment * 24;
        if range(bytes, at, 4)? != b"ENVS"
            || word(bytes, at + 4)? != 24
            || word(bytes, at + 8)? != 6
        {
            return Err(Error::Header);
        }
        let start = relative(at + 8, word(bytes, at + 12)?)?;
        let count = word(bytes, at + 16)? as usize;
        table(bytes, start, count, 16)?;
        Ok((0..count).map(move |index| {
            let at = start + 16 * index;
            let tracks = relative(at, word(bytes, at)?)?;
            let count = word(bytes, at + 4)? as usize;
            let footer = relative(at, word(bytes, at + 12)?)?;
            table(bytes, tracks, count, 12)?;
            range(bytes, footer, 20)?;
            Ok(Section {
                bytes,
                tracks,
                count,
                owner_id: word(bytes, at + 8)?,
                cycle_seconds: float(bytes, footer)?,
                parameter: word(bytes, footer + 4)?,
                weight: float(bytes, footer + 8)?,
            })
        }))
    }
}

impl<'a> Section<'a> {
    pub fn tracks(&self) -> impl ExactSizeIterator<Item = Result<Track<'a>, Error>> + '_ {
        (0..self.count).map(|index| {
            let at = self.tracks + index * 12;
            let offsets = relative(at, word(self.bytes, at)?)?;
            let count = word(self.bytes, at + 4)? as usize;
            table(self.bytes, offsets, count, 4)?;
            Ok(Track {
                bytes: self.bytes,
                offsets,
                count,
                id: word(self.bytes, at + 8)?,
            })
        })
    }
}

impl<'a> Track<'a> {
    pub fn key_count(&self) -> usize {
        self.count
    }

    pub fn key_offset(&self, index: usize) -> Result<usize, Error> {
        if index >= self.count {
            return Err(Error::Range);
        }
        let at = relative(self.offsets, word(self.bytes, self.offsets + index * 4)?)?;
        range(self.bytes, at, 4)?;
        Ok(at)
    }

    pub fn global_lighting(&self, index: usize) -> Result<GlobalLighting, Error> {
        if self.id != TRACK_GLOBAL_LIGHTING {
            return Err(Error::TrackType);
        }
        let at = self.key_offset(index)?;
        let b = range(self.bytes, at, 32)?;
        // These are offsets from the key start. The 007V marker and
        // extension at +44/+48 precede the referenced colors in the sample.
        let base = at;
        Ok(GlobalLighting {
            seconds: float(b, 0)?,
            ambient_scale: float(b, 8)?,
            ambient_saturation: float(b, 12)?,
            ambient_attenuation: float(b, 16)?,
            extra_ambient_weight: float(b, 28)?,
            sunlight: color(self.bytes, base, word(b, 4)?)?,
            extra_ambient: color(self.bytes, base, word(b, 20)?)?,
            moonlight: color(self.bytes, base, word(b, 24)?)?,
        })
    }

    /// Read trailing fields `+0x20..+0x2c` and optional `007V` `+0x30` of track 0.
    pub fn global_lighting_extension(
        &self,
        index: usize,
    ) -> Result<GlobalLightingExtension, Error> {
        if self.id != TRACK_GLOBAL_LIGHTING {
            return Err(Error::TrackType);
        }
        let at = self.key_offset(index)?;
        let b = range(self.bytes, at, 44)?;
        let v007_30 = if self.bytes.get(at + 44..at + 48) == Some(b"007V") {
            Some(float(self.bytes, at + 48)?)
        } else {
            None
        };
        Ok(GlobalLightingExtension {
            seconds: float(b, 0)?,
            raw_20: float(b, 32)?,
            raw_24: float(b, 36)?,
            raw_28: float(b, 40)?,
            v007_30,
        })
    }

    pub fn auxiliary_lighting(&self, index: usize) -> Result<AuxiliaryLighting, Error> {
        if self.id != TRACK_AUXILIARY_LIGHTING {
            return Err(Error::TrackType);
        }
        let at = self.key_offset(index)?;
        let b = range(self.bytes, at, 32)?;
        Ok(AuxiliaryLighting {
            seconds: float(b, 0)?,
            lights: [
                color(self.bytes, at, word(b, 4)?)?,
                color(self.bytes, at, word(b, 8)?)?,
                color(self.bytes, at, word(b, 12)?)?,
            ],
            elevation_degrees: [float(b, 16)?, float(b, 20)?, float(b, 24)?],
            azimuth_degrees: float(b, 28)?,
        })
    }

    pub fn cloud(&self, index: usize) -> Result<Cloud, Error> {
        if self.id != TRACK_CLOUD {
            return Err(Error::TrackType);
        }
        let at = self.key_offset(index)?;
        let b = range(self.bytes, at, 28)?;
        Ok(Cloud {
            seconds: float(b, 0)?,
            primary: word(b, 4)?,
            secondary: word(b, 8)?,
            primary_intensity: float(b, 12)?,
            secondary_intensity: float(b, 16)?,
            diffuse: color(self.bytes, at, word(b, 20)?)?,
            ambient: color(self.bytes, at, word(b, 24)?)?,
        })
    }

    pub fn rain(&self, index: usize) -> Result<WeatherParticle, Error> {
        if self.id != TRACK_RAIN {
            return Err(Error::TrackType);
        }
        self.weather_particle(index)
    }

    pub fn snow(&self, index: usize) -> Result<WeatherParticle, Error> {
        if self.id != TRACK_SNOW {
            return Err(Error::TrackType);
        }
        self.weather_particle(index)
    }

    pub fn dust(&self, index: usize) -> Result<WeatherParticle, Error> {
        if self.id != TRACK_DUST {
            return Err(Error::TrackType);
        }
        self.weather_particle(index)
    }

    /// Read any of tracks 3 (rain), 4 (snow), or 5 (dust), which share one key layout.
    pub fn weather_particle(&self, index: usize) -> Result<WeatherParticle, Error> {
        if !matches!(self.id, TRACK_RAIN | TRACK_SNOW | TRACK_DUST) {
            return Err(Error::TrackType);
        }
        let at = self.key_offset(index)?;
        let b = range(self.bytes, at, 40)?;
        Ok(WeatherParticle {
            seconds: float(b, 0)?,
            density: float(b, 4)?,
            speed: float(b, 8)?,
            size: float(b, 12)?,
            raw_10: float(b, 16)?,
            raw_14: float(b, 20)?,
            raw_18: float(b, 24)?,
            raw_1c: float(b, 28)?,
            color: color(self.bytes, at, word(b, 32)?)?,
            texture_index: word(b, 36)?,
        })
    }

    pub fn wind(&self, index: usize) -> Result<Wind, Error> {
        if self.id != TRACK_WIND {
            return Err(Error::TrackType);
        }
        let at = self.key_offset(index)?;
        let b = range(self.bytes, at, 16)?;
        let v007 = if self.bytes.get(at + 16..at + 20) == Some(b"007V") {
            let ext = range(self.bytes, at + 20, 24)?;
            Some(WindV007 {
                secondary_angle_degrees: float(ext, 0)?,
                raw_18: float(ext, 4)?,
                raw_1c: float(ext, 8)?,
                raw_20: float(ext, 12)?,
                raw_24: float(ext, 16)?,
                raw_28: float(ext, 20)?,
            })
        } else {
            None
        };
        Ok(Wind {
            seconds: float(b, 0)?,
            angle_degrees: float(b, 4)?,
            raw_08: word(b, 8)?,
            speed: float(b, 12)?,
            v007,
        })
    }

    pub fn track7(&self, index: usize) -> Result<Track7, Error> {
        if self.id != TRACK_7 {
            return Err(Error::TrackType);
        }
        let at = self.key_offset(index)?;
        let b = range(self.bytes, at, 24)?;
        Ok(Track7 {
            seconds: float(b, 0)?,
            raw_04: word(b, 4)?,
            primary_color: color(self.bytes, at, word(b, 8)?)?,
            secondary_color: color(self.bytes, at, word(b, 12)?)?,
            raw_10: float(b, 16)?,
            raw_14: float(b, 20)?,
        })
    }

    pub fn glare(&self, index: usize) -> Result<Glare, Error> {
        if self.id != TRACK_GLARE {
            return Err(Error::TrackType);
        }
        let b = range(self.bytes, self.key_offset(index)?, 20)?;
        Ok(Glare {
            seconds: float(b, 0)?,
            raw_04: word(b, 4)?,
            raw_08: float(b, 8)?,
            raw_0c: float(b, 12)?,
            raw_10: float(b, 16)?,
        })
    }

    pub fn tone_mapping(&self, index: usize) -> Result<ToneMapping, Error> {
        if self.id != TRACK_TONE_MAPPING {
            return Err(Error::TrackType);
        }
        let b = range(self.bytes, self.key_offset(index)?, 28)?;
        Ok(ToneMapping {
            seconds: float(b, 0)?,
            adaptation_rate: float(b, 4)?,
            adapted_luminance_wxy: [float(b, 8)?, float(b, 12)?, float(b, 16)?],
            tone_map_yx: [float(b, 20)?, float(b, 24)?],
        })
    }

    pub fn color_grading(&self, index: usize) -> Result<ColorGrading, Error> {
        if self.id != TRACK_COLOR_GRADING {
            return Err(Error::TrackType);
        }
        let at = self.key_offset(index)?;
        let b = range(self.bytes, at, 52)?;
        let v007 = if self.bytes.get(at + 52..at + 56) == Some(b"007V") {
            let ext = range(self.bytes, at + 56, 20)?;
            Some(ColorGradingV007 {
                secondary_saturation: float(ext, 0)?,
                raw_3c: float(ext, 4)?,
                raw_40: float(ext, 8)?,
                secondary_color_filter_intensity: float(ext, 12)?,
                secondary_color_filter: color(self.bytes, at, word(ext, 16)?)?,
            })
        } else {
            None
        };
        Ok(ColorGrading {
            seconds: float(b, 0)?,
            hue_degrees: float(b, 4)?,
            saturation: float(b, 8)?,
            brightness: float(b, 12)?,
            contrast: float(b, 16)?,
            color_filter: color(self.bytes, at, word(b, 20)?)?,
            color_filter_intensity: float(b, 24)?,
            sepia: float(b, 28)?,
            monochrome: float(b, 32)?,
            invert: float(b, 36)?,
            raw_28: float(b, 40)?,
            raw_2c: float(b, 44)?,
            mode: b[48],
            v007,
        })
    }

    pub fn weather_vfx(&self, index: usize) -> Result<WeatherVfx<'a>, Error> {
        if self.id != TRACK_WEATHER_VFX {
            return Err(Error::TrackType);
        }
        let at = self.key_offset(index)?;
        let b = range(self.bytes, at, 48)?;
        let string_table = relative(at, word(b, 4)?)?;
        let effect_count = word(b, 8)? as usize;
        table(self.bytes, string_table, effect_count, 4)?;
        Ok(WeatherVfx {
            bytes: self.bytes,
            string_table,
            effect_count,
            seconds: float(b, 0)?,
            effect_colors: [
                color(self.bytes, at, word(b, 12)?)?,
                color(self.bytes, at, word(b, 16)?)?,
            ],
            flag_14: b[20],
            raw_18: float(b, 24)?,
            raw_color_1c: color(self.bytes, at, word(b, 28)?)?,
            raw_color_20: color(self.bytes, at, word(b, 32)?)?,
            raw_24: float(b, 36)?,
            raw_28: float(b, 40)?,
            raw_2c: float(b, 44)?,
        })
    }

    pub fn starfield(&self, index: usize) -> Result<Starfield, Error> {
        if self.id != TRACK_STARFIELD {
            return Err(Error::TrackType);
        }
        let b = range(self.bytes, self.key_offset(index)?, 16)?;
        Ok(Starfield {
            seconds: float(b, 0)?,
            layer_intensity: [float(b, 4)?, float(b, 8)?, float(b, 12)?],
        })
    }

    /// Read trailing moon/celestial fields `+0x10..+0x20` of track 12.
    pub fn starfield_moon(&self, index: usize) -> Result<StarfieldMoon, Error> {
        if self.id != TRACK_STARFIELD {
            return Err(Error::TrackType);
        }
        let at = self.key_offset(index)?;
        let b = range(self.bytes, at, 32)?;
        Ok(StarfieldMoon {
            seconds: float(b, 0)?,
            raw_10: float(b, 16)?,
            color: color(self.bytes, at, word(b, 20)?)?,
            raw_18: float(b, 24)?,
            raw_1c: float(b, 28)?,
        })
    }

    /// Read the distance ramp and 007V height-fog extension of track 13.
    pub fn height_fog(&self, index: usize) -> Result<HeightFog, Error> {
        if self.id != TRACK_HEIGHT_FOG {
            return Err(Error::TrackType);
        }
        let at = self.key_offset(index)?;
        let b = range(self.bytes, at, 88)?;
        if &b[32..36] != b"007V" {
            return Err(Error::Header);
        }
        Ok(HeightFog {
            seconds: float(b, 0)?,
            color: color(self.bytes, at, word(b, 4)?)?,
            distance_start: float(b, 8)?,
            distance_slope_per_km: float(b, 12)?,
            second_distance_start: float(b, 16)?,
            density: float(b, 36)?,
            height: float(b, 40)?,
            height_falloff: float(b, 44)?,
            start_distance: float(b, 48)?,
            second_density: float(b, 56)?,
            second_height_delta: float(b, 60)?,
            second_height_falloff: float(b, 64)?,
            directional_start_distance: float(b, 68)?,
            directional_intensity: float(b, 72)?,
            directional_exponent: float(b, 76)?,
            directional_color: color(self.bytes, at, word(b, 80)?)?,
            update_height_fog: word(b, 84)? != 0,
        })
    }

    pub fn track14(&self, index: usize) -> Result<Track14, Error> {
        if self.id != TRACK_14 {
            return Err(Error::TrackType);
        }
        let b = range(self.bytes, self.key_offset(index)?, 36)?;
        Ok(Track14 {
            seconds: float(b, 0)?,
            raw_04: [float(b, 4)?, float(b, 8)?, float(b, 12)?, float(b, 16)?],
            angle_a_degrees: float(b, 20)?,
            angle_b_degrees: float(b, 24)?,
            weight: float(b, 28)?,
            raw_20: float(b, 32)?,
        })
    }
}

/// Bracket day time in a nondecreasing track without changing key order.
/// A track can begin after midnight; the last and first keys then bracket
/// midnight across the cycle boundary. Returned weight is linear only;
/// callers decide which fields interpolate and which are discrete.
pub fn periodic_key_span(times: &[f32], cycle: f32, seconds: f32) -> Option<(usize, usize, f32)> {
    if !cycle.is_finite()
        || cycle <= 0.
        || !seconds.is_finite()
        || times.is_empty()
        || times.iter().any(|&t| !(0.0..=cycle).contains(&t))
        || times.windows(2).any(|t| t[0] > t[1])
    {
        return None;
    }
    if times.len() == 1 {
        return Some((0, 0, 0.));
    }
    let t = f64::from(seconds).rem_euclid(f64::from(cycle));
    let n = times.partition_point(|&time| f64::from(time) <= t);
    let lo = if n == 0 { times.len() - 1 } else { n - 1 };
    let hi = n % times.len();
    let a = f64::from(times[lo]) - if n == 0 { f64::from(cycle) } else { 0. };
    let b = f64::from(times[hi])
        + if n == times.len() {
            f64::from(cycle)
        } else {
            0.
        };
    Some((
        lo,
        hi,
        if b > a {
            ((t - a) / (b - a)) as f32
        } else {
            0.
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(bytes: &mut [u8], at: usize, v: u32) {
        bytes[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0_u8; 184];
        bytes[..4].copy_from_slice(b"ENVB");
        bytes[12..16].copy_from_slice(b"ENVS");
        for (at, val) in [
            (4, 184),
            (8, 1),
            (16, 24),
            (20, 6),
            (24, 16),
            (28, 1),
            (36, 16),
            (40, 2),
            (44, 7),
            (48, 128), // section / footer
            (52, 24),
            (56, 1),
            (60, 0),
            (64, 16),
            (68, 1),
            (72, 900), // tracks
            (76, 8),
            (80, 82), // offsets relative to each key directory
            (84, 43_200_f32.to_bits()),
            (88, 52),
            (92, 0.8_f32.to_bits()),
            (104, 60),
            (108, 68),
            (140, 1_f32.to_bits()),
            (148, 2_f32.to_bits()),
            (156, 3_f32.to_bits()),
        ] {
            put(&mut bytes, at, val);
        }
        bytes[128..132].copy_from_slice(b"007V");
        bytes[136..140].copy_from_slice(&[10, 20, 30, 255]);
        bytes.resize(188, 0); // footer extends to byte 184, unknown record at 162.
        put(&mut bytes, 4, 188);
        put(&mut bytes, 164, 86_400_f32.to_bits());
        put(&mut bytes, 168, 45);
        put(&mut bytes, 172, 1_f32.to_bits());
        bytes
    }

    #[test]
    fn follows_distinct_offset_bases_without_treating_unknown_tracks_as_lighting() {
        let data = fixture();
        let env = Envb::parse(&data).unwrap();
        let section = env.sections(0).unwrap().next().unwrap().unwrap();
        assert_eq!((section.owner_id, section.parameter), (7, 45));
        let mut tracks = section.tracks();
        let lighting = tracks.next().unwrap().unwrap().global_lighting(0).unwrap();
        assert_eq!(lighting.seconds, 43_200.);
        assert_eq!(lighting.sunlight.rgba, [10, 20, 30, 255]);
        assert_eq!(lighting.extra_ambient.intensity, 2.);
        assert_eq!(lighting.moonlight.intensity, 3.);
        let unknown = tracks.next().unwrap().unwrap();
        assert_eq!((unknown.id, unknown.key_offset(0)), (900, Ok(162)));
        assert!(matches!(unknown.global_lighting(0), Err(Error::TrackType)));
    }

    #[test]
    fn fog_keeps_distance_and_height_fields_distinct() {
        let mut bytes = fixture();
        bytes.resize(216, 0);
        put(&mut bytes, 4, 216);
        put(&mut bytes, 40, 1);
        put(&mut bytes, 48, 156);
        put(&mut bytes, 60, 13);
        put(&mut bytes, 192, 86_400_f32.to_bits());
        put(&mut bytes, 196, 45);
        put(&mut bytes, 200, 1_f32.to_bits());
        let at = 84;
        bytes[at..at + 104].fill(0);
        bytes[at + 32..at + 36].copy_from_slice(b"007V");
        put(&mut bytes, at + 4, 88);
        put(&mut bytes, at + 80, 96);
        put(&mut bytes, at + 84, 1);
        bytes[at + 91] = 229;
        for (offset, value) in [
            (8, 30_f32),
            (12, 2.),
            (16, 1000.),
            (36, 0.),
            (40, -0.25),
            (48, 10.),
            (56, 0.75),
        ] {
            put(&mut bytes, at + offset, value.to_bits());
        }
        fn read(bytes: &[u8]) -> Result<HeightFog, Error> {
            let section = Envb::parse(bytes)?.sections(0)?.next().unwrap()?;
            section.tracks().next().unwrap()?.height_fog(0)
        }
        let fog = read(&bytes).unwrap();
        assert!(fog.update_height_fog);
        assert_eq!(fog.color.rgba[3], 229);
        assert_eq!(fog.distance_start, 30.);
        assert_eq!(fog.distance_slope_per_km, 2.);
        assert_eq!(fog.second_distance_start, 1000.);
        assert_eq!((fog.height, fog.start_distance), (-0.25, 10.));
        assert_eq!((fog.density, fog.second_density), (0., 0.75));
        for offset in [8, 12, 16] {
            let mut bad = bytes.clone();
            put(&mut bad, at + offset, f32::NAN.to_bits());
            assert!(matches!(read(&bad), Err(Error::NonFinite)));
        }
        bytes[at + 32] = 0;
        assert!(matches!(read(&bytes), Err(Error::Header)));
    }

    #[test]
    fn reads_star_layer_intensities_without_consuming_the_moon_record() {
        let mut data = fixture();
        put(&mut data, 60, 12);
        for (offset, value) in [(88, 2.5_f32), (92, 5.0_f32), (96, 1.3_f32)] {
            put(&mut data, offset, value.to_bits());
        }
        let env = Envb::parse(&data).unwrap();
        let section = env.sections(0).unwrap().next().unwrap().unwrap();
        let track = section.tracks().next().unwrap().unwrap();
        let stars = track.starfield(0).unwrap();
        assert_eq!(stars.seconds, 43_200.);
        assert_eq!(stars.layer_intensity, [2.5, 5., 1.3]);
        assert!(matches!(track.global_lighting(0), Err(Error::TrackType)));
    }

    #[test]
    fn rejects_truncated_files_and_out_of_range_keys() {
        let mut data = fixture();
        assert!(matches!(Envb::parse(&data[..160]), Err(Error::Header)));
        put(&mut data, 76, u32::MAX >> 1);
        let env = Envb::parse(&data).unwrap();
        let section = env.sections(0).unwrap().next().unwrap().unwrap();
        let track = section.tracks().next().unwrap().unwrap();
        assert_eq!(track.key_offset(0), Err(Error::Range));
    }

    #[test]
    fn brackets_keys_across_midnight_and_skips_earlier_duplicate_on_exact_time() {
        assert_eq!(periodic_key_span(&[10., 20.], 30., 0.), Some((1, 0, 0.5)));
        assert_eq!(
            periodic_key_span(&[10., 10., 20.], 30., 10.),
            Some((1, 2, 0.))
        );
        assert_eq!(periodic_key_span(&[20., 10.], 30., 0.), None);
    }

    fn single_track_envb(track_id: u32, payload: &[u8]) -> Vec<u8> {
        // Layout:
        //   0..12: ENVB header (size, env_count=1)
        //  12..36: ENVS header (magic, 24, version=6, sec_off=16 -> 36, sec_count=1, pad)
        //  36..52: Section header (tracks_off=16 -> 52, track_count=1, owner_id=7, footer_off)
        //  52..64: Track entry (offsets_off=12 -> 64, key_count=1, id=track_id)
        //  64..68: Key offset table (off=4 -> 68)
        //  68..68+payload.len(): key payload
        //  footer (20 bytes) immediately after payload
        let footer_at = 68 + payload.len();
        let total = footer_at + 20;
        let mut bytes = vec![0_u8; total];
        bytes[..4].copy_from_slice(b"ENVB");
        bytes[12..16].copy_from_slice(b"ENVS");
        for (at, val) in [
            (4, total as u32),
            (8, 1),
            (16, 24),
            (20, 6),
            (24, 16),
            (28, 1),
            (36, 16),
            (40, 1),
            (44, 7),
            (48, (footer_at - 36) as u32),
            (52, 12),
            (56, 1),
            (60, track_id),
            (64, 4),
            (footer_at, 86_400_f32.to_bits()),
            (footer_at + 4, 45),
            (footer_at + 8, 1_f32.to_bits()),
        ] {
            put(&mut bytes, at, val);
        }
        bytes[68..68 + payload.len()].copy_from_slice(payload);
        bytes
    }

    fn put_color(buf: &mut [u8], at: usize, rgba: [u8; 4], intensity: f32) {
        buf[at..at + 4].copy_from_slice(&rgba);
        put(buf, at + 4, intensity.to_bits());
    }

    #[test]
    fn reads_global_lighting_extension_with_and_without_007v() {
        let mut payload = vec![0_u8; 52];
        put(&mut payload, 0, 21_600_f32.to_bits());
        put(&mut payload, 32, 0.25_f32.to_bits());
        put(&mut payload, 36, 0.5_f32.to_bits());
        put(&mut payload, 40, 0.75_f32.to_bits());
        payload[44..48].copy_from_slice(b"007V");
        put(&mut payload, 48, 1.5_f32.to_bits());

        let data = single_track_envb(TRACK_GLOBAL_LIGHTING, &payload);
        let env = Envb::parse(&data).unwrap();
        let tr = env
            .sections(0)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .tracks()
            .next()
            .unwrap()
            .unwrap();
        let ext = tr.global_lighting_extension(0).unwrap();
        assert_eq!(ext.seconds, 21_600.0);
        assert_eq!((ext.raw_20, ext.raw_24, ext.raw_28), (0.25, 0.5, 0.75));
        assert_eq!(ext.v007_30, Some(1.5));

        let legacy = single_track_envb(TRACK_GLOBAL_LIGHTING, &payload[..44]);
        let tr_legacy = Envb::parse(&legacy)
            .unwrap()
            .sections(0)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .tracks()
            .next()
            .unwrap()
            .unwrap();
        assert_eq!(
            tr_legacy.global_lighting_extension(0).unwrap().v007_30,
            None
        );
    }

    #[test]
    fn reads_auxiliary_lighting_track_1() {
        let mut payload = vec![0_u8; 56];
        put(&mut payload, 0, 43_200_f32.to_bits());
        put(&mut payload, 4, 32);
        put(&mut payload, 8, 40);
        put(&mut payload, 12, 48);
        put(&mut payload, 16, 45_f32.to_bits());
        put(&mut payload, 20, (-30_f32).to_bits());
        put(&mut payload, 24, 80_f32.to_bits());
        put(&mut payload, 28, 180_f32.to_bits());
        put_color(&mut payload, 32, [10, 20, 30, 255], 1.0);
        put_color(&mut payload, 40, [40, 50, 60, 255], 1.5);
        put_color(&mut payload, 48, [70, 80, 90, 255], 2.0);

        let data = single_track_envb(TRACK_AUXILIARY_LIGHTING, &payload);
        let tr = Envb::parse(&data)
            .unwrap()
            .sections(0)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .tracks()
            .next()
            .unwrap()
            .unwrap();
        let aux = tr.auxiliary_lighting(0).unwrap();
        assert_eq!(aux.seconds, 43_200.0);
        assert_eq!(aux.elevation_degrees, [45.0, -30.0, 80.0]);
        assert_eq!(aux.azimuth_degrees, 180.0);
        assert_eq!(aux.lights[0].rgba, [10, 20, 30, 255]);
        assert_eq!(aux.lights[1].intensity, 1.5);
        assert_eq!(aux.lights[2].rgba, [70, 80, 90, 255]);
        assert_eq!(tr.rain(0).unwrap_err(), Error::TrackType);
    }

    #[test]
    fn reads_rain_snow_and_dust_particles() {
        let mut payload = vec![0_u8; 48];
        put(&mut payload, 0, 43_200_f32.to_bits());
        put(&mut payload, 4, 0.6_f32.to_bits());
        put(&mut payload, 8, 10.0_f32.to_bits());
        put(&mut payload, 12, 0.75_f32.to_bits());
        put(&mut payload, 16, 0.1_f32.to_bits());
        put(&mut payload, 20, 0.4_f32.to_bits());
        put(&mut payload, 24, 0.0_f32.to_bits());
        put(&mut payload, 28, 0.25_f32.to_bits());
        put(&mut payload, 32, 40);
        put(&mut payload, 36, 3);
        put_color(&mut payload, 40, [153, 206, 255, 127], 1.0);

        for tid in [TRACK_RAIN, TRACK_SNOW, TRACK_DUST] {
            let data = single_track_envb(tid, &payload);
            let tr = Envb::parse(&data)
                .unwrap()
                .sections(0)
                .unwrap()
                .next()
                .unwrap()
                .unwrap()
                .tracks()
                .next()
                .unwrap()
                .unwrap();
            let p = match tid {
                TRACK_RAIN => tr.rain(0).unwrap(),
                TRACK_SNOW => tr.snow(0).unwrap(),
                TRACK_DUST => tr.dust(0).unwrap(),
                _ => unreachable!(),
            };
            assert_eq!((p.density, p.speed, p.size), (0.6, 10.0, 0.75));
            assert_eq!(
                (p.raw_10, p.raw_14, p.raw_18, p.raw_1c),
                (0.1, 0.4, 0.0, 0.25)
            );
            assert_eq!(p.color.rgba, [153, 206, 255, 127]);
            assert_eq!(p.texture_index, 3);
            assert_eq!(tr.weather_particle(0).unwrap().density, 0.6);
        }

        let rain = single_track_envb(TRACK_RAIN, &payload);
        let tr = Envb::parse(&rain)
            .unwrap()
            .sections(0)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .tracks()
            .next()
            .unwrap()
            .unwrap();
        assert_eq!(tr.snow(0).unwrap_err(), Error::TrackType);
        assert_eq!(tr.dust(0).unwrap_err(), Error::TrackType);
    }

    #[test]
    fn reads_wind_with_and_without_007v() {
        let mut payload = vec![0_u8; 44];
        put(&mut payload, 0, 43_200_f32.to_bits());
        put(&mut payload, 4, 90.0_f32.to_bits());
        put(&mut payload, 8, 45.0_f32.to_bits());
        put(&mut payload, 12, 15.0_f32.to_bits());
        payload[16..20].copy_from_slice(b"007V");
        put(&mut payload, 20, 30.0_f32.to_bits());
        put(&mut payload, 24, 512.0_f32.to_bits());
        put(&mut payload, 28, 3.0_f32.to_bits());
        put(&mut payload, 32, 128.0_f32.to_bits());
        put(&mut payload, 36, 5.0_f32.to_bits());
        put(&mut payload, 40, 0.0_f32.to_bits());

        let data = single_track_envb(TRACK_WIND, &payload);
        let tr = Envb::parse(&data)
            .unwrap()
            .sections(0)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .tracks()
            .next()
            .unwrap()
            .unwrap();
        let w = tr.wind(0).unwrap();
        assert_eq!(w.angle_degrees, 90.0);
        assert_eq!(w.raw_08, 45.0_f32.to_bits());
        assert_eq!(w.speed, 15.0);
        let ext = w.v007.unwrap();
        assert_eq!(ext.secondary_angle_degrees, 30.0);
        assert_eq!(
            (ext.raw_18, ext.raw_1c, ext.raw_20, ext.raw_24, ext.raw_28),
            (512.0, 3.0, 128.0, 5.0, 0.0)
        );

        let legacy = single_track_envb(TRACK_WIND, &payload[..16]);
        let tr_legacy = Envb::parse(&legacy)
            .unwrap()
            .sections(0)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .tracks()
            .next()
            .unwrap()
            .unwrap();
        let w_legacy = tr_legacy.wind(0).unwrap();
        assert_eq!(w_legacy.speed, 15.0);
        assert!(w_legacy.v007.is_none());
    }

    #[test]
    fn reads_track7_glare_and_track14() {
        let mut p7 = vec![0_u8; 40];
        put(&mut p7, 0, 10_800_f32.to_bits());
        put(&mut p7, 4, 0);
        put(&mut p7, 8, 24);
        put(&mut p7, 12, 32);
        put(&mut p7, 16, 0.2_f32.to_bits());
        put(&mut p7, 20, 1.0_f32.to_bits());
        put_color(&mut p7, 24, [10, 16, 25, 255], 1.0);
        put_color(&mut p7, 32, [5, 8, 12, 255], 1.0);
        let t7 = Envb::parse(&single_track_envb(TRACK_7, &p7))
            .unwrap()
            .sections(0)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .tracks()
            .next()
            .unwrap()
            .unwrap()
            .track7(0)
            .unwrap();
        assert_eq!(t7.primary_color.rgba, [10, 16, 25, 255]);
        assert_eq!(t7.secondary_color.rgba, [5, 8, 12, 255]);
        assert_eq!((t7.raw_10, t7.raw_14), (0.2, 1.0));

        let mut p8 = vec![0_u8; 20];
        put(&mut p8, 0, 10_800_f32.to_bits());
        put(&mut p8, 4, 0.3_f32.to_bits());
        put(&mut p8, 8, 0.25_f32.to_bits());
        put(&mut p8, 12, 0.08_f32.to_bits());
        put(&mut p8, 16, 0.2_f32.to_bits());
        let g = Envb::parse(&single_track_envb(TRACK_GLARE, &p8))
            .unwrap()
            .sections(0)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .tracks()
            .next()
            .unwrap()
            .unwrap()
            .glare(0)
            .unwrap();
        assert_eq!(g.raw_04, 0.3_f32.to_bits());
        assert_eq!((g.raw_08, g.raw_0c, g.raw_10), (0.25, 0.08, 0.2));

        let mut p14 = vec![0_u8; 36];
        put(&mut p14, 0, 0_f32.to_bits());
        for (i, v) in [1.0_f32, 0.9, 0.8, 0.7, 135.0, 25.0, 1.0, 0.5]
            .into_iter()
            .enumerate()
        {
            put(&mut p14, 4 + i * 4, v.to_bits());
        }
        let t14 = Envb::parse(&single_track_envb(TRACK_14, &p14))
            .unwrap()
            .sections(0)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .tracks()
            .next()
            .unwrap()
            .unwrap()
            .track14(0)
            .unwrap();
        assert_eq!(t14.raw_04, [1.0, 0.9, 0.8, 0.7]);
        assert_eq!(
            (
                t14.angle_a_degrees,
                t14.angle_b_degrees,
                t14.weight,
                t14.raw_20
            ),
            (135.0, 25.0, 1.0, 0.5)
        );
    }

    #[test]
    fn reads_color_grading_with_and_without_007v() {
        let mut payload = vec![0_u8; 92];
        put(&mut payload, 0, 10_800_f32.to_bits());
        put(&mut payload, 4, 15.0_f32.to_bits());
        put(&mut payload, 8, (-0.3_f32).to_bits());
        put(&mut payload, 12, 0.03_f32.to_bits());
        put(&mut payload, 16, 0.05_f32.to_bits());
        put(&mut payload, 20, 76);
        put(&mut payload, 24, 0.25_f32.to_bits());
        put(&mut payload, 28, 0.1_f32.to_bits());
        put(&mut payload, 32, 0.2_f32.to_bits());
        put(&mut payload, 36, 0.0_f32.to_bits());
        put(&mut payload, 40, 0.4_f32.to_bits());
        put(&mut payload, 44, 1.0_f32.to_bits());
        payload[48] = 1;
        payload[52..56].copy_from_slice(b"007V");
        put(&mut payload, 56, (-0.15_f32).to_bits());
        put(&mut payload, 60, 0.5_f32.to_bits());
        put(&mut payload, 64, 0.6_f32.to_bits());
        put(&mut payload, 68, 0.35_f32.to_bits());
        put(&mut payload, 72, 84);
        put_color(&mut payload, 76, [12, 34, 56, 255], 1.0);
        put_color(&mut payload, 84, [78, 90, 100, 255], 1.0);

        let data = single_track_envb(TRACK_COLOR_GRADING, &payload);
        let tr = Envb::parse(&data)
            .unwrap()
            .sections(0)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .tracks()
            .next()
            .unwrap()
            .unwrap();
        let cg = tr.color_grading(0).unwrap();
        assert_eq!(
            (cg.hue_degrees, cg.saturation, cg.brightness, cg.contrast),
            (15.0, -0.3, 0.03, 0.05)
        );
        assert_eq!(cg.color_filter.rgba, [12, 34, 56, 255]);
        assert_eq!(
            (
                cg.color_filter_intensity,
                cg.sepia,
                cg.monochrome,
                cg.invert
            ),
            (0.25, 0.1, 0.2, 0.0)
        );
        assert_eq!((cg.raw_28, cg.raw_2c, cg.mode), (0.4, 1.0, 1));
        let ext = cg.v007.unwrap();
        assert_eq!(ext.secondary_saturation, -0.15);
        assert_eq!((ext.raw_3c, ext.raw_40), (0.5, 0.6));
        assert_eq!(ext.secondary_color_filter_intensity, 0.35);
        assert_eq!(ext.secondary_color_filter.rgba, [78, 90, 100, 255]);

        // Legacy 52-byte prefix + 8-byte color record without 007V
        let mut legacy = vec![0_u8; 60];
        legacy[..52].copy_from_slice(&payload[..52]);
        put(&mut legacy, 20, 52);
        put_color(&mut legacy, 52, [12, 34, 56, 255], 1.0);
        let cg_legacy = Envb::parse(&single_track_envb(TRACK_COLOR_GRADING, &legacy))
            .unwrap()
            .sections(0)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .tracks()
            .next()
            .unwrap()
            .unwrap()
            .color_grading(0)
            .unwrap();
        assert!(cg_legacy.v007.is_none());
        assert_eq!(cg_legacy.color_filter.rgba, [12, 34, 56, 255]);
    }

    #[test]
    fn reads_weather_vfx_and_starfield_moon() {
        // Track 11: 48-byte prefix + 4 colors (32B at 48..80) + 2-entry string table (8B at 80..88) + strings
        let s0 = b"\0";
        let s1 = b"bgcommon/nature/vfx/eff/we_rain01n_o.avfx\0";
        let mut p11 = vec![0_u8; 88 + s0.len() + s1.len()];
        put(&mut p11, 0, 43_200_f32.to_bits());
        put(&mut p11, 4, 80); // string table offset from key start
        put(&mut p11, 8, 2); // effect_count
        put(&mut p11, 12, 48);
        put(&mut p11, 16, 56);
        p11[20] = 1;
        put(&mut p11, 24, 2.0_f32.to_bits());
        put(&mut p11, 28, 64);
        put(&mut p11, 32, 72);
        put(&mut p11, 36, 0.5_f32.to_bits());
        put(&mut p11, 40, 1.0_f32.to_bits());
        put(&mut p11, 44, 1.25_f32.to_bits());
        put_color(&mut p11, 48, [1, 2, 3, 255], 1.0);
        put_color(&mut p11, 56, [4, 5, 6, 255], 2.0);
        put_color(&mut p11, 64, [7, 8, 9, 128], 1.5);
        put_color(&mut p11, 72, [10, 11, 12, 255], 0.5);
        put(&mut p11, 80, 8); // relative to string table at 80 -> 88
        put(&mut p11, 84, (8 + s0.len()) as u32);
        p11[88..88 + s0.len()].copy_from_slice(s0);
        p11[88 + s0.len()..].copy_from_slice(s1);

        let data = single_track_envb(TRACK_WEATHER_VFX, &p11);
        let env = Envb::parse(&data).unwrap();
        let tr = env
            .sections(0)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .tracks()
            .next()
            .unwrap()
            .unwrap();
        let vfx = tr.weather_vfx(0).unwrap();
        assert_eq!(vfx.effect_count(), 2);
        let paths: Vec<_> = vfx.effect_paths().collect::<Result<_, _>>().unwrap();
        assert_eq!(paths, vec!["", "bgcommon/nature/vfx/eff/we_rain01n_o.avfx"]);
        assert_eq!(vfx.flag_14, 1);
        assert_eq!(
            (vfx.raw_18, vfx.raw_24, vfx.raw_28, vfx.raw_2c),
            (2.0, 0.5, 1.0, 1.25)
        );
        assert_eq!(vfx.effect_colors[1].intensity, 2.0);
        assert_eq!(vfx.raw_color_1c.rgba, [7, 8, 9, 128]);
        assert_eq!(vfx.effect_path(2), Err(Error::Range));

        // Track 12 moon extension
        let mut p12 = vec![0_u8; 40];
        put(&mut p12, 0, 0_f32.to_bits());
        put(&mut p12, 4, 2.0_f32.to_bits());
        put(&mut p12, 8, 3.0_f32.to_bits());
        put(&mut p12, 12, 4.0_f32.to_bits());
        put(&mut p12, 16, 0.75_f32.to_bits());
        put(&mut p12, 20, 32);
        put(&mut p12, 24, 1.5_f32.to_bits());
        put(&mut p12, 28, 2.5_f32.to_bits());
        put_color(&mut p12, 32, [240, 235, 220, 255], 1.25);

        let data12 = single_track_envb(TRACK_STARFIELD, &p12);
        let tr12 = Envb::parse(&data12)
            .unwrap()
            .sections(0)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .tracks()
            .next()
            .unwrap()
            .unwrap();
        let moon = tr12.starfield_moon(0).unwrap();
        assert_eq!((moon.raw_10, moon.raw_18, moon.raw_1c), (0.75, 1.5, 2.5));
        assert_eq!(moon.color.rgba, [240, 235, 220, 255]);
        assert_eq!(moon.color.intensity, 1.25);
    }
}
