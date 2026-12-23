//! Pure-data SHPK/MTRL semantic identifier tables and shader-package classification.
//!
//! Contains DXBC-verified material parameter CRC-32 IDs ([`constant`]), shader-key
//! category and value CRC-32 IDs ([`key`]), sampler/texture resource IDs and
//! logical roles ([`sampler`]), and string-based package classification
//! ([`ShaderFamily`]). No rendering backend, unit conversion, or shading
//! heuristic is attached to these definitions.

/// DXBC-verified material constant parameter CRC-32 IDs (used in MTRL constants
/// and SHPK material parameter tables).
pub mod constant {
    // -- Alpha, depth, and layer blending --
    pub const G_ALPHA_THRESHOLD: u32 = 0x29AC_0223;
    pub const G_SHADOW_ALPHA_THRESHOLD: u32 = 0xD925_FF32;
    pub const G_ALPHA_APERTURE: u32 = 0xD62B_F368;
    pub const G_ALPHA_OFFSET: u32 = 0xD07A_6A65;
    pub const G_VERTEX_ALPHA_TO_ONE: u32 = 0xAD94_E254;
    pub const G_ALPHA_MULTI_PARAM: u32 = 0x07ED_A444;
    pub const G_TRANSPARENCY: u32 = 0x53E8_417B;

    // -- BG and common PBR surface parameters --
    pub const G_DIFFUSE_COLOR: u32 = 0x2C2A_34DD;
    pub const G_MULTI_DIFFUSE_COLOR: u32 = 0x3F8A_C211;
    pub const G_SPECULAR_COLOR: u32 = 0x1417_22D5;
    pub const G_MULTI_SPECULAR_COLOR: u32 = 0x86D6_0CB8;
    pub const G_SPECULAR_COLOR_MASK: u32 = 0xCB03_38DC;
    pub const G_EMISSIVE_COLOR: u32 = 0x38A6_4362;
    pub const G_MULTI_EMISSIVE_COLOR: u32 = 0xAA67_6D0F;
    pub const G_EMISSIVE_GLARE_POWER: u32 = 0xBFE9_D12D;
    pub const G_NORMAL_SCALE: u32 = 0xB554_5FBB;
    pub const G_MULTI_NORMAL_SCALE: u32 = 0x793A_C5A3;
    pub const G_HEIGHT_SCALE: u32 = 0x8F8B_0070;
    pub const G_SSAO_MASK: u32 = 0xB7FA_33E2;
    pub const G_AMBIENT_OCCLUSION_MASK: u32 = 0x575A_BFB2;
    /// `bg.shpk` / `bgprop.shpk` `cb0[11].w` selector into `bg_shader_param.spm`.
    pub const G_BG_SHADER_TYPE: u32 = 0x59BD_A0B1;
    /// `bg.shpk` / `terrain.shpk` noise fade distance range `[near0, far0, near1, far1]`.
    pub const G_BG_NOISE_RANGE: u32 = 0xB8AC_CE58;

    // -- UV scales, detail maps, and mip bias --
    pub const G_COLOR_UV_SCALE: u32 = 0xA5D0_2C52;
    pub const G_NORMAL_UV_SCALE: u32 = 0xBB99_CF76;
    pub const G_SPECULAR_UV_SCALE: u32 = 0x8D03_A782;
    pub const G_DETAIL_ID: u32 = 0x8981_D4D9;
    pub const G_MULTI_DETAIL_ID: u32 = 0xAC15_6136;
    pub const G_DETAIL_COLOR: u32 = 0xDD93_D839;
    pub const G_MULTI_DETAIL_COLOR: u32 = 0x11FD_4221;
    pub const G_DETAIL_COLOR_STRENGTH: u32 = 0xF769_298E;
    pub const G_DETAIL_COLOR_UV_SCALE: u32 = 0xC63D_9716;
    pub const G_DETAIL_NORMAL_UV_SCALE: u32 = 0x025A_9BEE;
    pub const G_DETAIL_NORMAL_SCALE: u32 = 0x9F42_EDA2;
    pub const G_MULTI_DETAIL_NORMAL_SCALE: u32 = 0xA83D_BDF1;
    pub const G_TEXTURE_MIP_BIAS: u32 = 0x3955_1220;
    pub const G_TILE_MIP_BIAS_OFFSET: u32 = 0x6421_DD30;

    // -- UV scroll and vertex wind/movement --
    /// `bguvscroll.shpk` vec4 UV scroll speeds `(u0, v0, u1, v1)`.
    pub const G_UV_SCROLL_TIME: u32 = 0x9A69_6A17;
    pub const G_VERTEX_MOVEMENT_SCALE: u32 = 0x641E_0F22;
    pub const G_VERTEX_MOVEMENT_MAX_LENGTH: u32 = 0xD26F_F0AE;
    pub const G_CHARACTER_SCROLL_SCALE_U0: u32 = 0x4334_5395;
    pub const G_CHARACTER_SCROLL_SCALE_V0: u32 = 0x4172_EDCC;
    pub const G_CHARACTER_SCROLL_SPEED_U0: u32 = 0x738A_241C;
    pub const G_CHARACTER_SCROLL_SPEED_V0: u32 = 0x71CC_9A45;
    pub const G_CHARACTER_SCROLL_SCALE_U1: u32 = 0xDA3D_022F;
    pub const G_CHARACTER_SCROLL_SCALE_V1: u32 = 0xD87B_BC76;
    pub const G_CHARACTER_SCROLL_SPEED_U1: u32 = 0xEA83_75A6;
    pub const G_CHARACTER_SCROLL_SPEED_V1: u32 = 0xE8C5_CBFF;

