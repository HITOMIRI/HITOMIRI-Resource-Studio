use crate::{
    Result, audio,
    catalogue::catalogue,
    packs::{PackBuilder, unpack},
    pictures::{self, NAMEPLATE, PORTRAITS, VOICE_COVER},
    project::{
        self, AudioEdit, Form, Kind, Locale, OpenProject, Picture, Project, Title, field,
        valid_segment,
    },
};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

static GUIDE: &str = include_str!("../../../docs/INSTALL.md");
type Files = BTreeMap<String, Vec<u8>>;

#[derive(Serialize)]
pub struct Issue {
    pub severity: &'static str,
    pub target: String,
    pub message: String,
}

#[derive(Default, Serialize)]
pub struct Report {
    pub files: Vec<String>,
    pub issues: Vec<Issue>,
}

impl Report {
    fn add(
        &mut self,
        severity: &'static str,
        target: impl Into<String>,
        message: impl Into<String>,
    ) {
        self.issues.push(Issue {
            severity,
            target: target.into(),
            message: message.into(),
        });
    }
    fn error(&mut self, target: impl Into<String>, message: impl Into<String>) {
        self.add("error", target, message);
    }
    fn warn(&mut self, target: impl Into<String>, message: impl Into<String>) {
        self.add("warning", target, message);
    }
    fn valid(&self) -> bool {
        !self.issues.iter().any(|item| item.severity == "error")
    }
}

