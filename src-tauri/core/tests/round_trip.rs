#[path = "../examples/support/mod.rs"]
mod support;

use serde_json::Value;
use std::{
    fs,
    io::{Cursor, Read},
};
use studio_core::{
    Result, audio, contents, pictures,
    project::{self, AudioEdit, Kind},
};
use zip::ZipArchive;

#[test]
fn clip_status_and_export_warn_only_above_full_scale() -> Result<()> {
    let scratch = tempfile::tempdir()?;
    let mut opened = support::studio_example(scratch.path(), Kind::System)?;
    let source = audio::encode(&audio::Pcm {
        rate: 48_000,
        channels: 2,
        samples: vec![0.0, -1.0, 0.0, -0.25],
    })?;
    let asset = project::put_asset(&opened.root, "wav", &source)?;
    let mut edit = AudioEdit {
        asset,
        ..Default::default()
    };
    let mut peak = None;
    for (gain_db, clipped) in [(0.0, false), (0.5, true), (-0.5, false)] {
        edit.gain_db = gain_db;
        let status = audio::clip_status(&opened.root, &edit, 15, peak)?;
        assert_eq!(status.clipped, clipped, "list, {gain_db} dB");
        assert_eq!(
            audio::wave_info(&opened.root, &edit)?.clipped,
            clipped,
            "waveform, {gain_db} dB"
        );
        opened.project.clips.insert("touch".into(), edit.clone());
        let report = contents::inspect(&opened.root, &opened.project);
        assert_eq!(
            report
                .issues
                .iter()
                .any(|issue| issue.target == "touch" && issue.severity == "warning"),
            clipped,
            "export, {gain_db} dB"
        );
        assert!(report.issues.iter().all(|issue| issue.severity != "error"));
        peak = Some(status.peak);
    }

    edit.trim_start = 1.0 / 48_000.0;
    edit.gain_db = 0.5;
    assert!(!audio::clip_status(&opened.root, &edit, 15, None)?.clipped);
    Ok(())
}

#[test]
fn all_six_projects_reopen_export_and_reimport() -> Result<()> {
    let sandbox = tempfile::tempdir()?;
    let stages = ["projects", "exports", "reimports"].map(|name| sandbox.path().join(name));
    for stage in &stages {
        fs::create_dir(stage)?;
    }
    for (kind, relative) in [
        (Kind::Hit, "hitsounds/studio-hits.hitse"),
        (Kind::System, "systemsounds/studio-system.sysse"),
        (Kind::Character, "characters/Studio/studio-character"),
        (Kind::Titles, "titles/studio-titles.txt"),
        (Kind::Nameplate, "nameplates/studio-nameplate"),
        (Kind::Voice, "voices/studio-voice"),
    ] {
        let created = support::studio_example(&stages[0], kind)?;
        let moved = stages[0].join(format!("moved-{}", created.project.id));
        fs::rename(&created.root, &moved)?;
        let project = project::load(&moved.join("project.json"))?;
        let report = contents::inspect(&project.root, &project.project);
        assert!(
            report.issues.is_empty(),
            "{:?}",
            report
                .issues
                .iter()
                .map(|issue| &issue.message)
                .collect::<Vec<_>>()
        );
        let exported = contents::export(&project.root, &stages[1], &project.project)?;
        let repeated = contents::export(&project.root, &stages[1], &project.project)?;
        assert_ne!(exported, repeated);
        assert!(exported.join("INSTALL.md").is_file());
        let out = exported.join("data").join(relative);
        let imported = contents::import(&stages[2], &out, kind)?;
        assert_eq!(imported.project.id, project.project.id);
        assert_eq!(imported.project.kind, kind);
        let reexport = contents::export(&imported.root, &stages[1], &imported.project)?
            .join("data")
            .join(relative);
        if kind == Kind::Hit || kind == Kind::System || kind == Kind::Titles {
            assert_eq!(fs::read(out)?, fs::read(reexport)?);
        } else if kind == Kind::Character {
            let picture = pictures::decode(&fs::read(out.join("image_1_lg.png"))?)?;
            assert_eq!((picture.width(), picture.height()), (1024, 1300));
            assert_eq!(
                fs::read(out.join("meta.txt"))?,
                fs::read(reexport.join("meta.txt"))?
            );
            assert_eq!(imported.project.forms.len(), 2);
        } else {
            assert_eq!(
                fs::read(out.join("image.png"))?,
                fs::read(reexport.join("image.png"))?
            );
        }
    }
    Ok(())
}