    // -- Water and river (`water.shpk` / `river.shpk`) --
    pub const G_WATER_DEEP_COLOR: u32 = 0xD315_E728;
    pub const G_WATER_REFRACTION_COLOR: u32 = 0xBA16_3700;
    pub const G_WATER_WHITECAP_COLOR: u32 = 0x29FA_2AC1;
    pub const G_WATER_DEPTH_RATE: u32 = 0x1624_F841;
    pub const G_WATER_SHORE_RATE: u32 = 0x2A57_C3CC;
    pub const G_WATER_REFLECTION_POWER: u32 = 0x223A_3329;
    pub const G_WATER_DISTANCE_OFFSET: u32 = 0xB976_6DBB;
    pub const G_WATER_CAUSTICS_POWER: u32 = 0x7071_F15D;
    pub const G_WATER_SEA_WAVE_SCALE: u32 = 0xA5FF_109A;
    pub const G_WATER_WAVE_TIME_0: u32 = 0x8EB9_D2A6;
    pub const G_WATER_WAVE_TIME_1: u32 = 0x6EE5_BF35;
    pub const G_WATER_WAVE_SCALE: u32 = 0x5B22_E864;
    pub const G_WATER_WAVE_SPEED: u32 = 0xE4C6_8FF3;
    pub const G_WATER_SECOND_NORMAL_SCALE: u32 = 0x0DD8_3E61;
    pub const G_WATER_SHORE_FOAM_SCALE: u32 = 0xA3EA_47AC;
    /// `water.shpk` shore-foam speed; `river.shpk` whitecap layer scroll speeds `(a, b, c)`.
    pub const G_WATER_SHORE_FOAM_SPEED: u32 = 0x408A_9CDE;
    pub const G_WATER_SHORE_FOAM_DEPTH_RATE: u32 = 0x5D26_B262;
    pub const G_WATER_SHORE_FOAM_DISTORTION: u32 = 0x0FF9_5B0C;
    pub const G_RIVER_WHITECAP_UV_SCALE_0: u32 = 0xB33D_B142;
    pub const G_RIVER_WHITECAP_UV_SCALE_1: u32 = 0x312B_69C1;
    pub const G_RIVER_WHITECAP_UV_SCALE_2: u32 = 0x113B_AFDF;

    // -- Glass, crystal, lightshaft, and vertical fog --
    pub const G_GLASS_IOR: u32 = 0x7801_E004;
    pub const G_GLASS_THICKNESS_MAX: u32 = 0xC464_7F37;
    pub const G_CRYSTAL_ENV_BLEND: u32 = 0xEEF5_665F;
    pub const G_LIGHTSHAFT_RAY: u32 = 0x827B_DD09;
    pub const G_LIGHTSHAFT_TEX_U: u32 = 0x5926_A043;
    pub const G_LIGHTSHAFT_TEX_V: u32 = 0xC02F_F1F9;
    pub const G_LIGHTSHAFT_TEX_ANIM: u32 = 0x14D8_E13D;
    pub const G_LIGHTSHAFT_COLOR: u32 = 0xD27C_58B9;
    pub const G_LIGHTSHAFT_NEAR_CLIP: u32 = 0x17A5_2926;
    pub const G_LIGHTSHAFT_ANGLE_CLIP: u32 = 0x71DB_DA81;
    pub const G_VERTICAL_FOG_COLOR: u32 = 0xD27C_58B9;
    pub const G_VERTICAL_FOG_LAYER_COLOR: u32 = 0x35DC_0B6F;
    pub const G_VERTICAL_FOG_DENSITY: u32 = 0xBCBA_70E1;
    pub const G_VERTICAL_FOG_COLOR_FALLOFF: u32 = 0x94B4_0EEE;
    pub const G_VERTICAL_FOG_LAYER_DENSITY: u32 = 0xD04C_B491;
    pub const G_VERTICAL_FOG_LAYER_DEPTH: u32 = 0xA929_5FEF;
    pub const G_VERTICAL_FOG_LAYER_SPREAD: u32 = 0x0A00_B0A1;
    pub const G_VERTICAL_FOG_UV_SCALE: u32 = 0xBFCC_6602;
    pub const G_VERTICAL_FOG_SCROLL: u32 = 0x7218_1E22;
    pub const G_VERTICAL_FOG_RADIAL_FADE: u32 = 0xC7D0_DB1A;