fn output(root: &Path, item: &Project) -> (Report, Files) {
    let mut report = Report::default();
    let mut files = BTreeMap::new();
    if !valid_segment(&item.id) {
        report.error("id", "请输入合法的文件名或目录名");
    }
    if item.kind != Kind::Titles && item.kind != Kind::Character && item.name.trim().is_empty() {
        report.error("name", "请输入显示名称");
    }
    let base = format!("data/{}", item.kind.key());
    match item.kind {
        Kind::Hit | Kind::System => {
            let ext = if item.kind == Kind::Hit {
                "hitse"
            } else {
                "sysse"
            };
            let path = format!("{base}/{}.{ext}", item.id);
            report.files.push(path.clone());
            match PackBuilder::new(root, item) {
                Ok(mut builder) => {
                    for (key, clip) in &item.clips {
                        match builder.add(root, key, clip) {
                            Ok(true) => report.warn(key, "峰值超过满幅，导出音频会削波"),
                            Ok(false) => {}
                            Err(error) => report.error(key, error.to_string()),
                        }
                    }
                    if report.valid() {
                        match builder.finish() {
                            Ok(data) => {
                                files.insert(path, data);
                            }
                            Err(error) => report.error("音效包", error.to_string()),
                        }
                    }
                }
                Err(error) => report.error("音效包", error.to_string()),
            }
        }
        Kind::Titles => {
            let path = format!("{base}/{}.txt", item.id);
            report.files.push(path.clone());
            if item.titles.is_empty() {
                report.error("称号表", "请至少添加一条称号");
            }
            let mut ids = HashSet::new();
            let mut lines = String::new();
            for (index, entry) in item.titles.iter().enumerate() {
                let row = format!("title:{}", index + 1);
                if entry.id.trim().is_empty() || !field(&entry.id) || !ids.insert(&entry.id) {
                    report.error(format!("{row}:id"), "称号 ID 为空、重复或含制表符／换行");
                }
                if entry.text.trim().is_empty() || !field(&entry.text) {
                    report.error(format!("{row}:text"), "称号为空或含制表符／换行");
                }
                if !field(&entry.description) {
                    report.error(format!("{row}:description"), "说明含制表符或换行");
                }
                if entry.rarity > 6 {
                    report.error(format!("{row}:rarity"), "稀有度须在 0–6 之间");
                }
                if entry.text.chars().count() > 22 {
                    report.warn(format!("{row}:text"), "请用名牌预览检查长称号");
                }
                lines.push_str(&format!(
                    "{}\t{}\t{}\t{}\n",
                    entry.id, entry.rarity, entry.text, entry.description
                ));
            }
            files.insert(path, lines.into_bytes());
        }
        Kind::Nameplate => {
            let folder = format!("{base}/{}", item.id);
            json_output(
                &mut report,
                &mut files,
                format!("{folder}/meta.json"),
                json!({"name": item.name.trim()}),
            );
            picture_output(
                root,
                &mut report,
                &mut files,
                format!("{folder}/image.png"),
                "cover",
                item.cover.as_ref(),
                NAMEPLATE,
                true,
            );
        }
        Kind::Character => {
            let folder = format!("{base}/{}/{}", item.category, item.id);
            if !valid_segment(&item.category) || !field(&item.category) {
                report.error("category", "分类不能用作文件夹名");
            }
            if !field(&item.default_skill) {
                report.error("defaultSkill", "技能 ID 含制表符或换行");
            }
            if item.forms.is_empty() {
                report.error("形态", "请至少添加一个形态");
            }
            let display_category = if item.display_category.is_empty() {
                &item.category
            } else {
                &item.display_category
            };
            if !field(display_category) {
                report.error("displayCategory", "分类显示名称含制表符或换行");
            }
            let mut meta = format!("Category\t{display_category}\n");
            if !item.default_skill.is_empty() {
                meta.push_str(&format!("DefSkill\t{}\n", item.default_skill));
            }
            let langs: Vec<_> = ["ja", "en", "zh-CN"]
                .into_iter()
                .filter(|tag| {
                    item.forms.iter().any(|form| {
                        form.locales.get(*tag).is_some_and(|locale| {
                            !locale.name.trim().is_empty() || !locale.illustrator.is_empty()
                        })
                    })
                })
                .collect();
            if langs.is_empty() {
                report.error("形态名称", "请至少填写一种语言的形态名称");
            }
            for lang in langs {
                meta.push_str(&format!("Lang\t{lang}\n"));
                for (index, form) in item.forms.iter().enumerate() {
                    if let Some(locale) = form.locales.get(lang).filter(|l| {
                        !l.name.trim().is_empty() && field(&l.name) && field(&l.illustrator)
                    }) {
                        meta.push_str(&format!(
                            "Variation\t{}\t{}\n",
                            locale.name, locale.illustrator
                        ));
                    } else {
                        report.error(
                            format!("form:{index}:{lang}"),
                            "已启用的语言须为每个形态填写名称，且字段中不能含制表符或换行",
                        );
                    }
                }
            }
            let path = format!("{folder}/meta.txt");
            report.files.push(path.clone());
            files.insert(path, meta.into_bytes());
            for (index, form) in item.forms.iter().enumerate() {
                for (key, size) in PORTRAITS {
                    picture_output(
                        root,
                        &mut report,
                        &mut files,
                        format!("{folder}/image_{index}_{key}.png"),
                        &format!("form:{index}:{key}"),
                        form.pictures.get(key),
                        size,
                        true,
                    );
                }
            }
        }
        Kind::Voice => {
            let folder = format!("{base}/{}", item.id);
            if !(0.01..=4.0).contains(&item.voice_volume) {
                report.error("voiceVolume", "语音包音量应在 0.01–4 之间");
            }
            let mut meta = json!({"common":{"arc": false, "has_long_voice": item.long_voice, "volume": item.voice_volume}});
            let mut written_locale = false;
            for tag in ["ja", "en", "zh-CN"] {
                if let Some(locale) = item.locales.get(tag).filter(|locale| {
                    !locale.name.trim().is_empty()
                        || !locale.description.is_empty()
                        || !locale.notice.is_empty()
                }) {
                    meta[tag] = json!({"name": if locale.name.trim().is_empty() { &item.name } else { &locale.name },
                        "description": locale.description, "notice": locale.notice});
                    written_locale = true;
                }
            }
            if !written_locale {
                meta["ja"] = json!({"name": item.name});
            }
            json_output(&mut report, &mut files, format!("{folder}/meta.json"), meta);
            picture_output(
                root,
                &mut report,
                &mut files,
                format!("{folder}/image.png"),
                "cover",
                item.cover.as_ref(),
                VOICE_COVER,
                false,
            );
            let set = catalogue();
            let mut unique = HashSet::new();
            for (key, clip) in &item.clips {
                let base_key = key.strip_suffix("_long").unwrap_or(key);
                if !set.voice.iter().any(|slot| slot.id == base_key) {
                    report.warn(key, "已保留此音频文件，当前基线未确认它有播放入口");
                } else if key.ends_with("_long") && !item.long_voice {
                    report.warn(key, "请启用长语音，否则此槽不会播放");
                }
                if !valid_segment(key) || !unique.insert(key.to_lowercase()) {
                    report.error(key, "语音文件名无效或重复");
                    continue;
                }
                let path = format!("{folder}/{key}.wav");
                report.files.push(path.clone());
                match audio::render(root, clip, None) {
                    Ok(rendered) => {
                        if rendered.clipped {
                            report.warn(key, "峰值超过满幅，导出音频会削波");
                        }
                        files.insert(path, rendered.bytes);
                    }
                    Err(error) => report.error(key, error.to_string()),
                }
            }
            if item.clips.is_empty() {
                report.warn("语音包", "此语音包没有音频，装备后为静音");
            }
        }
    }
    report.files.push("INSTALL.md".into());
    files.insert("INSTALL.md".into(), GUIDE.as_bytes().to_vec());
    (report, files)
}

