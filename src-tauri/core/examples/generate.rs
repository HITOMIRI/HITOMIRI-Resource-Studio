mod support;

use std::{env, fs, path::PathBuf};
use studio_core::{Result, contents, project::Kind};

fn main() -> Result<()> {
    let mut arguments = env::args_os().skip(1);
    let root = PathBuf::from(
        arguments
            .next()
            .ok_or("usage: generate <project-parent> [export-parent]")?,
    );
    fs::create_dir_all(&root)?;
    let export = arguments.next().map(PathBuf::from);
    if let Some(parent) = &export {
        fs::create_dir_all(parent)?;
    }
    for kind in [
        Kind::Titles,
        Kind::Nameplate,
        Kind::Character,
        Kind::Hit,
        Kind::System,
        Kind::Voice,
    ] {
        let example = support::studio_example(&root, kind)?;
        if let Some(parent) = &export {
            contents::export(&example.root, parent, &example.project)?;
        }
        println!("{}", example.root.display());
    }
    Ok(())
}