    // -- Character, skin, iris, and toon --
    pub const G_TILE_ALPHA: u32 = 0x12C6_AC9F;
    pub const G_TILE_INDEX: u32 = 0x4255_F2F4;
    pub const G_TILE_SCALE: u32 = 0x2E60_B071;
    pub const G_TOON_INDEX: u32 = 0xDF15_112D;
    pub const G_TOON_LIGHT_SCALE: u32 = 0x3CCE_9E4C;
    pub const G_TOON_LIGHT_SPEC_APERTURE: u32 = 0x7590_36EE;
    pub const G_TOON_REFLECTION_SCALE: u32 = 0xD96F_AF7A;
    pub const G_TOON_SPEC_INDEX: u32 = 0x00A6_80BC;
    pub const G_SHEEN_APERTURE: u32 = 0xF490_F76E;
    pub const G_SHEEN_RATE: u32 = 0x800E_E35F;
    pub const G_SHEEN_TINT_RATE: u32 = 0x1F26_4897;
    pub const G_SPHERE_MAP_INDEX: u32 = 0x0749_53E9;
    pub const G_OUTLINE_COLOR: u32 = 0x623C_C4FE;
    pub const G_OUTLINE_WIDTH: u32 = 0x8870_C938;
    pub const G_SHADOW_POS_OFFSET: u32 = 0x5351_646E;
    pub const G_LIP_ROUGHNESS_SCALE: u32 = 0x3632_401A;
    pub const G_WHITE_EYE_COLOR: u32 = 0x11C9_0091;
    pub const G_IRIS_RING_OVERRIDE_COLOR: u32 = 0x58DE_06E2;
    pub const G_IRIS_RING_EMISSIVE_INTENSITY: u32 = 0x7DAB_A471;
    pub const G_IRIS_RING_UV_RADIUS: u32 = 0xE183_98AE;
    pub const G_IRIS_RING_UV_FADE_WIDTH: u32 = 0x5B60_8CFE;
    pub const G_IRIS_WHITE_EYE_SKIN_MOD: u32 = 0x1A60_F60E;
    pub const G_IRIS_OPTION_COLOR_MIX: u32 = 0x2925_3809;
}

/// DXBC-verified material shader-key category and value CRC-32 IDs.
pub mod key {
    // -- Alpha test and vertex color --
    pub const APPLY_ALPHA_TEST: u32 = 0xA9A3_EE25;
    pub const APPLY_ALPHA_TEST_ON: u32 = 0x72AA_A9AE;
    pub const APPLY_ALPHA_TEST_OFF: u32 = 0x5D14_6A23;
    pub const APPLY_VERTEX_COLOR: u32 = 0x4F4F_0636;
    pub const APPLY_VERTEX_COLOR_ON: u32 = 0xBD94_649A;
    pub const DRAW_DEPTH_MODE: u32 = 0xE8DA_5B62;
    pub const DRAW_DEPTH_MODE_DITHER: u32 = 0x7B80_4D6E;
    pub const ENABLE_LIGHTING: u32 = 0x0033_C8B5;
    pub const ENABLE_LIGHTING_OFF: u32 = 0x93D6_C21A;
    pub const ENABLE_LIGHTING_ON: u32 = 0xD1E6_0FD9;

    // -- BG multi-layer value blending (`GetValues`) --
    pub const GET_VALUES: u32 = 0xB616_DC5A;
    pub const GET_VALUES_SINGLE: u32 = 0x669A_451B;
    pub const GET_VALUES_MULTI: u32 = 0x1DF2_985C;
    pub const GET_VALUES_MULTI_MATERIAL: u32 = 0x5CC6_05B5;
    pub const GET_VALUES_COMPATIBILITY: u32 = 0x600E_F9DF;
    pub const GET_VALUES_TEXTURE_TYPE: u32 = 0x2877_1DF9;
    pub const GET_VALUES_TEXTURE_TYPE_COMPATIBILITY: u32 = 0xCFC6_2513;
    pub const GET_ALPHA_MULTI_VALUES: u32 = 0x9418_20BE;
    pub const GET_ALPHA_MULTI_VALUES2: u32 = 0xE49A_D72B;
    pub const GET_ALPHA_MULTI_VALUES3: u32 = 0x939D_E7BD;

    // -- BG noise mask layers --
    pub const BG_NOISE_MODE: u32 = 0x36F7_2D5F;
    pub const BG_NOISE_NONE: u32 = 0x88A3_965A;
    pub const BG_NOISE_LAYER0: u32 = 0x1E31_4009;
    pub const BG_NOISE_LAYER1: u32 = 0x6936_709F;
    pub const BG_NOISE_BOTH: u32 = 0x9807_BAC4;

    // -- Water, lightshaft, and vertical fog --
    pub const WATER_COLOR_MODE: u32 = 0xF8EF_655E;
    pub const WATER_COLOR_MODE_DISTANCE: u32 = 0x86B2_17C3;
    pub const WATER_COLOR_MODE_DEPTH: u32 = 0x0840_4EC3;
    pub const WATER_COLOR_MODE_WATER_DEPTH: u32 = 0xE6A6_AD27;
    pub const WATER_SHORE_FOAM: u32 = 0x2898_1633;
    pub const WATER_SHORE_FOAM_ON: u32 = 0xDD54_E76C;
    pub const LIGHTSHAFT_TYPE: u32 = 0x0DA8_270B;
    pub const LIGHTSHAFT_TYPE_0: u32 = 0xB106_4103;
    pub const LIGHTSHAFT_TYPE_1: u32 = 0xC601_7195;
    pub const VERTICAL_FOG_MODE: u32 = 0xDBD0_8C23;
    pub const VERTICAL_FOG_NONE: u32 = 0x3477_5C9A;
    pub const VERTICAL_FOG_RADIAL: u32 = 0x5492_90EA;
    pub const VERTICAL_FOG_VERTEX_ALPHA: u32 = 0x0D39_94E3;
    pub const VERTICAL_FOG_BOTH: u32 = 0xB03D_6544;

