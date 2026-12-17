//! Object catalog dumped from fheroes2 `map_object_info.cpp` (GPL-2.0).

use std::collections::HashMap;
use std::sync::OnceLock;

const RAW: &[u8] = include_bytes!("../data/catalog.bin");

pub const GROUP_ROADS: u8 = 1;
pub const GROUP_STREAMS: u8 = 2;
pub const GROUP_LANDSCAPE_TOWN_BASEMENTS: u8 = 8;
pub const GROUP_LANDSCAPE_FLAGS: u8 = 9;
pub const GROUP_ADVENTURE_ARTIFACTS: u8 = 10;
pub const GROUP_ADVENTURE_WATER: u8 = 15;
pub const GROUP_ADVENTURE_MISCELLANEOUS: u8 = 16;
pub const GROUP_KINGDOM_HEROES: u8 = 17;
pub const GROUP_KINGDOM_TOWNS: u8 = 18;
pub const GROUP_MONSTERS: u8 = 19;

pub const ICN_BOAT32: u8 = 6;
pub const ICN_ROAD: u8 = 30;
pub const ICN_STREAM: u8 = 45;
pub const ICN_FLAG32: u8 = 14;
pub const ICN_MINIHERO: u8 = 21;

pub const LAYER_OBJECT: u8 = 0;
pub const LAYER_SHADOW: u8 = 2;

/// Short terrain/set name for an MP2 object ICN type.
pub fn icn_set_name(icn: u8) -> &'static str {
    match icn {
        6 => "boat",
        10 => "haunted mine",
        11 => "artifact",
        12 => "monster",
        14 => "flag",
        21 => "hero",
        22 => "snow mountain",
        23 => "swamp mountain",
        24 => "lava mountain",
        25 => "desert mountain",
        26 => "dirt mountain",
        27 => "mountain",
        29 => "mine overlay",
        30 => "road",
        31 => "wasteland mountain",
        32 => "grass mountain",
        33 => "jungle tree",
        34 => "evil tree",
        35 => "town",
        36 => "town basement",
        37 => "town shadow",
        38 => "random town",
        39 => "elemental",
        40 => "coastal water",
        41 => "ground object",
        42 => "snow tree",
        43 => "fir tree",
        44 => "autumn tree",
        45 => "stream",
        46 => "resource",
        48 => "grass",
        49 => "deciduous tree",
        50 => "water",
        51 => "grass",
        52 => "snow",
        53 => "swamp",
        54 => "lava",
        55 => "desert",
        56 => "dirt",
        57 => "wasteland",
        58 => "lava",
        59 => "ground object",
        60 => "lava",
        61 | 62 | 63 => "expansion object",
        _ => "sprite",
    }
}

#[derive(Debug, Clone)]
pub struct Part {
    pub dx: i8,
    pub dy: i8,
    pub icn_type: u8,
    pub icn_index: u16,
    pub layer: u8,
    pub is_top: bool,
}

#[derive(Debug, Clone)]
pub struct CatalogObject {
    pub group: u8,
    pub index: u32,
    pub object_type: u16,
    pub metadata: [u32; 2],
    pub parts: Vec<Part>,
}

impl CatalogObject {
    pub fn main(&self) -> Option<&Part> {
        self.parts.iter().find(|p| !p.is_top)
    }

}

pub struct Catalog {
    pub groups: Vec<Vec<CatalogObject>>,
    /// (icn_type, icn_index) -> objects that contain this part.
    by_part: HashMap<(u8, u16), Vec<(u8, u32)>>,
}

impl Catalog {
    pub fn get(&self, group: u8, index: u32) -> Option<&CatalogObject> {
        self.groups
            .get(group as usize)
            .and_then(|g| g.get(index as usize))
    }

    pub fn candidates(&self, icn_type: u8, icn_index: u16) -> &[(u8, u32)] {
        self.by_part
            .get(&(icn_type, icn_index))
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    pub fn group_objects(&self, group: u8) -> &[CatalogObject] {
        self.groups
            .get(group as usize)
            .map(|g| g.as_slice())
            .unwrap_or(&[])
    }
}

static CATALOG: OnceLock<Catalog> = OnceLock::new();

pub fn catalog() -> &'static Catalog {
    CATALOG.get_or_init(load)
}

fn load() -> Catalog {
    let mut p = 0;
    let data = RAW;
    assert!(data.len() >= 5 && &data[0..4] == b"H2OC", "catalog.bin is corrupt");
    p += 4;
    let group_count = data[p] as usize;
    p += 1;

    let mut groups = Vec::with_capacity(group_count);
    let mut by_part: HashMap<(u8, u16), Vec<(u8, u32)>> = HashMap::new();

    for g in 0..group_count {
        let n = u16::from_be_bytes(data[p..p + 2].try_into().unwrap()) as usize;
        p += 2;
        let mut objects = Vec::with_capacity(n);
        for i in 0..n {
            let object_type = u16::from_be_bytes(data[p..p + 2].try_into().unwrap());
            p += 2;
            let meta0 = u32::from_be_bytes(data[p..p + 4].try_into().unwrap());
            p += 4;
            let meta1 = u32::from_be_bytes(data[p..p + 4].try_into().unwrap());
            p += 4;
            let mut parts = Vec::new();
            let ng = data[p] as usize;
            p += 1;
            for _ in 0..ng {
                let dx = data[p] as i8;
                p += 1;
                let dy = data[p] as i8;
                p += 1;
                let icn_type = data[p];
                p += 1;
                let icn_index = u16::from_be_bytes(data[p..p + 2].try_into().unwrap());
                p += 2;
                let layer = data[p];
                p += 1;
                let ot = u16::from_be_bytes(data[p..p + 2].try_into().unwrap());
                p += 2;
                let _ = ot;
                parts.push(Part {
                    dx,
                    dy,
                    icn_type,
                    icn_index,
                    layer,
                    is_top: false,
                });
            }
            let nt = data[p] as usize;
            p += 1;
            for _ in 0..nt {
                let dx = data[p] as i8;
                p += 1;
                let dy = data[p] as i8;
                p += 1;
                let icn_type = data[p];
                p += 1;
                let icn_index = u16::from_be_bytes(data[p..p + 2].try_into().unwrap());
                p += 2;
                let ot = u16::from_be_bytes(data[p..p + 2].try_into().unwrap());
                p += 2;
                let _ = ot;
                parts.push(Part {
                    dx,
                    dy,
                    icn_type,
                    icn_index,
                    layer: LAYER_OBJECT,
                    is_top: true,
                });
            }
            let obj = CatalogObject {
                group: g as u8,
                index: i as u32,
                object_type,
                metadata: [meta0, meta1],
                parts,
            };
            if !obj.parts.is_empty() {
                for part in &obj.parts {
                    let list = by_part.entry((part.icn_type, part.icn_index)).or_default();
                    if !list.contains(&(obj.group, obj.index)) {
                        list.push((obj.group, obj.index));
                    }
                }
            }
            objects.push(obj);
        }
        groups.push(objects);
    }

    Catalog { groups, by_part }
}
