use crate::Result;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Hit,
    System,
    Character,
    Titles,
    Nameplate,
    Voice,
}

impl Kind {
    pub fn key(self) -> &'static str {
        match self {
            Self::Hit => "hitsounds",
            Self::System => "systemsounds",
            Self::Character => "characters",
            Self::Titles => "titles",
            Self::Nameplate => "nameplates",
            Self::Voice => "voices",
        }
    }

    pub fn sound_pack_limit(self) -> Option<u32> {
        match self {
            Self::Hit => Some(10),
            Self::System => Some(15),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AudioEdit {
    pub asset: String,
    pub trim_start: f64,
    pub trim_end: Option<f64>,
    pub gain_db: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cue_gain: Option<f64>,
    pub loop_frames: Option<[u32; 2]>,
    pub loop_start_ms: Option<u32>,
    pub preserve_rate: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Picture {
    pub asset: String,
    pub zoom: f64,
    pub x: f64,
    pub y: f64,
    pub original_size: bool,
}

impl Default for Picture {
    fn default() -> Self {
        Self {
            asset: String::new(),
            zoom: 1.0,
            x: 0.0,
            y: 0.0,
            original_size: false,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, Default)]
#[serde(default)]
pub struct Locale {
    pub name: String,
    pub illustrator: String,
    pub description: String,
    pub notice: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, Default)]
#[serde(default)]
pub struct Form {
    pub locales: BTreeMap<String, Locale>,
    pub pictures: BTreeMap<String, Picture>,
}

#[derive(Clone, Debug, Deserialize, Serialize, Default)]
#[serde(default)]
pub struct Title {
    pub id: String,
    pub rarity: u8,
    pub text: String,
    pub description: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub schema_version: u32,
    pub kind: Kind,
    pub id: String,
    pub name: String,
    pub format_version: u8,
    pub category: String,
    #[serde(default)]
    pub display_category: String,
    pub default_skill: String,
    pub clips: BTreeMap<String, AudioEdit>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pack_extras: BTreeMap<String, String>,
    pub cover: Option<Picture>,
    pub forms: Vec<Form>,
    pub titles: Vec<Title>,
    pub locales: BTreeMap<String, Locale>,
    pub voice_volume: f32,
    pub long_voice: bool,
}

impl Project {
    pub fn new(kind: Kind, id: String, name: String) -> Self {
        let mut project = Self {
            schema_version: 1,
            kind,
            id,
            name,
            format_version: if kind == Kind::Hit { 2 } else { 1 },
            category: "Custom".into(),
            display_category: String::new(),
            default_skill: String::new(),
            clips: BTreeMap::new(),
            pack_extras: BTreeMap::new(),
            cover: None,
            forms: Vec::new(),
            titles: Vec::new(),
            locales: BTreeMap::new(),
            voice_volume: 1.0,
            long_voice: false,
        };
        if kind == Kind::Character {
            project.forms.push(Form::default());
        }
        if kind == Kind::Titles {
            project.titles.push(Title::default());
        }
        project
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub struct OpenProject {
    pub root: PathBuf,
    pub project: Project,
}

pub fn valid_segment(value: &str) -> bool {
    let device = value
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    !value.is_empty()
        && value.encode_utf16().count() <= 128
        && value.trim() == value
        && !value.ends_with('.')
        && !value
            .chars()
            .any(|ch| ch.is_control() || "<>:\"/\\|?*".contains(ch))
        && !matches!(
            device.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
        && !["COM", "LPT"].iter().any(|prefix| {
            device.strip_prefix(prefix).is_some_and(|suffix| {
                matches!(
                    suffix,
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        })
}

pub fn field(value: &str) -> bool {
    !value
        .chars()
        .any(|ch| matches!(ch, '\t' | '\r' | '\n' | '\0'))
}

pub fn unique_publish(staging: &Path, parent: &Path, id: &str) -> Result<PathBuf> {
    if !valid_segment(id) {
        return Err("名称不能作为文件夹名".into());
    }
    for n in 1..=999 {
        let name = if n == 1 {
            id.to_owned()
        } else {
            format!("{id}-{n}")
        };
        let dest = parent.join(name);
        if dest.exists() {
            continue;
        }
        match fs::rename(staging, &dest) {
            Ok(()) => return Ok(dest),
            Err(_) if dest.exists() => continue,
            Err(error) => return Err(error.into()),
        }
    }
    Err("已有太多同名目录，请选择其他位置".into())
}

pub fn create(parent: &Path, project: Project) -> Result<OpenProject> {
    let temporary = tempfile::tempdir_in(parent)?;
    fs::create_dir(temporary.path().join("assets"))?;
    save(temporary.path(), &project)?;
    let root = unique_publish(temporary.path(), parent, &project.id)?;
    Ok(OpenProject { root, project })
}

pub fn load(root: &Path) -> Result<OpenProject> {
    let root = if root.is_file() {
        root.parent().ok_or("缺少工程目录")?
    } else {
        root
    };
    let content = fs::read(root.join("project.json"))?;
    let version: serde_json::Value = serde_json::from_slice(&content)?;
    if version["schemaVersion"] != 1 {
        return Err("此工程版本无法读取".into());
    }
    let project = serde_json::from_slice(&content)?;
    Ok(OpenProject {
        root: root.to_owned(),
        project,
    })
}

pub fn save(root: &Path, project: &Project) -> Result<()> {
    if project.schema_version != 1 {
        return Err("此工程版本无法保存".into());
    }
    let mut file = tempfile::NamedTempFile::new_in(root)?;
    serde_json::to_writer_pretty(&mut file, project)?;
    file.write_all(b"\n")?;
    file.as_file().sync_all()?;
    file.persist(root.join("project.json"))?;
    Ok(())
}

pub fn asset_path(root: &Path, key: &str) -> Result<PathBuf> {
    if !valid_segment(key) {
        return Err("无效的素材引用".into());
    }
    let folder = root
        .join("assets")
        .canonicalize()
        .map_err(|_| "工程中的 assets 目录缺失")?;
    if !folder.starts_with(root.canonicalize()?) {
        return Err("素材目录不在工程内".into());
    }
    let path = folder
        .join(key)
        .canonicalize()
        .map_err(|_| "找不到工程素材")?;
    if !path.starts_with(&folder) || !path.is_file() {
        return Err("素材不在工程内".into());
    }
    Ok(path)
}

pub fn put_asset(root: &Path, extension: &str, bytes: &[u8]) -> Result<String> {
    if !extension.bytes().all(|c| c.is_ascii_alphanumeric()) {
        return Err("无效的素材扩展名".into());
    }
    let key = format!(
        "{:x}.{}",
        Sha256::digest(bytes),
        extension.to_ascii_lowercase()
    );
    let folder = root.join("assets");
    if !folder.canonicalize()?.starts_with(root.canonicalize()?) {
        return Err("素材目录不在工程内".into());
    }
    let target = folder.join(&key);
    if !target.exists() {
        let mut file = tempfile::NamedTempFile::new_in(&folder)?;
        file.write_all(bytes)?;
        if let Err(error) = file.persist_noclobber(&target) {
            if error.error.kind() != std::io::ErrorKind::AlreadyExists {
                return Err(error.into());
            }
        }
    }
    Ok(key)
}

pub fn add_asset(root: &Path, source: &Path, audio: bool) -> Result<String> {
    let ext = source
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let supported = if audio {
        ["wav", "mp3", "ogg"].contains(&ext.as_str())
    } else {
        ["png", "jpg", "jpeg"].contains(&ext.as_str())
    };
    if !supported {
        return Err(if audio {
            "请选择 WAV、MP3 或 OGG 文件"
        } else {
            "请选择 PNG 或 JPEG 文件"
        }
        .into());
    }
    if source.metadata()?.len() > 128 * 1024 * 1024 {
        return Err("源文件超过 128 MiB".into());
    }
    let bytes = fs::read(source)?;
    if audio {
        crate::audio::decode(&bytes, &ext)?;
    } else {
        crate::pictures::decode(&bytes)?;
    }
    put_asset(root, &ext, &bytes)
}