    // -- Character material keys --
    pub const CATEGORY_FLOW_MAP_TYPE: u32 = 0x40D1_481E;
    pub const FLOW_MAP_STANDARD: u32 = 0x337C_6BC4;
    pub const FLOW_MAP_FLOW: u32 = 0x71AD_A939;
    pub const CATEGORY_SPECULAR_TYPE: u32 = 0xC8BD_1DEF;
    pub const SPECULAR_TYPE_DEFAULT: u32 = 0x198D_11CD;
    pub const SPECULAR_TYPE_MASK: u32 = 0xA02F_4828;
    pub const CATEGORY_VERTEX_COLOR_MODE: u32 = 0xF52C_CF05;
    pub const VERTEX_COLOR_EMISSIVE: u32 = 0xA7D2_FF60;
    pub const GET_SUB_COLOR: u32 = 0x2482_6489;
    pub const GET_SUB_COLOR_FACE: u32 = 0x6E5B_8F10;
    pub const GET_SUB_COLOR_HAIR: u32 = 0xF7B8_956E;
    pub const GET_DECAL_COLOR: u32 = 0xD277_7173;
    pub const GET_DECAL_COLOR_OFF: u32 = 0x4242_B842;
    pub const GET_DECAL_COLOR_ALPHA: u32 = 0x5842_65DD;
    pub const GET_DECAL_COLOR_RGBA: u32 = 0xF35F_5131;
    pub const GET_MATERIAL_VALUE: u32 = 0x380C_AED0;
    pub const GET_MATERIAL_VALUE_BODY: u32 = 0x2BDB_45F1;
    pub const GET_MATERIAL_VALUE_BODY_JJM: u32 = 0x57FF_3B64;
    pub const GET_MATERIAL_VALUE_FACE_EMISSIVE: u32 = 0x72E6_97CD;
    pub const GET_MATERIAL_VALUE_FACE: u32 = 0xF567_3524;
    pub const CHARACTER_SCROLL_VARIANT: u32 = 0xF886_E10E;
    pub const CHARACTER_SCROLL_VARIANT_69EB4AE0: u32 = 0x69EB_4AE0;
    pub const CHARACTER_SCROLL_VARIANT_D21B9BED: u32 = 0xD21B_9BED;
    pub const CHARACTER_SCROLL_VARIANT_9A8A46F5: u32 = 0x9A8A_46F5;
}

/// Verified SHPK/MTRL sampler and texture resource IDs (`shpk::name_id(name)`).
pub mod sampler {
    // -- Color / diffuse --
    pub const COLOR_MAP_0: u32 = 0x1E6F_EF9C; // g_SamplerColorMap0
    pub const COLOR_MAP_1: u32 = 0x6968_DF0A; // g_SamplerColorMap1
    pub const COLOR_MAP: u32 = 0x6E1D_F4A2; // g_SamplerColorMap
    pub const DIFFUSE: u32 = 0x1153_06BE; // g_SamplerDiffuse
    pub const SKIN_DIFFUSE: u32 = 0x1326_F622; // g_SamplerSkinDiffuse

    // -- Normal --
    pub const NORMAL_MAP_0: u32 = 0xAAB4_D9E9; // g_SamplerNormalMap0
    pub const NORMAL_MAP_1: u32 = 0xDDB3_E97F; // g_SamplerNormalMap1
    pub const NORMAL_MAP: u32 = 0xBE95_B65E; // g_SamplerNormalMap
    pub const NORMAL: u32 = 0x0C5E_C1F1; // g_SamplerNormal
    pub const NORMAL_2: u32 = 0x0261_CDCB; // g_SamplerNormal2
    pub const SKIN_NORMAL: u32 = 0x143D_5732; // g_SamplerSkinNormal

    // -- Specular / mask / index / detail --
    pub const SPECULAR_MAP_0: u32 = 0x1BBC_2F12; // g_SamplerSpecularMap0
    pub const SPECULAR_MAP_1: u32 = 0x6CBB_1F84; // g_SamplerSpecularMap1
    pub const SPECULAR_MAP: u32 = 0xBD8A_6965; // g_SamplerSpecularMap
    pub const SPECULAR: u32 = 0x2B99_E025; // g_SamplerSpecular
    pub const INDEX: u32 = 0x565F_8FD8; // g_SamplerIndex
    pub const MASK: u32 = 0x8A4E_82B6; // g_SamplerMask
    pub const SKIN_MASK: u32 = 0xE0CA_B7D5; // g_SamplerSkinMask
    pub const WRINKLES_MASK: u32 = 0xB3F1_3975; // g_SamplerWrinklesMask
    pub const EMISSIVE: u32 = 0x2596_EE18; // g_SamplerEmissive
    pub const DETAIL_COLOR_MAP: u32 = 0x9F68_44E2; // g_SamplerDetailColorMap
    pub const DETAIL_NORMAL_MAP: u32 = 0xC8B8_827E; // g_SamplerDetailNormalMap

