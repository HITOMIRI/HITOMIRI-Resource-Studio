use crate::project::Kind;
use serde::{Deserialize, Serialize};

const REGISTRY: &str = include_str!("../../../compatibility/slots.json");

#[derive(Debug, Serialize, Deserialize)]
pub struct Slot {
    pub id: String,
    pub label: String,
    pub group: String,
    pub looping: bool,
    pub version: u8,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Catalogue {
    pub baseline: String,
    pub hit: Vec<Slot>,
    pub system: Vec<Slot>,
    pub voice: Vec<Slot>,
}

pub fn catalogue() -> Catalogue {
    serde_json::from_str(REGISTRY).expect("versioned slot catalogue")
}

pub fn slots(set: &Catalogue, kind: Kind) -> &[Slot] {
    match kind {
        Kind::Hit => &set.hit,
        Kind::System => &set.system,
        Kind::Voice => &set.voice,
        _ => &[],
    }
}
