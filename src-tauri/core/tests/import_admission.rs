use serde_json::Value;
use std::{
    fs,
    io::{Cursor, Read, Write},
};

use studio_core::{
    Result,
    audio::{Pcm, encode},
    contents,
    project::Kind,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

fn make_pack_with_manifest(manifest: &str, extras: &[(&str, &[u8])]) -> Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    zip.start_file("manifest.json", options)?;
    zip.write_all(manifest.as_bytes())?;
    zip.start_file("sounds/tap.wav", options)?;
    zip.write_all(&encode(&Pcm {
        rate: 44100,
        channels: 1,
        samples: vec![0.0; 2200],
    })?)?;
    for &(name, data) in extras {
        zip.start_file(name, options)?;
        zip.write_all(data)?;
    }
    Ok(zip.finish()?.into_inner())
}

fn make_pack() -> Result<Vec<u8>> {
    make_pack_with_manifest(
        r#"{"formatVersion":1,"id":"existing","name":"Existing","sounds":{"tap_default":"sounds/tap.wav"}}"#,
        &[
            ("License.txt", b"Example license"),
            ("Credits.txt", b"Original credits"),
        ],
    )
}

#[test]
fn preserves_ancillary_files_and_rejects_duplicate_zip_names() -> Result<()> {
    let scratch = tempfile::tempdir()?;
    let path = scratch.path().join("existing.hitse");
    let data = make_pack()?;
    fs::write(&path, &data)?;
    let item = contents::import(scratch.path(), &path, Kind::Hit)?;
    let exported = contents::export(&item.root, scratch.path(), &item.project)?;
    let mut result = ZipArchive::new(fs::File::open(
        exported.join("data/hitsounds/existing.hitse"),
    )?)?;
    let mut text = String::new();
    result.by_name("License.txt")?.read_to_string(&mut text)?;
    assert_eq!(text, "Example license");
    let mut broken = data;
    let pos = broken
        .windows(11)
        .rposition(|name| name == b"Credits.txt")
        .unwrap();
    broken[pos..pos + 11].copy_from_slice(b"License.txt");
    fs::write(&path, broken)?;
    assert!(
        contents::import(scratch.path(), &path, Kind::Hit)
            .unwrap_err()
            .to_string()
            .contains("重复")
    );
    Ok(())
}

#[test]
fn imports_utf16_title_sheets_and_exports_utf8() -> Result<()> {
    let scratch = tempfile::tempdir()?;
    for little_endian in [true, false] {
        let title = scratch.path().join("utf16.txt");
        let line = "test\t3\t名牌の証\t说明\n";
        let mut words = vec![0xfeff];
        words.extend(line.encode_utf16());
        let bytes: Vec<u8> = words
            .into_iter()
            .flat_map(|word: u16| {
                if little_endian {
                    word.to_le_bytes()
                } else {
                    word.to_be_bytes()
                }
            })
            .collect();
        fs::write(&title, bytes)?;
        let item = contents::import(scratch.path(), &title, Kind::Titles)?;
        let exported = contents::export(&item.root, scratch.path(), &item.project)?;
        assert_eq!(
            fs::read_to_string(exported.join("data/titles/utf16.txt"))?,
            line
        );
    }
    Ok(())
}