    // -- Water / river --
    pub const WAVE_MAP: u32 = 0xE632_1AFC; // g_SamplerWaveMap
    pub const WAVE_MAP_1: u32 = 0xE533_8C17; // g_SamplerWaveMap1
    pub const WHITECAP_MAP: u32 = 0x95E1_F64D; // g_SamplerWhitecapMap
    pub const CAUSTICS: u32 = 0x0EFB_24F7; // g_SamplerCaustics
    pub const REFRACTION_MAP: u32 = 0xA38E_45E1; // g_SamplerRefractionMap
    pub const REFLECTION_MAP: u32 = 0xC705_A5B6; // g_SamplerReflectionMap
    pub const DISTORTION: u32 = 0xD703_3544; // g_SamplerDistortion
    pub const FRESNEL: u32 = 0xBA8D_7950; // g_SamplerFresnel

    // -- Grass / wind --
    pub const WIND_0: u32 = 0x78D3_E3B7; // g_SamplerWind0
    pub const WIND_1: u32 = 0x0FD4_D321; // g_SamplerWind1
    pub const GRADATION_MAP: u32 = 0x5F72_6C11; // g_SamplerGradationMap

    // -- Generic / atmospheric / environment --
    pub const SAMPLER: u32 = 0x8840_8C04; // g_Sampler (verticalfog)
    pub const SAMPLER_0: u32 = 0x213C_B439; // g_Sampler0 (lightshaft)
    pub const SAMPLER_1: u32 = 0x563B_84AF; // g_Sampler1 (lightshaft)
    pub const ENV_MAP: u32 = 0xF8D7_957A; // g_SamplerEnvMap
    pub const CUBE_MAP: u32 = 0x7884_D3EE; // g_SamplerCubeMap
    pub const SPHERE_MAP: u32 = 0x3334_D3CA; // g_SamplerSphereMap
    pub const CATCHLIGHT: u32 = 0xFEA0_F3D2; // g_SamplerCatchlight
    pub const DITHER: u32 = 0x9F46_7267; // g_SamplerDither
    pub const DEPTH: u32 = 0x2C8F_F4B0; // g_SamplerDepth

    /// Logical texture role derived solely from a sampler resource ID or name.
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
    pub enum SamplerRole {
        BaseColor,
        SecondaryBaseColor,
        SkinDiffuse,
        Normal,
        SecondaryNormal,
        SkinNormal,
        Specular,
        SecondarySpecular,
        Index,
        Mask,
        SkinMask,
        WrinklesMask,
        Emissive,
        MaterialMap,
        MultiMap,
        DetailColor,
        DetailNormal,
        Environment,
        Catchlight,
        WaterWave,
        WaterWaveSecondary,
        WaterWhitecap,
    }

    /// Classify a sampler by its numeric SHPK/MTRL resource ID (`shpk::name_id`).
    pub fn classify_id(id: u32) -> Option<SamplerRole> {
        match id {
            COLOR_MAP_0 | COLOR_MAP | DIFFUSE | SAMPLER | SAMPLER_0 => Some(SamplerRole::BaseColor),
            COLOR_MAP_1 | SAMPLER_1 => Some(SamplerRole::SecondaryBaseColor),
            SKIN_DIFFUSE => Some(SamplerRole::SkinDiffuse),
            NORMAL_MAP_0 | NORMAL_MAP | NORMAL => Some(SamplerRole::Normal),
            NORMAL_MAP_1 | NORMAL_2 => Some(SamplerRole::SecondaryNormal),
            SKIN_NORMAL => Some(SamplerRole::SkinNormal),
            SPECULAR_MAP_0 | SPECULAR_MAP | SPECULAR => Some(SamplerRole::Specular),
            SPECULAR_MAP_1 => Some(SamplerRole::SecondarySpecular),
            INDEX => Some(SamplerRole::Index),
            MASK => Some(SamplerRole::Mask),
            SKIN_MASK => Some(SamplerRole::SkinMask),
            WRINKLES_MASK => Some(SamplerRole::WrinklesMask),
            EMISSIVE => Some(SamplerRole::Emissive),
            DETAIL_COLOR_MAP => Some(SamplerRole::DetailColor),
            DETAIL_NORMAL_MAP => Some(SamplerRole::DetailNormal),
            ENV_MAP | CUBE_MAP | SPHERE_MAP => Some(SamplerRole::Environment),
            CATCHLIGHT => Some(SamplerRole::Catchlight),
            WAVE_MAP => Some(SamplerRole::WaterWave),
            WAVE_MAP_1 => Some(SamplerRole::WaterWaveSecondary),
            WHITECAP_MAP => Some(SamplerRole::WaterWhitecap),
            _ => None,
        }
    }

