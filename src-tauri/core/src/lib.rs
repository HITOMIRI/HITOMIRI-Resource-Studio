pub mod audio;
pub mod catalogue;
pub mod contents;
mod packs;
pub mod pictures;
pub mod project;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
