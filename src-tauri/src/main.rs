#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use studio_core::{
    Result,
    audio::{self, ClipStatus, WaveInfo},
    catalogue::{self, Catalogue},
    contents::{self, Report},
    pictures,
    project::{self, AudioEdit, Kind, OpenProject, Picture, Project},
};
use tauri::ipc::Response;

async fn blocking<T: Send + 'static>(
    job: impl FnOnce() -> Result<T> + Send + 'static,
) -> std::result::Result<T, String> {
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn get_catalogue() -> Catalogue {
    catalogue::catalogue()
}

#[tauri::command]
async fn create_project(
    parent: PathBuf,
    kind: Kind,
    id: String,
    name: String,
) -> std::result::Result<OpenProject, String> {
    blocking(move || project::create(&parent, Project::new(kind, id, name))).await
}

#[tauri::command]
async fn open_project(source: PathBuf) -> std::result::Result<OpenProject, String> {
    blocking(move || project::load(&source)).await
}

#[tauri::command]
async fn save_project(root: PathBuf, project: Project) -> std::result::Result<(), String> {
    blocking(move || project::save(&root, &project)).await
}

#[tauri::command]
async fn import_resource(
    parent: PathBuf,
    source: PathBuf,
    kind: Kind,
) -> std::result::Result<OpenProject, String> {
    blocking(move || contents::import(&parent, &source, kind)).await
}

#[tauri::command]
async fn copy_asset(
    root: PathBuf,
    source: PathBuf,
    audio: bool,
) -> std::result::Result<String, String> {
    blocking(move || project::add_asset(&root, &source, audio)).await
}

#[tauri::command]
async fn waveform(root: PathBuf, edit: AudioEdit) -> std::result::Result<WaveInfo, String> {
    blocking(move || audio::wave_info(&root, &edit)).await
}

#[tauri::command]
async fn audio_clip_status(
    root: PathBuf,
    edit: AudioEdit,
    kind: Kind,
    cached_peak: Option<f32>,
) -> std::result::Result<ClipStatus, String> {
    let limit = kind.sound_pack_limit().ok_or("工程类型不是音效包")?;
    if cached_peak.is_some() {
        return audio::clip_status(&root, &edit, limit, cached_peak)
            .map_err(|error| error.to_string());
    }
    blocking(move || audio::clip_status(&root, &edit, limit, None)).await
}

#[tauri::command]
async fn audio_preview(root: PathBuf, edit: AudioEdit) -> std::result::Result<Response, String> {
    blocking(move || Ok(Response::new(audio::render(&root, &edit, None)?.bytes))).await
}

#[tauri::command]
async fn picture_preview(
    root: PathBuf,
    edit: Picture,
    size: String,
) -> std::result::Result<Response, String> {
    blocking(move || {
        let dimensions = match size.as_str() {
            "nameplate" => pictures::NAMEPLATE,
            "voice" => pictures::VOICE_COVER,
            size => pictures::PORTRAITS
                .iter()
                .find(|(key, _)| *key == size)
                .map(|(_, dims)| *dims)
                .ok_or("未知预览尺寸")?,
        };
        Ok(Response::new(pictures::render(&root, &edit, dimensions)?))
    })
    .await
}

#[tauri::command]
async fn inspect_export(root: PathBuf, project: Project) -> std::result::Result<Report, String> {
    blocking(move || Ok(contents::inspect(&root, &project))).await
}

#[tauri::command]
async fn export_project(
    root: PathBuf,
    parent: PathBuf,
    project: Project,
) -> std::result::Result<PathBuf, String> {
    blocking(move || contents::export(&root, &parent, &project)).await
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            get_catalogue,
            create_project,
            open_project,
            save_project,
            import_resource,
            copy_asset,
            waveform,
            audio_clip_status,
            audio_preview,
            picture_preview,
            inspect_export,
            export_project
        ])
        .run(tauri::generate_context!())
        .expect("launch HITOMIRI Resource Studio");
}