    /// Classify a sampler by its ASCII shader resource name (case-insensitive).
    pub fn classify_name(name: &str) -> Option<SamplerRole> {
        const TABLE: &[(&str, SamplerRole)] = &[
            ("g_SamplerNormal", SamplerRole::Normal),
            ("g_NormalSampler", SamplerRole::Normal),
            ("g_SamplerNormalMap", SamplerRole::Normal),
            ("g_NormalMapSampler", SamplerRole::Normal),
            ("g_SamplerNormalMap0", SamplerRole::Normal),
            ("g_SamplerNormalMap1", SamplerRole::SecondaryNormal),
            ("g_SamplerNormal2", SamplerRole::SecondaryNormal),
            ("g_SamplerWrinklesMask", SamplerRole::WrinklesMask),
            ("g_SamplerSkinNormal", SamplerRole::SkinNormal),
            ("g_SamplerEmissive", SamplerRole::Emissive),
            ("g_EmissiveSampler", SamplerRole::Emissive),
            ("g_SamplerEmission", SamplerRole::Emissive),
            ("g_EmissionSampler", SamplerRole::Emissive),
            ("g_SamplerLight", SamplerRole::Emissive),
            ("g_LightSampler", SamplerRole::Emissive),
            ("g_SamplerIndex", SamplerRole::Index),
            ("g_IndexSampler", SamplerRole::Index),
            ("g_SamplerMask", SamplerRole::Mask),
            ("g_MaskSampler", SamplerRole::Mask),
            ("g_SamplerSkinMask", SamplerRole::SkinMask),
            ("g_SamplerMaterial", SamplerRole::MaterialMap),
            ("g_MaterialSampler", SamplerRole::MaterialMap),
            ("g_SamplerMulti", SamplerRole::MultiMap),
            ("g_MultiSampler", SamplerRole::MultiMap),
            ("g_SamplerSpecular", SamplerRole::Specular),
            ("g_SpecularSampler", SamplerRole::Specular),
            ("g_SamplerSpecularMap", SamplerRole::Specular),
            ("g_SpecularMapSampler", SamplerRole::Specular),
            ("g_SamplerSpecularMap0", SamplerRole::Specular),
            ("g_SamplerSpecularMap1", SamplerRole::SecondarySpecular),
            ("g_SamplerReflect", SamplerRole::Specular),
            ("g_ReflectSampler", SamplerRole::Specular),
            ("g_SamplerDiffuse", SamplerRole::BaseColor),
            ("g_DiffuseSampler", SamplerRole::BaseColor),
            ("g_SamplerColor", SamplerRole::BaseColor),
            ("g_ColorSampler", SamplerRole::BaseColor),
            ("g_SamplerColorMap", SamplerRole::BaseColor),
            ("g_ColorMapSampler", SamplerRole::BaseColor),
            ("g_SamplerColorMap0", SamplerRole::BaseColor),
            ("g_SamplerColorMap1", SamplerRole::SecondaryBaseColor),
            ("g_SamplerSkinDiffuse", SamplerRole::SkinDiffuse),
            ("g_SamplerAlbedo", SamplerRole::BaseColor),
            ("g_AlbedoSampler", SamplerRole::BaseColor),
            ("g_SamplerBaseColor", SamplerRole::BaseColor),
            ("g_BaseColorSampler", SamplerRole::BaseColor),
            ("g_Sampler", SamplerRole::BaseColor),
            ("g_Sampler0", SamplerRole::BaseColor),
            ("g_Sampler1", SamplerRole::SecondaryBaseColor),
            ("g_SamplerDetailColorMap", SamplerRole::DetailColor),
            ("g_SamplerDetailNormalMap", SamplerRole::DetailNormal),
            ("g_SamplerEnvMap", SamplerRole::Environment),
            ("g_SamplerCubeMap", SamplerRole::Environment),
            ("g_SamplerSphereMap", SamplerRole::Environment),
            ("g_SamplerCatchlight", SamplerRole::Catchlight),
            ("g_SamplerWaveMap", SamplerRole::WaterWave),
            ("g_SamplerWaveMap1", SamplerRole::WaterWaveSecondary),
            ("g_SamplerWhitecapMap", SamplerRole::WaterWhitecap),
        ];
        TABLE
            .iter()
            .find(|(candidate, _)| candidate.eq_ignore_ascii_case(name))
            .map(|(_, role)| *role)
    }
}

/// Pure string-based classification of FFXIV `.shpk` shader package names.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum ShaderFamily {
    // -- Background / environment --
    Bg,
    BgColorChange,
    BgCrestChange,
    BgProp,
    BgUvScroll,
    BgGlass,
    BgDecal,
    Terrain,
    Grass,
    Water,
    River,
    Crystal,
    LightShaft,
    VerticalFog,
    // -- Character / equipment --
    Character,
    Skin,
    Hair,
    Iris,
    CharacterStockings,
    CharacterGlass,
    CharacterReflection,
    CharacterTransparency,
    CharacterScroll,
    CharacterTattoo,
    CharacterOcclusion,
    #[default]
    Unknown,
}