#[test]
fn legacy_pack_keeps_millisecond_loop_after_reimport() -> Result<()> {
    let scratch = tempfile::tempdir()?;
    let opened = support::studio_example(scratch.path(), Kind::Hit)?;
    let mut edited = opened.project;
    edited.format_version = 1;
    edited
        .clips
        .retain(|key, _| matches!(key.as_str(), "tap_default" | "slideloop"));
    let loop_clip = edited.clips.get_mut("slideloop").unwrap();
    loop_clip.loop_frames = None;
    loop_clip.loop_start_ms = Some(110);
    let output = contents::export(&opened.root, scratch.path(), &edited)?
        .join("data/hitsounds/studio-hits.hitse");
    let reloaded = contents::import(scratch.path(), &output, Kind::Hit)?;
    assert_eq!(reloaded.project.format_version, 1);
    assert_eq!(reloaded.project.clips["slideloop"].loop_start_ms, Some(110));
    let mut zip = ZipArchive::new(Cursor::new(fs::read(output)?))?;
    let mut bytes = Vec::new();
    zip.by_name("manifest.json")?.read_to_end(&mut bytes)?;
    let manifest: Value = serde_json::from_slice(&bytes)?;
    assert_eq!(manifest["loopStartMs"]["slideloop"], 110);
    assert!(manifest.get("loopFrames").is_none());
    Ok(())
}

#[test]
fn invalid_exports_identify_bad_rows_and_overlong_audio() -> Result<()> {
    let scratch = tempfile::tempdir()?;
    let mut titles = support::studio_example(scratch.path(), Kind::Titles)?;
    titles.project.titles[1].id = titles.project.titles[0].id.clone();
    let report = contents::inspect(&titles.root, &titles.project);
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.severity == "error" && issue.target == "title:2:id")
    );
    assert!(contents::export(&titles.root, scratch.path(), &titles.project).is_err());
    assert!(!scratch.path().join("studio-titles-export").exists());

    let mut system = support::studio_example(scratch.path(), Kind::System)?;
    let long = support::pulse(300.0, 15.01, false)?;
    system.project.clips.get_mut("touch").unwrap().asset =
        project::put_asset(&system.root, "wav", &long)?;
    let report = contents::inspect(&system.root, &system.project);
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.target == "touch" && issue.message.contains("15"))
    );
    let touch = system.project.clips.get_mut("touch").unwrap();
    assert!(audio::clip_status(&system.root, touch, 15, None).is_err());
    touch.trim_end = Some(15.0);
    assert!(
        contents::inspect(&system.root, &system.project)
            .issues
            .is_empty()
    );
    Ok(())
}

#[test]
fn cue_gains_validate_and_round_trip_on_supported_packs() -> Result<()> {
    let scratch = tempfile::tempdir()?;
    let mut hit = support::studio_example(scratch.path(), Kind::Hit)?;
    hit.project.clips.get_mut("tap_default_jc").unwrap().cue_gain = Some(1.75);
    hit.project.clips.get_mut("tap_default").unwrap().cue_gain = Some(1.0);
    assert!(contents::inspect(&hit.root, &hit.project).issues.is_empty());
    let exported = contents::export(&hit.root, scratch.path(), &hit.project)?
        .join("data/hitsounds/studio-hits.hitse");
    let mut zip = ZipArchive::new(Cursor::new(fs::read(&exported)?))?;
    let mut bytes = Vec::new();
    zip.by_name("manifest.json")?.read_to_end(&mut bytes)?;
    let manifest: Value = serde_json::from_slice(&bytes)?;
    assert_eq!(manifest["cueGains"]["tap_default_jc"], 1.75);
    assert!(manifest["cueGains"].get("tap_default").is_none());
    let reimported = contents::import(scratch.path(), &exported, Kind::Hit)?;
    assert_eq!(reimported.project.clips["tap_default_jc"].cue_gain, Some(1.75));
    assert_eq!(reimported.project.clips["tap_default"].cue_gain, None);

    hit.project.format_version = 1;
    hit.project
        .clips
        .retain(|key, _| key == "tap_default");
    hit.project.clips.get_mut("tap_default").unwrap().cue_gain = Some(1.25);
    let v1_report = contents::inspect(&hit.root, &hit.project);
    assert!(
        v1_report
            .issues
            .iter()
            .any(|issue| issue.severity == "error" && issue.target == "tap_default")
    );

    let mut sys = support::studio_example(scratch.path(), Kind::System)?;
    sys.project.clips.get_mut("touch").unwrap().cue_gain = Some(4.5);
    let bad_sys = contents::inspect(&sys.root, &sys.project);
    assert!(
        bad_sys
            .issues
            .iter()
            .any(|issue| issue.severity == "error" && issue.target == "touch")
    );
    sys.project.clips.get_mut("touch").unwrap().cue_gain = Some(1.2);
    assert!(contents::inspect(&sys.root, &sys.project).issues.is_empty());
    Ok(())
}