fn json_output(report: &mut Report, files: &mut Files, path: String, value: Value) {
    report.files.push(path.clone());
    files.insert(path, serde_json::to_vec_pretty(&value).expect("JSON value"));
}

fn picture_output(
    root: &Path,
    report: &mut Report,
    files: &mut Files,
    path: String,
    target: &str,
    image: Option<&Picture>,
    size: (u32, u32),
    required: bool,
) {
    if let Some(edit) = image {
        report.files.push(path.clone());
        match pictures::render(root, edit, size) {
            Ok(bytes) => {
                if edit.original_size {
                    if let Ok(decoded) = pictures::decode(&bytes) {
                        if (decoded.width(), decoded.height()) != size {
                            report.warn(
                                target,
                                format!(
                                    "原图尺寸与参考尺寸 {}×{} 不同，请检查游戏预览",
                                    size.0, size.1
                                ),
                            );
                        }
                    }
                }
                files.insert(path, bytes);
            }
            Err(error) => report.error(target, error.to_string()),
        }
    } else if required {
        report.files.push(path);
        report.error(target, "请添加图片");
    }
}

pub fn inspect(root: &Path, project: &Project) -> Report {
    output(root, project).0
}

pub fn export(root: &Path, parent: &Path, project: &Project) -> Result<PathBuf> {
    let (report, files) = output(root, project);
    if !report.valid() {
        return Err(report
            .issues
            .iter()
            .find(|issue| issue.severity == "error")
            .map(|issue| format!("{} · {}", issue.target, issue.message))
            .unwrap()
            .into());
    }
    let staging = tempfile::tempdir_in(parent)?;
    for (path, bytes) in files {
        let target = staging.path().join(path);
        fs::create_dir_all(target.parent().expect("generated output path"))?;
        fs::write(target, bytes)?;
    }
    project::unique_publish(staging.path(), parent, &format!("{}-export", project.id))
}

pub fn import(parent: &Path, source: &Path, kind: Kind) -> Result<OpenProject> {
    let staging = tempfile::tempdir_in(parent)?;
    fs::create_dir(staging.path().join("assets"))?;
    let project = match kind {
        Kind::Hit | Kind::System => unpack(staging.path(), source, kind)?,
        Kind::Titles => import_titles(source)?,
        Kind::Character => import_character(staging.path(), source)?,
        Kind::Nameplate => import_nameplate(staging.path(), source)?,
        Kind::Voice => import_voice(staging.path(), source)?,
    };
    project::save(staging.path(), &project)?;
    let root = project::unique_publish(staging.path(), parent, &project.id)?;
    Ok(OpenProject { root, project })
}

fn name_of(source: &Path) -> Result<String> {
    Ok(source
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("缺少资源名称")?
        .into())
}

fn read_text(file: &Path) -> Result<String> {
    let raw = fs::read(file)?;
    if let Some(bytes) = raw
        .strip_prefix(&[0xff, 0xfe])
        .or_else(|| raw.strip_prefix(&[0xfe, 0xff]))
    {
        if bytes.len() % 2 != 0 {
            return Err("UTF-16 文本结尾不完整".into());
        }
        let words: Vec<_> = bytes
            .chunks_exact(2)
            .map(|pair| {
                let word = [pair[0], pair[1]];
                if raw[0] == 0xff {
                    u16::from_le_bytes(word)
                } else {
                    u16::from_be_bytes(word)
                }
            })
            .collect();
        return Ok(String::from_utf16(&words)?);
    }
    Ok(String::from_utf8(raw)?
        .trim_start_matches('\u{feff}')
        .to_owned())
}