impl ShaderFamily {
    /// Classify a `.shpk` filename or path (slashes normalized, ASCII case-insensitive).
    pub fn from_package_name(package_name: &str) -> Self {
        let base = package_name
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(package_name)
            .trim();
        let lower = base.to_ascii_lowercase();
        match lower.as_str() {
            "bg.shpk" => Self::Bg,
            "bgcolorchange.shpk" => Self::BgColorChange,
            "bgcrestchange.shpk" => Self::BgCrestChange,
            "bgprop.shpk" => Self::BgProp,
            "bguvscroll.shpk" => Self::BgUvScroll,
            "bgglass.shpk" => Self::BgGlass,
            "bgdecal.shpk" => Self::BgDecal,
            "terrain.shpk" => Self::Terrain,
            "grass.shpk" => Self::Grass,
            "water.shpk" => Self::Water,
            "river.shpk" => Self::River,
            "crystal.shpk" => Self::Crystal,
            "lightshaft.shpk" => Self::LightShaft,
            "verticalfog.shpk" => Self::VerticalFog,
            "character.shpk" | "characterlegacy.shpk" | "characterinc.shpk" => Self::Character,
            "skin.shpk" => Self::Skin,
            "hair.shpk" => Self::Hair,
            "iris.shpk" => Self::Iris,
            "characterstockings.shpk" => Self::CharacterStockings,
            "characterglass.shpk" => Self::CharacterGlass,
            "characterreflection.shpk" => Self::CharacterReflection,
            "charactertransparency.shpk" => Self::CharacterTransparency,
            "characterscroll.shpk" => Self::CharacterScroll,
            "charactertattoo.shpk" => Self::CharacterTattoo,
            "characterocclusion.shpk" => Self::CharacterOcclusion,
            _ => Self::Unknown,
        }
    }

    /// True for standard BG PBR surface packages sharing the `bg.shpk` material parameter block.
    pub fn is_bg_pbr(self) -> bool {
        matches!(
            self,
            Self::Bg
                | Self::BgColorChange
                | Self::BgCrestChange
                | Self::BgProp
                | Self::BgUvScroll
                | Self::Terrain
        )
    }

    /// True for `water.shpk` and `river.shpk`.
    pub fn is_water(self) -> bool {
        matches!(self, Self::Water | Self::River)
    }

