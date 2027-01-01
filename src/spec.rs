use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::pet::{PetId, PetProfile, RenderStyle};
use crate::yarn::ToyKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Species {
    Dog,
    Cat,
}

impl Default for Species {
    fn default() -> Self {
        Self::Dog
    }
}

impl Species {
    pub const fn is_dog(self) -> bool {
        matches!(self, Self::Dog)
    }

    pub const fn runtime_pet_id(self) -> PetId {
        match self {
            Self::Dog => PetId::CustomDog,
            Self::Cat => PetId::CustomCat,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToyPreference {
    Auto,
    HoleyBall,
    TennisBall,
    Yarn,
}

impl Default for ToyPreference {
    fn default() -> Self {
        Self::Auto
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EarStyle {
    PointedCat,
    UprightDog,
    FoldedV,
    FloppyLong,
    RoundBat,
    FoldedCat,
}

impl Default for EarStyle {
    fn default() -> Self {
        Self::UprightDog
    }
}

fn default_one() -> f32 {
    1.0
}

fn default_true() -> bool {
    true
}

fn default_half() -> f32 {
    0.5
}

fn default_brow() -> f32 {
    0.65
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EarSpec {
    pub style: EarStyle,
    #[serde(default = "default_one")]
    pub scale: f32,
    #[serde(default = "default_one")]
    pub spread: f32,
    pub tilt_out: f32,
    #[serde(default = "default_half")]
    pub tip_roundness: f32,
    #[serde(default = "default_one")]
    pub thickness: f32,
    pub ear_tufts: bool,
    pub inner_color: Option<[u8; 3]>,
    pub tip_color: Option<[u8; 3]>,
}

impl Default for EarSpec {
    fn default() -> Self {
        Self {
            style: EarStyle::UprightDog,
            scale: 1.0,
            spread: 1.0,
            tilt_out: 0.0,
            tip_roundness: 0.5,
            thickness: 1.0,
            ear_tufts: false,
            inner_color: None,
            tip_color: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MuzzleStyle {
    CatShort,
    DogMedium,
    DogFluffyRound,
    BoxyBeard,
    FlatSnub,
}

impl Default for MuzzleStyle {
    fn default() -> Self {
        Self::DogMedium
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MuzzleSpec {
    pub style: MuzzleStyle,
    #[serde(default = "default_one")]
    pub length: f32,
    #[serde(default = "default_brow")]
    pub brow_prominence: f32,
    #[serde(default = "default_one")]
    pub snout_width: f32,
    #[serde(default = "default_one")]
    pub snout_height: f32,
    #[serde(default = "default_one")]
    pub cheek_fullness: f32,
    #[serde(default = "default_one")]
    pub jaw_depth: f32,
    #[serde(default = "default_true")]
    pub flew_lip: bool,
    pub nose_fold: bool,
    pub color: [u8; 3],
    pub bridge_color: Option<[u8; 3]>,
    pub nose_color: [u8; 3],
    #[serde(default = "default_one")]
    pub nose_scale: f32,
    pub whiskers: bool,
}

impl Default for MuzzleSpec {
    fn default() -> Self {
        Self {
            style: MuzzleStyle::DogMedium,
            length: 1.0,
            brow_prominence: 0.65,
            snout_width: 1.0,
            snout_height: 1.0,
            cheek_fullness: 1.0,
            jaw_depth: 1.0,
            flew_lip: true,
            nose_fold: false,
            color: [248, 245, 238],
            bridge_color: None,
            nose_color: [26, 22, 22],
            nose_scale: 1.0,
            whiskers: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TailStyle {
    CatLong,
    Pom,
    CurledSpitz,
    PlumeLong,
    Nub,
}

impl Default for TailStyle {
    fn default() -> Self {
        Self::PlumeLong
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TailSpec {
    pub style: TailStyle,
    pub tip_color: Option<[u8; 3]>,
}

impl Default for TailSpec {
    fn default() -> Self {
        Self {
            style: TailStyle::PlumeLong,
            tip_color: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PatternKind {
    Solid,
    SocksAndChest,
    Urajiro,
    Tabby,
    Colorpoint,
    BicolorPatches,
}

impl Default for PatternKind {
    fn default() -> Self {
        Self::Solid
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FaceMask {
    None,
    EyeMask,
    MuzzleCheeks,
    TuxedoBlaze,
    ColorpointMask,
    HalfFaceLeft,
    HalfFaceRight,
}

impl Default for FaceMask {
    fn default() -> Self {
        Self::None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpotRegion {
    Body,
    Head,
    EarL,
    EarR,
}

impl Default for SpotRegion {
    fn default() -> Self {
        Self::Body
    }
}

fn default_softness() -> f32 {
    0.25
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SpotSpec {
    pub region: SpotRegion,
    pub pos: [f32; 3],
    pub radius: f32,
    pub color: [u8; 3],
    #[serde(default = "default_softness")]
    pub softness: f32,
}

impl Default for SpotSpec {
    fn default() -> Self {
        Self {
            region: SpotRegion::Body,
            pos: [0.5, 0.5, 0.0],
            radius: 0.25,
            color: [46, 46, 52],
            softness: 0.25,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CoatPalette {
    pub primary: [u8; 3],
    pub primary_light: Option<[u8; 3]>,
    pub primary_dark: Option<[u8; 3]>,
    pub secondary: [u8; 3],
    pub accent: Option<[u8; 3]>,
    pub sticker: [u8; 3],
    pub ink: [u8; 3],
    pub mouth: [u8; 3],
}

impl Default for CoatPalette {
    fn default() -> Self {
        Self {
            primary: [216, 152, 82],
            primary_light: None,
            primary_dark: None,
            secondary: [250, 246, 238],
            accent: None,
            sticker: [248, 247, 244],
            ink: [44, 42, 46],
            mouth: [176, 62, 78],
        }
    }
}

impl CoatPalette {
    pub fn resolved_light(&self) -> [u8; 3] {
        self.primary_light.unwrap_or_else(|| {
            [
                (self.primary[0] as f32 + (255.0 - self.primary[0] as f32) * 0.24).round() as u8,
                (self.primary[1] as f32 + (255.0 - self.primary[1] as f32) * 0.22).round() as u8,
                (self.primary[2] as f32 + (255.0 - self.primary[2] as f32) * 0.20).round() as u8,
            ]
        })
    }

    pub fn resolved_dark(&self) -> [u8; 3] {
        self.primary_dark.unwrap_or_else(|| {
            [
                (self.primary[0] as f32 * 0.78).round() as u8,
                (self.primary[1] as f32 * 0.76).round() as u8,
                (self.primary[2] as f32 * 0.76).round() as u8,
            ]
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CoatPattern {
    pub kind: PatternKind,
    pub sock_height_front: f32,
    pub sock_height_back: f32,
    pub chest_ruff: bool,
    pub belly_light: bool,
    pub face_mask: FaceMask,
    pub spots: Vec<SpotSpec>,
}

impl Default for CoatPattern {
    fn default() -> Self {
        Self {
            kind: PatternKind::Solid,
            sock_height_front: 0.0,
            sock_height_back: 0.0,
            chest_ruff: false,
            belly_light: true,
            face_mask: FaceMask::None,
            spots: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrowStyle {
    None,
    BeanDots,
    BushyBar,
}

impl Default for BrowStyle {
    fn default() -> Self {
        Self::None
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FaceSpec {
    pub eye_left: [u8; 3],
    pub eye_right: [u8; 3],
    pub eye_iris_glow: Option<[u8; 3]>,
    pub cat_slit_pupil: bool,
    pub eyebrows: BrowStyle,
    pub brow_color: [u8; 3],
    pub eyelashes: bool,
    pub cheek_blush: Option<[u8; 3]>,
}

impl Default for FaceSpec {
    fn default() -> Self {
        Self {
            eye_left: [34, 26, 22],
            eye_right: [34, 26, 22],
            eye_iris_glow: Some([126, 78, 42]),
            cat_slit_pupil: false,
            eyebrows: BrowStyle::None,
            brow_color: [248, 246, 240],
            eyelashes: false,
            cheek_blush: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccessoryKind {
    Collar,
    Bandana,
    BowTie,
}

impl Default for AccessoryKind {
    fn default() -> Self {
        Self::Collar
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AccessorySpec {
    pub kind: AccessoryKind,
    pub color: [u8; 3],
    pub bell_color: Option<[u8; 3]>,
}

impl Default for AccessorySpec {
    fn default() -> Self {
        Self {
            kind: AccessoryKind::Collar,
            color: [216, 62, 62],
            bell_color: Some([238, 198, 72]),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RigDims {
    pub head_scale: f32,
    pub head_pull: f32,
    pub skull: [f32; 3],
    pub thigh: f32,
    pub shin: f32,
    pub upper: f32,
    pub fore: f32,
    pub body_drop: f32,
    #[serde(default = "default_one")]
    pub spine_scale: f32,
    #[serde(default = "default_one")]
    pub chest_width: f32,
    #[serde(default = "default_one")]
    pub pelvis_width: f32,
    #[serde(default = "default_one")]
    pub leg_stance: f32,
    pub body_pelvis: [f32; 2],
    pub body_mid: [f32; 2],
    pub body_chest: [f32; 2],
    pub body_neck: [f32; 2],
    pub leg_front: [f32; 2],
    pub leg_back: [[f32; 2]; 2],
    pub paw: f32,
    pub foot: [f32; 3],
    pub tail_n: usize,
    pub tail_len: f32,
    pub tail_r0: f32,
    pub tail_r1: f32,
    pub tail_pom_r: f32,
    pub outline: f32,
    pub ear_melt: f32,
    pub eye_az: f32,
    pub eye_el: f32,
    pub eye_r: f32,
    pub eye_w: f32,
}

impl Default for RigDims {
    fn default() -> Self {
        Self::dog_default()
    }
}

impl RigDims {
    pub fn dog_default() -> Self {
        Self {
            head_scale: 0.94,
            head_pull: 0.85,
            skull: [18.8, 16.8, 15.8],
            thigh: 11.0,
            shin: 10.6,
            upper: 10.2,
            fore: 10.2,
            body_drop: 0.0,
            spine_scale: 1.0,
            chest_width: 1.0,
            pelvis_width: 1.0,
            leg_stance: 1.0,
            body_pelvis: [12.0, 14.6],
            body_mid: [11.6, 14.2],
            body_chest: [13.2, 14.8],
            body_neck: [9.8, 11.4],
            leg_front: [8.8, 9.8],
            leg_back: [[9.4, 11.4], [9.2, 10.6]],
            paw: 7.8,
            foot: [5.6, 8.6, 7.2],
            tail_n: 6,
            tail_len: 18.0,
            tail_r0: 3.8,
            tail_r1: 2.8,
            tail_pom_r: 0.0,
            outline: 3.1,
            ear_melt: 2.2,
            eye_az: 0.50,
            eye_el: 0.24,
            eye_r: 4.3,
            eye_w: 0.95,
        }
    }

    pub fn cat_default() -> Self {
        Self {
            head_scale: 1.0,
            head_pull: 0.88,
            skull: [18.4, 16.2, 15.2],
            thigh: 11.5,
            shin: 11.5,
            upper: 10.6,
            fore: 10.6,
            body_drop: 0.0,
            spine_scale: 1.0,
            chest_width: 1.0,
            pelvis_width: 1.0,
            leg_stance: 1.0,
            body_pelvis: [11.6, 14.2],
            body_mid: [11.0, 13.8],
            body_chest: [12.2, 14.0],
            body_neck: [9.2, 10.8],
            leg_front: [7.6, 8.6],
            leg_back: [[8.8, 10.6], [8.4, 9.8]],
            paw: 6.8,
            foot: [4.8, 7.6, 6.4],
            tail_n: 12,
            tail_len: 36.0,
            tail_r0: 3.6,
            tail_r1: 2.7,
            tail_pom_r: 0.0,
            outline: 3.1,
            ear_melt: 2.4,
            eye_az: 0.48,
            eye_el: 0.16,
            eye_r: 4.4,
            eye_w: 0.95,
        }
    }
}

fn default_word() -> String {
    "WOOF".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PetSpec {
    pub id: String,
    pub name: String,
    pub species: Species,
    #[serde(default = "default_word")]
    pub word: String,
    pub toy: ToyPreference,
    pub default_style: RenderStyle,
    pub rig: RigDims,
    pub ear: EarSpec,
    pub muzzle: MuzzleSpec,
    pub tail: TailSpec,
    pub palette: CoatPalette,
    pub pattern: CoatPattern,
    pub face: FaceSpec,
    pub accessory: Option<AccessorySpec>,
    #[serde(skip)]
    pub legacy_schnauzer: bool,
}

impl Default for PetSpec {
    fn default() -> Self {
        Self::schnauzer_legacy()
    }
}

impl PetSpec {
    pub fn schnauzer_legacy() -> Self {
        Self {
            id: "schnauzer".to_string(),
            name: "雪纳瑞（灰白）".to_string(),
            species: Species::Dog,
            word: "WOOF".to_string(),
            toy: ToyPreference::HoleyBall,
            default_style: RenderStyle::Soft3d,
            rig: RigDims {
                head_scale: 0.94,
                head_pull: 0.85,
                skull: [18.8, 16.8, 15.8],
                thigh: 11.0,
                shin: 10.6,
                upper: 10.2,
                fore: 10.2,
                body_drop: 0.0,
                spine_scale: 1.0,
                chest_width: 1.0,
                pelvis_width: 1.0,
                leg_stance: 1.0,
                body_pelvis: [12.0, 14.6],
                body_mid: [11.6, 14.2],
                body_chest: [13.2, 14.8],
                body_neck: [9.8, 11.4],
                leg_front: [8.8, 9.8],
                leg_back: [[9.4, 11.4], [9.2, 10.6]],
                paw: 7.8,
                foot: [5.6, 8.6, 7.2],
                tail_n: 4,
                tail_len: 9.0,
                tail_r0: 3.6,
                tail_r1: 3.4,
                tail_pom_r: 7.2,
                outline: 3.1,
                ear_melt: 2.2,
                eye_az: 0.50,
                eye_el: 0.24,
                eye_r: 4.3,
                eye_w: 0.95,
            },
            ear: EarSpec {
                style: EarStyle::FoldedV,
                scale: 1.0,
                spread: 1.0,
                tilt_out: 0.0,
                tip_roundness: 0.5,
                thickness: 1.0,
                ear_tufts: false,
                inner_color: None,
                tip_color: None,
            },
            muzzle: MuzzleSpec {
                style: MuzzleStyle::BoxyBeard,
                length: 1.0,
                brow_prominence: 0.65,
                snout_width: 1.0,
                snout_height: 1.0,
                cheek_fullness: 1.0,
                jaw_depth: 1.0,
                flew_lip: false,
                nose_fold: false,
                color: [250, 249, 246],
                bridge_color: Some([66, 70, 78]),
                nose_color: [22, 19, 18],
                nose_scale: 1.0,
                whiskers: false,
            },
            tail: TailSpec {
                style: TailStyle::Pom,
                tip_color: None,
            },
            palette: CoatPalette {
                primary: [122, 126, 134],
                primary_light: Some([166, 170, 178]),
                primary_dark: Some([98, 102, 110]),
                secondary: [250, 249, 246],
                accent: Some([60, 64, 72]),
                sticker: [246, 246, 243],
                ink: [34, 34, 38],
                mouth: [164, 52, 68],
            },
            pattern: CoatPattern {
                kind: PatternKind::SocksAndChest,
                sock_height_front: 0.40,
                sock_height_back: 0.46,
                chest_ruff: true,
                belly_light: true,
                face_mask: FaceMask::EyeMask,
                spots: Vec::new(),
            },
            face: FaceSpec {
                eye_left: [34, 28, 26],
                eye_right: [34, 28, 26],
                eye_iris_glow: Some([126, 78, 42]),
                cat_slit_pupil: false,
                eyebrows: BrowStyle::BushyBar,
                brow_color: [248, 247, 244],
                eyelashes: true,
                cheek_blush: None,
            },
            accessory: None,
            legacy_schnauzer: true,
        }
    }

    pub fn from_preset(pet: PetId) -> Self {
        match pet {
            PetId::Schnauzer => Self::schnauzer_legacy(),
            PetId::CustomDog => {
                let mut s = Self::schnauzer_legacy();
                s.legacy_schnauzer = false;
                s
            }
            PetId::CustomCat => Self {
                id: "custom_cat".to_string(),
                name: "定制小猫".to_string(),
                species: Species::Cat,
                word: "MEOW".to_string(),
                toy: ToyPreference::Yarn,
                default_style: RenderStyle::Soft3d,
                rig: RigDims::cat_default(),
                ear: EarSpec {
                    style: EarStyle::PointedCat,
                    scale: 1.0,
                    spread: 1.0,
                    tilt_out: 0.0,
                    tip_roundness: 0.25,
                    thickness: 1.0,
                    ear_tufts: false,
                    inner_color: Some([238, 178, 178]),
                    tip_color: None,
                },
                muzzle: MuzzleSpec {
                    style: MuzzleStyle::CatShort,
                    length: 1.0,
                    brow_prominence: 0.0,
                    snout_width: 1.0,
                    snout_height: 1.0,
                    cheek_fullness: 1.0,
                    jaw_depth: 1.0,
                    flew_lip: false,
                    nose_fold: false,
                    color: [250, 246, 238],
                    bridge_color: None,
                    nose_color: [226, 134, 146],
                    nose_scale: 1.0,
                    whiskers: true,
                },
                tail: TailSpec {
                    style: TailStyle::CatLong,
                    tip_color: None,
                },
                palette: CoatPalette::default(),
                pattern: CoatPattern::default(),
                face: FaceSpec {
                    eye_left: [72, 138, 86],
                    eye_right: [72, 138, 86],
                    eye_iris_glow: Some([178, 214, 118]),
                    cat_slit_pupil: true,
                    eyebrows: BrowStyle::None,
                    brow_color: [250, 246, 238],
                    eyelashes: false,
                    cheek_blush: Some([244, 168, 168]),
                },
                accessory: None,
                legacy_schnauzer: false,
            },
        }
    }

    pub fn from_json_str(raw: &str) -> Result<Self, String> {
        let mut spec: PetSpec =
            serde_json::from_str(raw).map_err(|e| format!("failed to parse pet spec JSON: {e}"))?;
        spec.legacy_schnauzer = false;
        spec.validate()?;
        Ok(spec)
    }

    pub fn load_from_file(path: &Path) -> Result<Self, String> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
        Self::from_json_str(&raw)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.id.trim().is_empty() {
            return Err("spec.id must not be empty".to_string());
        }
        if self.name.trim().is_empty() {
            return Err("spec.name must not be empty".to_string());
        }
        let r = &self.rig;
        let check_pos = |name: &str, v: f32| -> Result<(), String> {
            if !v.is_finite() || v <= 0.0 {
                Err(format!("spec.rig.{name} must be finite and > 0 (got {v})"))
            } else {
                Ok(())
            }
        };
        check_pos("head_scale", r.head_scale)?;
        check_pos("head_pull", r.head_pull)?;
        for (i, &v) in r.skull.iter().enumerate() {
            check_pos(&format!("skull[{i}]"), v)?;
        }
        check_pos("thigh", r.thigh)?;
        check_pos("shin", r.shin)?;
        check_pos("upper", r.upper)?;
        check_pos("fore", r.fore)?;
        if !r.body_drop.is_finite() || r.body_drop < 0.0 || r.body_drop > 12.0 {
            return Err(format!("spec.rig.body_drop must be in 0..=12 (got {})", r.body_drop));
        }
        let check_range = |name: &str, v: f32, lo: f32, hi: f32| -> Result<(), String> {
            if !v.is_finite() || v < lo || v > hi {
                Err(format!("{name} must be in {lo}..={hi} (got {v})"))
            } else {
                Ok(())
            }
        };
        check_range("spec.rig.spine_scale", r.spine_scale, 0.75, 1.40)?;
        check_range("spec.rig.chest_width", r.chest_width, 0.75, 1.45)?;
        check_range("spec.rig.pelvis_width", r.pelvis_width, 0.75, 1.45)?;
        check_range("spec.rig.leg_stance", r.leg_stance, 0.75, 1.40)?;
        check_range("spec.ear.tilt_out", self.ear.tilt_out, -0.4, 0.85)?;
        check_range("spec.ear.tip_roundness", self.ear.tip_roundness, 0.0, 1.0)?;
        check_range("spec.ear.thickness", self.ear.thickness, 0.5, 1.8)?;
        check_range("spec.muzzle.brow_prominence", self.muzzle.brow_prominence, 0.0, 1.5)?;
        check_range("spec.muzzle.snout_width", self.muzzle.snout_width, 0.5, 1.6)?;
        check_range("spec.muzzle.snout_height", self.muzzle.snout_height, 0.5, 1.6)?;
        check_range("spec.muzzle.cheek_fullness", self.muzzle.cheek_fullness, 0.5, 1.6)?;
        check_range("spec.muzzle.jaw_depth", self.muzzle.jaw_depth, 0.5, 1.6)?;
        check_pos("paw", r.paw)?;
        for (i, &v) in r.foot.iter().enumerate() {
            check_pos(&format!("foot[{i}]"), v)?;
        }
        if !(1..=20).contains(&r.tail_n) {
            return Err(format!("spec.rig.tail_n must be in 1..=20 (got {})", r.tail_n));
        }
        check_pos("tail_len", r.tail_len)?;
        check_pos("tail_r0", r.tail_r0)?;
        check_pos("tail_r1", r.tail_r1)?;
        if !r.tail_pom_r.is_finite() || r.tail_pom_r < 0.0 {
            return Err("spec.rig.tail_pom_r must be finite and >= 0".to_string());
        }
        check_pos("outline", r.outline)?;
        check_pos("ear_melt", r.ear_melt)?;
        check_pos("eye_r", r.eye_r)?;
        check_pos("eye_w", r.eye_w)?;
        if !self.ear.scale.is_finite() || self.ear.scale <= 0.0 || self.ear.scale > 2.2 {
            return Err("spec.ear.scale must be in (0, 2.2]".to_string());
        }
        if !self.ear.spread.is_finite() || self.ear.spread < 0.4 || self.ear.spread > 1.8 {
            return Err("spec.ear.spread must be in [0.4, 1.8]".to_string());
        }
        if !(0.0..=1.0).contains(&self.pattern.sock_height_front)
            || !(0.0..=1.0).contains(&self.pattern.sock_height_back)
        {
            return Err("spec.pattern sock heights must be in 0.0..=1.0".to_string());
        }
        if self.pattern.spots.len() > 8 {
            return Err("spec.pattern.spots supports at most 8 spots".to_string());
        }
        for (i, sp) in self.pattern.spots.iter().enumerate() {
            if !sp.radius.is_finite() || sp.radius <= 0.0 {
                return Err(format!("spec.pattern.spots[{i}].radius must be > 0"));
            }
            if !sp.softness.is_finite() || !(0.0..=1.0).contains(&sp.softness) {
                return Err(format!("spec.pattern.spots[{i}].softness must be in 0.0..=1.0"));
            }
        }
        Ok(())
    }

    pub const fn runtime_pet_id(&self) -> PetId {
        if self.legacy_schnauzer {
            PetId::Schnauzer
        } else {
            self.species.runtime_pet_id()
        }
    }

    pub fn resolved_toy(&self) -> ToyKind {
        match self.toy {
            ToyPreference::Auto => {
                if self.species.is_dog() {
                    ToyKind::HoleyBall
                } else {
                    ToyKind::Yarn
                }
            }
            ToyPreference::HoleyBall => ToyKind::HoleyBall,
            ToyPreference::TennisBall => ToyKind::TennisBall,
            ToyPreference::Yarn => ToyKind::Yarn,
        }
    }

    pub fn to_profile(&self) -> PetProfile {
        if self.legacy_schnauzer {
            return PetId::Schnauzer.profile();
        }
        let r = &self.rig;
        let stripe = if self.pattern.kind == PatternKind::Tabby {
            Some(self.palette.accent.unwrap_or_else(|| self.palette.resolved_dark()))
        } else {
            None
        };
        let furnish = if self.species.is_dog() {
            Some(self.palette.secondary)
        } else {
            None
        };
        let tail_pom_r = match self.tail.style {
            TailStyle::Pom => r.tail_pom_r.max(r.tail_r1 * 1.9),
            _ => 0.0,
        };
        let word: &'static str = if self.word.is_empty() {
            if self.species.is_dog() { "WOOF" } else { "MEOW" }
        } else if self.word.eq_ignore_ascii_case("WOOF") {
            "WOOF"
        } else if self.word.eq_ignore_ascii_case("MEOW") {
            "MEOW"
        } else if self.species.is_dog() {
            "WOOF"
        } else {
            "MEOW"
        };
        let (spin_el, spin_r, spoke_l, spoke_w) = if self.species.is_dog() {
            (0.99, 7.2, 5.2, 3.4)
        } else {
            (0.94, 7.0, 5.0, 3.2)
        };
        PetProfile {
            fur: self.palette.primary,
            sticker: self.palette.sticker,
            rim: self.palette.ink,
            eye: self.face.eye_left,
            lid: self.palette.ink,
            pupil: if self.species.is_dog() {
                Some([20, 17, 16])
            } else {
                None
            },
            spin: [[255, 255, 255], [64, 65, 70]],
            stripe,
            mouth: self.palette.mouth,
            word,
            head_scale: r.head_scale,
            head_pull: r.head_pull,
            skull: r.skull,
            thigh: r.thigh,
            shin: r.shin,
            upper: r.upper,
            fore: r.fore,
            tail_n: r.tail_n,
            tail_len: r.tail_len,
            tail_r0: r.tail_r0,
            tail_r1: r.tail_r1,
            outline: r.outline,
            ear_melt: r.ear_melt,
            eye_az: r.eye_az,
            eye_el: r.eye_el,
            eye_r: r.eye_r,
            eye_w: r.eye_w,
            spin_el,
            spin_r,
            spoke_l,
            spoke_w,
            body_pelvis: r.body_pelvis,
            body_mid: r.body_mid,
            body_chest: r.body_chest,
            body_neck: r.body_neck,
            leg_front: r.leg_front,
            leg_back: r.leg_back,
            paw: r.paw,
            foot: r.foot,
            furnish,
            folded_ears: matches!(self.ear.style, EarStyle::FoldedV | EarStyle::FoldedCat),
            muzzle: match self.muzzle.style {
                MuzzleStyle::CatShort => 0.0,
                _ => self.muzzle.length.max(0.1),
            },
            tail_pom_r,
            ink: Some(self.palette.ink),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_schnauzer_spec_validates_and_matches_profile() {
        let spec = PetSpec::schnauzer_legacy();
        spec.validate().expect("legacy schnauzer valid");
        let prof = spec.to_profile();
        let orig = PetId::Schnauzer.profile();
        assert_eq!(prof.fur, orig.fur);
        assert_eq!(prof.skull, orig.skull);
        assert_eq!(prof.tail_n, orig.tail_n);
        assert_eq!(spec.resolved_toy(), ToyKind::HoleyBall);
    }

    #[test]
    fn invalid_spec_fails_validation() {
        let bad = r#"{"id":"","name":"Bad","rig":{"tail_n":0}}"#;
        assert!(PetSpec::from_json_str(bad).is_err());
        let bad_spine = r#"{"id":"x","name":"X","rig":{"spine_scale":2.5}}"#;
        assert!(PetSpec::from_json_str(bad_spine).is_err());
        let bad_tilt = r#"{"id":"x","name":"X","ear":{"tilt_out":1.5}}"#;
        assert!(PetSpec::from_json_str(bad_tilt).is_err());
    }

    #[test]
    fn minimal_json_uses_clean_defaults() {
        let raw = r#"{
            "id": "demo_dog",
            "name": "Demo",
            "species": "dog",
            "default_style": "lineart"
        }"#;
        let spec = PetSpec::from_json_str(raw).expect("minimal json parses");
        assert!(!spec.legacy_schnauzer);
        assert_eq!(spec.default_style, RenderStyle::LineArt);
        assert_eq!(spec.runtime_pet_id(), PetId::CustomDog);
    }
}