fn import_titles(source: &Path) -> Result<Project> {
    let id = source
        .file_stem()
        .and_then(|value| value.to_str())
        .ok_or("无法识别称号表文件名")?
        .to_owned();
    let mut project = Project::new(Kind::Titles, id.clone(), id);
    project.titles.clear();
    for (index, line) in read_text(source)?.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let fields: Vec<_> = line.split('\t').collect();
        if fields.len() < 3 {
            return Err(format!("第 {} 行缺少制表符分隔的称号字段", index + 1).into());
        }
        let rarity = fields[1]
            .parse::<u8>()
            .map_err(|_| format!("第 {} 行的稀有度无效", index + 1))?;
        project.titles.push(Title {
            id: fields[0].into(),
            rarity,
            text: fields[2].into(),
            description: fields.get(3).copied().unwrap_or("-").into(),
        });
    }
    Ok(project)
}

fn load_picture(root: &Path, path: &Path) -> Result<Picture> {
    Ok(Picture {
        asset: project::add_asset(root, path, false)?,
        original_size: true,
        ..Default::default()
    })
}

fn language(code: &str) -> &str {
    match code {
        "ja" | "ja-JP" => "ja",
        "en" | "en-US" => "en",
        "zh" | "zh-CN" => "zh-CN",
        _ => "ja",
    }
}

fn import_character(root: &Path, source: &Path) -> Result<Project> {
    let id = name_of(source)?;
    let mut project = Project::new(Kind::Character, id.clone(), id);
    project.category = source
        .parent()
        .map(name_of)
        .transpose()?
        .unwrap_or_else(|| "Custom".into());
    if source.join("data.arc").is_file() {
        return Err("此版本支持 PNG 角色目录，请先将旧版 data.arc 转为 PNG".into());
    }
    let mut locales: BTreeMap<String, Vec<Locale>> = BTreeMap::new();
    if source.join("meta.txt").is_file() {
        let mut lang = "ja".to_owned();
        for line in read_text(&source.join("meta.txt"))?.lines() {
            let parts = line.split('\t').collect::<Vec<_>>();
            match parts.as_slice() {
                ["Lang", tag, ..] => lang = language(tag).into(),
                ["Variation", name, artist, ..] => {
                    locales.entry(lang.clone()).or_default().push(Locale {
                        name: (*name).into(),
                        illustrator: (*artist).into(),
                        ..Default::default()
                    })
                }
                ["Category", name, ..] => project.display_category = (*name).into(),
                ["DefSkill", id, ..] => project.default_skill = (*id).into(),
                _ => {}
            }
        }
    } else if source.join("meta.json").is_file() {
        let data: Value = serde_json::from_str(&read_text(&source.join("meta.json"))?)?;
        locales.insert(
            "ja".into(),
            vec![Locale {
                name: data["meta"]["name"].as_str().unwrap_or(&project.id).into(),
                illustrator: data["meta"]["illustrator"].as_str().unwrap_or("").into(),
                ..Default::default()
            }],
        );
    }
    if locales.is_empty() {
        locales.insert(
            "ja".into(),
            vec![Locale {
                name: project.id.clone(),
                ..Default::default()
            }],
        );
    }
    let max = locales.values().map(Vec::len).max().unwrap_or(1);
    project.forms = vec![Form::default(); max];
    for (language, entries) in locales {
        for (index, locale) in entries.into_iter().enumerate() {
            if index == 0 && language == "ja" {
                project.name = locale.name.clone();
            }
            project.forms[index]
                .locales
                .insert(language.clone(), locale);
        }
    }
    for (index, form) in project.forms.iter_mut().enumerate() {
        for (key, _) in PORTRAITS {
            let path = source.join(format!("image_{index}_{key}.png"));
            if path.is_file() {
                form.pictures.insert(key.into(), load_picture(root, &path)?);
            } else if source.join(format!("dds_{index}_{key}.dds")).is_file() {
                return Err("此版本支持 PNG 角色目录，请先将 DDS 转为 PNG".into());
            }
        }
    }
    Ok(project)
}