    /// True for character, skin, hair, iris, and character-* specialized packages.
    pub fn is_character(self) -> bool {
        matches!(
            self,
            Self::Character
                | Self::Skin
                | Self::Hair
                | Self::Iris
                | Self::CharacterStockings
                | Self::CharacterGlass
                | Self::CharacterReflection
                | Self::CharacterTransparency
                | Self::CharacterScroll
                | Self::CharacterTattoo
                | Self::CharacterOcclusion
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shpk::name_id;

    #[test]
    fn sampler_constants_match_shpk_name_id() {
        for (name, id) in [
            ("g_SamplerColorMap0", sampler::COLOR_MAP_0),
            ("g_SamplerColorMap1", sampler::COLOR_MAP_1),
            ("g_SamplerColorMap", sampler::COLOR_MAP),
            ("g_SamplerDiffuse", sampler::DIFFUSE),
            ("g_SamplerSkinDiffuse", sampler::SKIN_DIFFUSE),
            ("g_SamplerNormalMap0", sampler::NORMAL_MAP_0),
            ("g_SamplerNormalMap1", sampler::NORMAL_MAP_1),
            ("g_SamplerNormalMap", sampler::NORMAL_MAP),
            ("g_SamplerNormal", sampler::NORMAL),
            ("g_SamplerNormal2", sampler::NORMAL_2),
            ("g_SamplerSkinNormal", sampler::SKIN_NORMAL),
            ("g_SamplerSpecularMap0", sampler::SPECULAR_MAP_0),
            ("g_SamplerSpecularMap1", sampler::SPECULAR_MAP_1),
            ("g_SamplerSpecularMap", sampler::SPECULAR_MAP),
            ("g_SamplerSpecular", sampler::SPECULAR),
            ("g_SamplerIndex", sampler::INDEX),
            ("g_SamplerMask", sampler::MASK),
            ("g_SamplerSkinMask", sampler::SKIN_MASK),
            ("g_SamplerWrinklesMask", sampler::WRINKLES_MASK),
            ("g_SamplerEmissive", sampler::EMISSIVE),
            ("g_SamplerDetailColorMap", sampler::DETAIL_COLOR_MAP),
            ("g_SamplerDetailNormalMap", sampler::DETAIL_NORMAL_MAP),
            ("g_SamplerWaveMap", sampler::WAVE_MAP),
            ("g_SamplerWaveMap1", sampler::WAVE_MAP_1),
            ("g_SamplerWhitecapMap", sampler::WHITECAP_MAP),
            ("g_SamplerCaustics", sampler::CAUSTICS),
            ("g_SamplerRefractionMap", sampler::REFRACTION_MAP),
            ("g_SamplerReflectionMap", sampler::REFLECTION_MAP),
            ("g_SamplerDistortion", sampler::DISTORTION),
            ("g_SamplerFresnel", sampler::FRESNEL),
            ("g_SamplerWind0", sampler::WIND_0),
            ("g_SamplerWind1", sampler::WIND_1),
            ("g_SamplerGradationMap", sampler::GRADATION_MAP),
            ("g_Sampler", sampler::SAMPLER),
            ("g_Sampler0", sampler::SAMPLER_0),
            ("g_Sampler1", sampler::SAMPLER_1),
            ("g_SamplerEnvMap", sampler::ENV_MAP),
            ("g_SamplerCubeMap", sampler::CUBE_MAP),
            ("g_SamplerSphereMap", sampler::SPHERE_MAP),
            ("g_SamplerCatchlight", sampler::CATCHLIGHT),
            ("g_SamplerDither", sampler::DITHER),
            ("g_SamplerDepth", sampler::DEPTH),
        ] {
            assert_eq!(name_id(name.as_bytes()), id, "mismatch for {name}");
        }
    }

    #[test]
    fn named_material_constants_match_shpk_name_id() {
        for (name, id) in [
            ("g_AlphaThreshold", constant::G_ALPHA_THRESHOLD),
            ("g_ShadowAlphaThreshold", constant::G_SHADOW_ALPHA_THRESHOLD),
            ("g_AlphaAperture", constant::G_ALPHA_APERTURE),
            ("g_AlphaOffset", constant::G_ALPHA_OFFSET),
            ("g_AlphaMultiParam", constant::G_ALPHA_MULTI_PARAM),
            ("g_Transparency", constant::G_TRANSPARENCY),
            ("g_DiffuseColor", constant::G_DIFFUSE_COLOR),
            ("g_MultiDiffuseColor", constant::G_MULTI_DIFFUSE_COLOR),
            ("g_SpecularColor", constant::G_SPECULAR_COLOR),
            ("g_MultiSpecularColor", constant::G_MULTI_SPECULAR_COLOR),
            ("g_EmissiveColor", constant::G_EMISSIVE_COLOR),
            ("g_MultiEmissiveColor", constant::G_MULTI_EMISSIVE_COLOR),
            ("g_EmissiveGlarePower", constant::G_EMISSIVE_GLARE_POWER),
            ("g_NormalScale", constant::G_NORMAL_SCALE),
            ("g_MultiNormalScale", constant::G_MULTI_NORMAL_SCALE),
            ("g_HeightScale", constant::G_HEIGHT_SCALE),
            ("g_SSAOMask", constant::G_SSAO_MASK),
            ("g_DetailColor", constant::G_DETAIL_COLOR),
            ("g_MultiDetailColor", constant::G_MULTI_DETAIL_COLOR),
            ("g_DetailColorUvScale", constant::G_DETAIL_COLOR_UV_SCALE),
            ("g_DetailNormalUvScale", constant::G_DETAIL_NORMAL_UV_SCALE),
            ("g_DetailNormalScale", constant::G_DETAIL_NORMAL_SCALE),
            (
                "g_MultiDetailNormalScale",
                constant::G_MULTI_DETAIL_NORMAL_SCALE,
            ),
            ("g_VertexMovementScale", constant::G_VERTEX_MOVEMENT_SCALE),
            (
                "g_VertexMovementMaxLength",
                constant::G_VERTEX_MOVEMENT_MAX_LENGTH,
            ),
            ("g_WaterDeepColor", constant::G_WATER_DEEP_COLOR),
            ("g_RefractionColor", constant::G_WATER_REFRACTION_COLOR),
            ("g_WhitecapColor", constant::G_WATER_WHITECAP_COLOR),
            ("g_ReflectionPower", constant::G_WATER_REFLECTION_POWER),
            ("g_CausticsPower", constant::G_WATER_CAUSTICS_POWER),
            ("g_WaveTime", constant::G_WATER_WAVE_TIME_0),
            ("g_WaveSpeed", constant::G_WATER_WAVE_SPEED),
        ] {
            assert_eq!(name_id(name.as_bytes()), id, "mismatch for {name}");
        }
    }

    #[test]
    fn classifies_samplers_and_shader_families() {
        use sampler::SamplerRole;
        assert_eq!(
            sampler::classify_id(sampler::COLOR_MAP_0),
            Some(SamplerRole::BaseColor)
        );
        assert_eq!(
            sampler::classify_id(sampler::NORMAL_MAP_1),
            Some(SamplerRole::SecondaryNormal)
        );
        assert_eq!(
            sampler::classify_id(sampler::INDEX),
            Some(SamplerRole::Index)
        );
        assert_eq!(
            sampler::classify_name("G_SAMPLERWAVEMAP"),
            Some(SamplerRole::WaterWave)
        );
        assert_eq!(
            sampler::classify_name("g_SamplerSpecularMap0"),
            Some(SamplerRole::Specular)
        );
        assert_eq!(sampler::classify_name("g_UnknownSampler"), None);

        assert_eq!(
            ShaderFamily::from_package_name("shader/sm5/shpk/bg.shpk"),
            ShaderFamily::Bg
        );
        assert_eq!(
            ShaderFamily::from_package_name("BGUVSCROLL.SHPK"),
            ShaderFamily::BgUvScroll
        );
        assert_eq!(
            ShaderFamily::from_package_name("shader\\sm5\\shpk\\water.shpk"),
            ShaderFamily::Water
        );
        assert_eq!(
            ShaderFamily::from_package_name("terrain.shpk"),
            ShaderFamily::Terrain
        );
        assert_eq!(
            ShaderFamily::from_package_name("grass.shpk"),
            ShaderFamily::Grass
        );
        assert_eq!(
            ShaderFamily::from_package_name("characterinc.shpk"),
            ShaderFamily::Character
        );
        assert_eq!(
            ShaderFamily::from_package_name("unknown.shpk"),
            ShaderFamily::Unknown
        );
        assert!(ShaderFamily::BgProp.is_bg_pbr());
        assert!(ShaderFamily::River.is_water());
        assert!(ShaderFamily::Skin.is_character());
        assert!(!ShaderFamily::Water.is_bg_pbr());
    }
}
