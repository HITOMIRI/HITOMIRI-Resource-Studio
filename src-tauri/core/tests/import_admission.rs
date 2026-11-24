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

fn make_pack() -> Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    zip.start_file("manifest.json", options)?;
    zip.write_all(br#"{"formatVersion":1,"id":"existing","name":"Existing","sounds":{"tap_default":"sounds/tap.wav"}}"#)?;
    zip.start_file("sounds/tap.wav", options)?;
    zip.write_all(&encode(&Pcm {
        rate: 44100,
        channels: 1,
        samples: vec![0.0; 2200],
    })?)?;
    zip.start_file("License.txt", options)?;
    zip.write_all(b"Example license")?;
    zip.start_file("Credits.txt", options)?;
    zip.write_all(b"Original credits")?;
    Ok(zip.finish()?.into_inner())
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