fn import_nameplate(root: &Path, source: &Path) -> Result<Project> {
    let id = name_of(source)?;
    let name = if source.join("meta.txt").is_file() {
        let meta = read_text(&source.join("meta.txt"))?;
        meta.lines()
            .find_map(|line| line.strip_prefix("Name\t"))
            .unwrap_or(&id)
            .to_owned()
    } else {
        let meta: Value = serde_json::from_str(&read_text(&source.join("meta.json"))?)?;
        meta["name"].as_str().ok_or("名牌缺少 name 字段")?.into()
    };
    let mut project = Project::new(Kind::Nameplate, id, name);
    project.cover = Some(load_picture(root, &source.join("image.png"))?);
    Ok(project)
}

fn import_voice(root: &Path, source: &Path) -> Result<Project> {
    let id = name_of(source)?;
    let mut project = Project::new(Kind::Voice, id.clone(), id);
    let mut archive = false;
    if source.join("meta.txt").is_file() {
        let mut lang = "ja".to_owned();
        for line in read_text(&source.join("meta.txt"))?.lines() {
            let Some((key, value)) = line.split_once('\t') else {
                continue;
            };
            let enabled = matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "true" | "1" | "yes" | "y" | "enable" | "enabled"
            );
            match key {
                "Version" if value.trim() != "1" => return Err("仅支持 v1 语音包".into()),
                "Volume" => project.voice_volume = value.trim().parse()?,
                "Arc" => archive = enabled,
                "LongVoice" => project.long_voice = enabled,
                "Lang" => lang = language(value).into(),
                "Name" => project.locales.entry(lang.clone()).or_default().name = value.into(),
                "Notice" => {
                    project.locales.entry(lang.clone()).or_default().notice =
                        value.replace("$n$", "\n")
                }
                "Desc" => {
                    project.locales.entry(lang.clone()).or_default().description =
                        value.replace("$n$", "\n")
                }
                _ => {}
            }
        }
    } else {
        let meta: Value = serde_json::from_str(&read_text(&source.join("meta.json"))?)?;
        archive = meta["common"]["arc"].as_bool().unwrap_or(false);
        project.long_voice = meta["common"]["has_long_voice"].as_bool().unwrap_or(false);
        project.voice_volume = meta["common"]["volume"]
            .as_f64()
            .filter(|value| *value > 0.0)
            .unwrap_or(1.0) as f32;
        for tag in ["ja", "en", "zh-CN", "zh"] {
            let info = &meta[tag];
            if info.is_object() {
                project
                    .locales
                    .entry(language(tag).into())
                    .or_insert_with(|| Locale {
                        name: info["name"].as_str().unwrap_or("").into(),
                        description: info["description"].as_str().unwrap_or("").into(),
                        notice: info["notice"].as_str().unwrap_or("").into(),
                        ..Default::default()
                    });
            }
        }
    }
    if archive && source.join("data.arc").is_file() {
        return Err("此版本支持 WAV 语音目录，请先将旧版 data.arc 转为 WAV".into());
    }
    if let Some(locale) = ["ja", "en", "zh-CN"].iter().find_map(|tag| {
        project
            .locales
            .get(*tag)
            .filter(|locale| !locale.name.trim().is_empty())
    }) {
        project.name = locale.name.clone();
    }
    if source.join("image.png").is_file() {
        project.cover = Some(load_picture(root, &source.join("image.png"))?);
    }
    for file in fs::read_dir(source)? {
        let path = file?.path();
        if path.is_file()
            && path
                .extension()
                .and_then(|name| name.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"))
        {
            let key = path
                .file_stem()
                .and_then(|name| name.to_str())
                .ok_or("语音文件名无效")?;
            let asset = project::add_asset(root, &path, true)
                .map_err(|error| format!("{key} · {error}"))?;
            project.clips.insert(
                key.into(),
                AudioEdit {
                    asset,
                    preserve_rate: true,
                    ..Default::default()
                },
            );
        }
    }
    Ok(project)
}