#[test]
fn admits_flick_miss_expanded_system_cues_and_cue_gains() -> Result<()> {
    let scratch = tempfile::tempdir()?;
    let hit_path = scratch.path().join("chunithm.hitse");
    fs::write(
        &hit_path,
        make_pack_with_manifest(
            r#"{"formatVersion":2,"id":"chunithm","name":"CHUNITHM","sounds":{"guide":"sounds/tap.wav","flick_miss":"sounds/tap.wav"},"cueGains":{"guide":1.636364}}"#,
            &[],
        )?,
    )?;
    let hit = contents::import(scratch.path(), &hit_path, Kind::Hit)?;
    assert!(hit.project.clips.contains_key("flick_miss"));
    assert_eq!(hit.project.clips["guide"].cue_gain, Some(1.636364));
    assert_eq!(hit.project.clips["flick_miss"].cue_gain, None);
    let hit_out = contents::export(&hit.root, scratch.path(), &hit.project)?
        .join("data/hitsounds/chunithm.hitse");
    let mut hit_zip = ZipArchive::new(fs::File::open(&hit_out)?)?;
    let mut hit_manifest = String::new();
    hit_zip
        .by_name("manifest.json")?
        .read_to_string(&mut hit_manifest)?;
    let hit_json: Value = serde_json::from_str(&hit_manifest)?;
    assert_eq!(hit_json["cueGains"]["guide"], 1.636364);
    assert!(hit_json["sounds"]["flick_miss"].is_string());

    let sys_path = scratch.path().join("chunithm.sysse");
    fs::write(
        &sys_path,
        make_pack_with_manifest(
            r#"{"formatVersion":1,"id":"chunithm-sys","name":"CHUNITHM Sys","sounds":{"panel_out":"sounds/tap.wav","character_transform":"sounds/tap.wav","sort_open":"sounds/tap.wav","course_start":"sounds/tap.wav","course_result_all_clear":"sounds/tap.wav","result_rating_rainbow":"sounds/tap.wav","game_over":"sounds/tap.wav"},"cueGains":{"panel_out":1.0585}}"#,
            &[],
        )?,
    )?;
    let sys = contents::import(scratch.path(), &sys_path, Kind::System)?;
    assert_eq!(sys.project.clips["panel_out"].cue_gain, Some(1.0585));
    assert!(sys.project.clips.contains_key("game_over"));
    let sys_out = contents::export(&sys.root, scratch.path(), &sys.project)?
        .join("data/systemsounds/chunithm-sys.sysse");
    let mut sys_zip = ZipArchive::new(fs::File::open(&sys_out)?)?;
    let mut sys_manifest = String::new();
    sys_zip
        .by_name("manifest.json")?
        .read_to_string(&mut sys_manifest)?;
    let sys_json: Value = serde_json::from_str(&sys_manifest)?;
    assert_eq!(sys_json["cueGains"]["panel_out"], 1.0585);
    assert!(sys_json["sounds"]["result_rating_rainbow"].is_string());
    Ok(())
}

#[test]
fn rejects_invalid_cue_gains() -> Result<()> {
    let scratch = tempfile::tempdir()?;
    let cases = [
        (
            Kind::Hit,
            "v1-gain.hitse",
            r#"{"formatVersion":1,"id":"v1gain","name":"V1","sounds":{"tap_default":"sounds/tap.wav"},"cueGains":{"tap_default":1.2}}"#,
        ),
        (
            Kind::Hit,
            "v1-empty-gain.hitse",
            r#"{"formatVersion":1,"id":"v1empty","name":"V1","sounds":{"tap_default":"sounds/tap.wav"},"cueGains":{}}"#,
        ),
        (
            Kind::Hit,
            "v2-null-gain.hitse",
            r#"{"formatVersion":2,"id":"v2null","name":"V2","sounds":{"guide":"sounds/tap.wav"},"cueGains":null}"#,
        ),
        (
            Kind::Hit,
            "v2-high-gain.hitse",
            r#"{"formatVersion":2,"id":"v2high","name":"V2","sounds":{"guide":"sounds/tap.wav"},"cueGains":{"guide":5.0}}"#,
        ),
        (
            Kind::System,
            "sys-zero-gain.sysse",
            r#"{"formatVersion":1,"id":"syszero","name":"Sys","sounds":{"move_cursor":"sounds/tap.wav"},"cueGains":{"move_cursor":0.0}}"#,
        ),
        (
            Kind::System,
            "sys-missing-cue.sysse",
            r#"{"formatVersion":1,"id":"sysmiss","name":"Sys","sounds":{"move_cursor":"sounds/tap.wav"},"cueGains":{"menu_enter":1.5}}"#,
        ),
    ];
    for (kind, filename, manifest) in cases {
        let path = scratch.path().join(filename);
        fs::write(&path, make_pack_with_manifest(manifest, &[])?)?;
        assert!(
            contents::import(scratch.path(), &path, kind).is_err(),
            "expected import failure for {filename}"
        );
    }
    Ok(())
}
