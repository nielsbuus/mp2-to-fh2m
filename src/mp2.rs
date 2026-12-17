use crate::error::{Error, Result};

pub const MP2_MAGIC: u32 = 0x5C00_0000;
pub const MP2_MAP_INFO_SIZE: usize = 428;
pub const MP2_TILE_SIZE: usize = 20;
pub const MP2_ADDON_SIZE: usize = 15;
pub const MP2_CASTLE_COUNT: usize = 72;
pub const MP2_CASTLE_POS_SIZE: usize = 3;
pub const MP2_CAPTURE_COUNT: usize = 144;
pub const MP2_CAPTURE_POS_SIZE: usize = 3;
pub const MP2_CASTLE_STRUCTURE_SIZE: usize = 70;
pub const MP2_HEROES_STRUCTURE_SIZE: usize = 76;
pub const MP2_EVENT_MIN_SIZE: usize = 50;
pub const MP2_SIGN_MIN_SIZE: usize = 10;
pub const MP2_RIDDLE_MIN_SIZE: usize = 137;
pub const MP2_RUMOR_MIN_SIZE: usize = 9;

const MAP_SIZES: [u32; 4] = [36, 72, 108, 144];

pub const OBJ_SIGN: u8 = 130;
pub const OBJ_EVENT: u8 = 147;
pub const OBJ_MONSTER: u8 = 152;
pub const OBJ_CASTLE: u8 = 163;
pub const OBJ_ARTIFACT: u8 = 169;
pub const OBJ_RANDOM_ULTIMATE_ARTIFACT: u8 = 172;
pub const OBJ_RANDOM_TOWN: u8 = 176;
pub const OBJ_RANDOM_CASTLE: u8 = 177;
pub const OBJ_HERO: u8 = 183;
pub const OBJ_SPHINX: u8 = 207;
pub const OBJ_BOAT: u8 = 171;
pub const OBJ_BOTTLE: u8 = 221;
pub const OBJ_JAIL: u8 = 251;
pub const OBJ_RANDOM_MONSTER: u8 = 175;
pub const OBJ_RANDOM_MONSTER_WEAK: u8 = 179;
pub const OBJ_RANDOM_MONSTER_MEDIUM: u8 = 180;
pub const OBJ_RANDOM_MONSTER_STRONG: u8 = 181;
pub const OBJ_RANDOM_MONSTER_VERY_STRONG: u8 = 182;

#[derive(Debug, Clone)]
pub struct Mp2Part {
    pub icn_type: u8,
    pub icn_index: u8,
    pub uid: u32,
    pub is_top: bool,
    pub layer: u8,
}

#[derive(Debug, Clone)]
pub struct Mp2Tile {
    pub terrain_image_index: u16,
    pub terrain_flags: u8,
    pub map_object_type: u8,
    pub quantity1: u8,
    pub quantity2: u8,
    pub next_addon_index: u16,
    pub parts: Vec<Mp2Part>,
}

impl Mp2Tile {
    pub fn quantity(&self) -> u32 {
        (((self.quantity2 as u32) << 8) + self.quantity1 as u32) >> 3
    }
}

#[derive(Debug, Clone)]
pub struct CastleSlot {
    pub x: i32,
    pub y: i32,
    pub castle_type: u8,
}

#[derive(Debug, Clone)]
pub struct CaptureSlot {
    pub x: i32,
    pub y: i32,
    pub object_type: u8,
}

#[derive(Debug, Clone)]
pub struct InfoBlock {
    pub data: Vec<u8>,
    pub tile_index: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct Mp2Map {
    pub difficulty: u8,
    pub width: u32,
    pub height: u32,
    pub available_colors: u8,
    pub human_colors: u8,
    pub computer_colors: u8,
    pub victory_condition_type: u8,
    pub comp_also_wins: bool,
    pub allow_normal_victory: bool,
    pub victory_params: [u16; 2],
    pub loss_condition_type: u8,
    pub loss_params: [u16; 2],
    pub player_race: [u8; 6],
    pub name: String,
    pub description: String,
    pub tiles: Vec<Mp2Tile>,
    pub last_object_uid: u32,
    pub castles: Vec<CastleSlot>,
    pub captures: Vec<CaptureSlot>,
    pub info_blocks: Vec<InfoBlock>,
    pub daily_events: Vec<Vec<u8>>,
    pub rumors: Vec<String>,
}

impl Mp2Map {
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() < MP2_MAP_INFO_SIZE + 4 {
            return Err(Error::invalid("file is too small to be an MP2 map"));
        }

        let magic = u32::from_be_bytes(data[0..4].try_into().unwrap());
        if magic != MP2_MAGIC {
            return Err(Error::invalid(format!(
                "not an MP2/MX2 map (magic {magic:#010x}, expected {MP2_MAGIC:#010x})"
            )));
        }

        let difficulty = match u16::from_le_bytes(data[4..6].try_into().unwrap()) {
            0 => 0,
            1 => 1,
            2 => 2,
            3 => 3,
            other => return Err(Error::invalid(format!("unsupported difficulty {other}"))),
        };

        let mut available_colors = 0u8;
        let mut human_colors = 0u8;
        let mut computer_colors = 0u8;
        for i in 0..6 {
            if data[8 + i] != 0 {
                available_colors |= 1 << i;
            }
            if data[14 + i] != 0 {
                human_colors |= 1 << i;
            }
            if data[20 + i] != 0 {
                computer_colors |= 1 << i;
            }
        }

        let victory_condition_type = data[29];
        let comp_also_wins = data[30] != 0;
        let allow_normal_victory = data[31] != 0;
        let victory_params = [
            u16::from_le_bytes(data[32..34].try_into().unwrap()),
            u16::from_le_bytes(data[44..46].try_into().unwrap()),
        ];
        let loss_condition_type = data[34];
        let loss_params = [
            u16::from_le_bytes(data[35..37].try_into().unwrap()),
            u16::from_le_bytes(data[46..48].try_into().unwrap()),
        ];

        let mut player_race = [0u8; 6];
        for i in 0..6 {
            player_race[i] = index_to_race(data[38 + i]);
        }

        let name = c_string(&data[58..74]);
        if name.is_empty() {
            return Err(Error::invalid("map has no name"));
        }
        let description = c_string(&data[118..318]);

        let width = u32::from_le_bytes(data[420..424].try_into().unwrap());
        let height = u32::from_le_bytes(data[424..428].try_into().unwrap());
        if width != height || !MAP_SIZES.contains(&width) {
            return Err(Error::invalid(format!(
                "invalid map size {width}x{height} (expected square 36/72/108/144)"
            )));
        }

        let world_size = (width as usize) * (height as usize);
        let tiles_end = MP2_MAP_INFO_SIZE + world_size * MP2_TILE_SIZE;
        if data.len() < tiles_end + 4 {
            return Err(Error::invalid("file truncated in the tile section"));
        }

        let addon_count = u32::from_le_bytes(data[tiles_end..tiles_end + 4].try_into().unwrap()) as usize;
        let addons_end = tiles_end + 4 + addon_count * MP2_ADDON_SIZE;
        if data.len() < addons_end {
            return Err(Error::invalid("file truncated in the addon section"));
        }

        let mut addons = Vec::with_capacity(addon_count);
        let mut aoff = tiles_end + 4;
        for _ in 0..addon_count {
            let next = u16::from_le_bytes(data[aoff..aoff + 2].try_into().unwrap());
            let object_name_n1 = data[aoff + 2].wrapping_mul(2);
            let bottom_icn = data[aoff + 3];
            let quantity_n = data[aoff + 4];
            let object_name_n2 = data[aoff + 5];
            let top_icn = data[aoff + 6];
            let uid1 = u32::from_le_bytes(data[aoff + 7..aoff + 11].try_into().unwrap());
            let uid2 = u32::from_le_bytes(data[aoff + 11..aoff + 15].try_into().unwrap());
            addons.push(RawAddon {
                next,
                object_name_n1,
                bottom_icn,
                quantity_n,
                object_name_n2,
                top_icn,
                uid1,
                uid2,
            });
            aoff += MP2_ADDON_SIZE;
        }

        let mut tiles = Vec::with_capacity(world_size);
        let mut off = MP2_MAP_INFO_SIZE;
        for _ in 0..world_size {
            let terrain_image_index = u16::from_le_bytes(data[off..off + 2].try_into().unwrap());
            let object_name1 = data[off + 2];
            let bottom_icn = data[off + 3];
            let quantity1 = data[off + 4];
            let quantity2 = data[off + 5];
            let object_name2 = data[off + 6];
            let top_icn = data[off + 7];
            let terrain_flags = data[off + 8];
            let mut map_object_type = data[off + 9];
            let next_addon_index = u16::from_le_bytes(data[off + 10..off + 12].try_into().unwrap());
            let uid1 = u32::from_le_bytes(data[off + 12..off + 16].try_into().unwrap());
            let uid2 = u32::from_le_bytes(data[off + 16..off + 20].try_into().unwrap());

            if map_object_type == 65 {
                map_object_type = 16;
            } else if map_object_type == 193 {
                map_object_type = 144;
            }

            let mut parts = Vec::new();
            let bottom_icn_type = object_name1 >> 2;
            if bottom_icn_type != 0 {
                parts.push(Mp2Part {
                    icn_type: bottom_icn_type,
                    icn_index: bottom_icn,
                    uid: uid1,
                    is_top: false,
                    layer: quantity1 & 0x03,
                });
            }
            let top_icn_type = object_name2 >> 2;
            if top_icn_type != 0 {
                // Crack 226 is stored as a ground part in fheroes2.
                let is_top = !(top_icn_type == 57 && top_icn == 226);
                parts.push(Mp2Part {
                    icn_type: top_icn_type,
                    icn_index: top_icn,
                    uid: uid2,
                    is_top,
                    layer: if is_top { 0 } else { 3 },
                });
            }

            let mut addon_index = next_addon_index as usize;
            while addon_index > 0 {
                if addon_index >= addons.len() {
                    break;
                }
                let ad = &addons[addon_index];
                let gicn = ad.object_name_n1 >> 2;
                if gicn != 0 {
                    parts.push(Mp2Part {
                        icn_type: gicn,
                        icn_index: ad.bottom_icn,
                        uid: ad.uid1,
                        is_top: false,
                        layer: ad.quantity_n & 0x03,
                    });
                }
                let ticn = ad.object_name_n2 >> 2;
                if ticn != 0 {
                    parts.push(Mp2Part {
                        icn_type: ticn,
                        icn_index: ad.top_icn,
                        uid: ad.uid2,
                        is_top: true,
                        layer: 0,
                    });
                }
                addon_index = ad.next as usize;
            }

            tiles.push(Mp2Tile {
                terrain_image_index,
                terrain_flags,
                map_object_type,
                quantity1,
                quantity2,
                next_addon_index,
                parts,
            });
            off += MP2_TILE_SIZE;
        }

        let mut pos = addons_end;
        if data.len() < pos + MP2_CASTLE_COUNT * MP2_CASTLE_POS_SIZE + MP2_CAPTURE_COUNT * MP2_CAPTURE_POS_SIZE + 1 + 4
        {
            return Err(Error::invalid("file truncated after addons"));
        }

        let mut castles = Vec::new();
        for _ in 0..MP2_CASTLE_COUNT {
            let x = data[pos];
            let y = data[pos + 1];
            let castle_type = data[pos + 2];
            pos += 3;
            if x == 0xFF && y == 0xFF {
                continue;
            }
            castles.push(CastleSlot {
                x: x as i32,
                y: y as i32,
                castle_type,
            });
        }

        let mut captures = Vec::new();
        for _ in 0..MP2_CAPTURE_COUNT {
            let x = data[pos];
            let y = data[pos + 1];
            let object_type = data[pos + 2];
            pos += 3;
            if x == 0xFF && y == 0xFF {
                continue;
            }
            captures.push(CaptureSlot {
                x: x as i32,
                y: y as i32,
                object_type,
            });
        }

        // Obelisk count (unused).
        pos += 1;

        let mut info_block_count = 0u32;
        loop {
            if pos + 2 > data.len() {
                return Err(Error::invalid("file truncated in info-block header"));
            }
            let l = data[pos] as u32;
            let h = data[pos + 1] as u32;
            pos += 2;
            if pos >= data.len() {
                return Err(Error::invalid("file truncated in info-block header"));
            }
            if h == 0 && l == 0 {
                break;
            }
            info_block_count = 256 * h + l - 1;
        }

        let mut extended_tiles: Vec<usize> = Vec::new();
        for (i, tile) in tiles.iter().enumerate() {
            if needs_extended_metadata(tile.map_object_type) {
                extended_tiles.push(i);
            }
        }

        let mut info_blocks = Vec::new();
        let mut daily_events = Vec::new();
        let mut rumors = Vec::new();

        for i in 0..info_block_count {
            if pos + 2 > data.len() {
                return Err(Error::invalid("file truncated in info block"));
            }
            let block_size = u16::from_le_bytes(data[pos..pos + 2].try_into().unwrap()) as usize;
            pos += 2;
            if block_size == 0 {
                continue;
            }
            if pos + block_size > data.len() {
                return Err(Error::invalid("file truncated in info block body"));
            }
            let block = data[pos..pos + block_size].to_vec();
            pos += block_size;

            let mut tile_index = None;
            for &ti in &extended_tiles {
                let tile = &tiles[ti];
                if tile.parts.iter().any(|p| !p.is_top && (p.layer & 0x3) != 0) {
                    // fheroes2 skips tiles whose main ground part is not OBJECT_LAYER.
                    // We still match by quantity on OBJECT_LAYER tiles.
                }
                if tile.quantity() == i + 1 {
                    let ground_ok = tile.parts.iter().any(|p| !p.is_top && (p.layer & 0x3) == 0)
                        || tile.parts.is_empty();
                    if ground_ok || tile.map_object_type >= 128 {
                        tile_index = Some(ti);
                        break;
                    }
                }
            }

            if tile_index.is_some() {
                info_blocks.push(InfoBlock {
                    data: block,
                    tile_index,
                });
            } else if !block.is_empty() && block[0] == 0 {
                if block.len() >= MP2_EVENT_MIN_SIZE && block.get(42) == Some(&1) {
                    daily_events.push(block);
                } else if block.len() >= MP2_RUMOR_MIN_SIZE {
                    let rumor = c_string(&block[8..]);
                    if !rumor.is_empty() {
                        rumors.push(rumor);
                    }
                }
            } else {
                info_blocks.push(InfoBlock {
                    data: block,
                    tile_index: None,
                });
            }
        }

        if pos + 4 > data.len() {
            return Err(Error::invalid("missing trailing UID"));
        }
        let last_object_uid = u32::from_le_bytes(data[data.len() - 4..].try_into().unwrap());

        Ok(Self {
            difficulty,
            width,
            height,
            available_colors,
            human_colors,
            computer_colors,
            victory_condition_type,
            comp_also_wins,
            allow_normal_victory,
            victory_params,
            loss_condition_type,
            loss_params,
            player_race,
            name,
            description,
            tiles,
            last_object_uid,
            castles,
            captures,
            info_blocks,
            daily_events,
            rumors,
        })
    }
}

struct RawAddon {
    next: u16,
    object_name_n1: u8,
    bottom_icn: u8,
    quantity_n: u8,
    object_name_n2: u8,
    top_icn: u8,
    uid1: u32,
    uid2: u32,
}

/// Display name for an MP2 / catalog object type (action bit stripped).
pub fn object_name(t: u16) -> &'static str {
    let t = if (128..256).contains(&t) { t - 128 } else { t };
    match t {
        0 => "empty tile",
        1 => "alchemist lab",
        2 => "sign",
        3 => "buoy",
        4 => "skeleton",
        5 => "daemon cave",
        6 => "treasure chest",
        7 => "faerie ring",
        8 => "campfire",
        9 => "fountain",
        10 => "gazebo",
        11 => "genie lamp",
        12 => "graveyard",
        13 => "archer's house",
        14 => "goblin hut",
        15 => "dwarf cottage",
        16 => "peasant hut",
        17 => "stables",
        18 => "alchemist's tower",
        19 => "event",
        20 => "dragon city",
        21 => "lighthouse",
        22 => "water wheel",
        23 => "mine",
        24 => "monster",
        25 => "obelisk",
        26 => "oasis",
        27 => "resource",
        28 => "beach",
        29 => "sawmill",
        30 => "oracle",
        31 => "shrine of the first circle",
        32 => "shipwreck",
        33 => "sea chest",
        34 => "desert tent",
        35 => "castle",
        36 => "stone liths",
        37 => "wagon camp",
        38 => "hut of the magi",
        39 => "whirlpool",
        40 => "windmill",
        41 => "artifact",
        42 => "mermaid",
        43 => "boat",
        44 => "random ultimate artifact",
        45 => "random artifact",
        46 => "random resource",
        47 => "random monster",
        48 => "random town",
        49 => "random castle",
        50 => "eye of the magi",
        51 => "random monster (weak)",
        52 => "random monster (medium)",
        53 => "random monster (strong)",
        54 => "random monster (very strong)",
        55 => "hero",
        56 => "nothing special",
        57 => "mossy rock",
        58 => "watch tower",
        59 => "tree house",
        60 => "tree city",
        61 => "ruins",
        62 => "fort",
        63 => "trading post",
        64 => "abandoned mine",
        65 => "sirens",
        66 => "standing stones",
        67 => "idol",
        68 => "tree of knowledge",
        69 => "witch doctor's hut",
        70 => "temple",
        71 => "hill fort",
        72 => "halfling hole",
        73 => "mercenary camp",
        74 => "shrine of the second circle",
        75 => "shrine of the third circle",
        76 => "pyramid",
        77 => "city of the dead",
        78 => "excavation",
        79 => "sphinx",
        80 => "wagon",
        81 => "tar pit",
        82 => "artesian spring",
        83 => "troll bridge",
        84 => "watering hole",
        85 => "witch's hut",
        86 => "xanadu",
        87 => "cave",
        88 => "lean-to",
        89 => "Magellan's maps",
        90 => "flotsam",
        91 => "derelict ship",
        92 => "shipwreck survivor",
        93 => "bottle",
        94 => "magic well",
        95 => "magic garden",
        96 => "observation tower",
        97 => "Freeman's foundry",
        98 => "reefs",
        99 => "trees",
        100 => "mountains",
        101 => "volcano",
        102 => "flowers",
        103 => "rock",
        104 => "water lake",
        105 => "mandrake",
        106 => "dead tree",
        107 => "stump",
        108 => "crater",
        109 => "cactus",
        110 => "mound",
        111 => "dune",
        112 => "lava pool",
        113 => "shrub",
        114 => "arena",
        115 => "barrow mounds",
        119 => "barrier",
        120 => "traveller's tent",
        123 => "jail",
        124 => "fire summoning altar",
        125 => "air summoning altar",
        126 => "earth summoning altar",
        127 => "water summoning altar",
        257 => "swampy lake",
        258 => "frozen lake",
        259 => "black cat",
        260 => "barrel",
        _ => "map object",
    }
}

pub fn needs_extended_metadata(t: u8) -> bool {
    matches!(
        t,
        OBJ_BOTTLE
            | OBJ_CASTLE
            | OBJ_EVENT
            | OBJ_HERO
            | OBJ_JAIL
            | OBJ_RANDOM_CASTLE
            | OBJ_RANDOM_TOWN
            | OBJ_SIGN
            | OBJ_SPHINX
    )
}

pub fn is_monster_type(t: u8) -> bool {
    matches!(
        t,
        OBJ_MONSTER
            | OBJ_RANDOM_MONSTER
            | OBJ_RANDOM_MONSTER_WEAK
            | OBJ_RANDOM_MONSTER_MEDIUM
            | OBJ_RANDOM_MONSTER_STRONG
            | OBJ_RANDOM_MONSTER_VERY_STRONG
    )
}

/// MP2 race index → fheroes2 `Race` bit flag (`KNGT = 1 << 0`, … `RAND = 1 << 7`).
pub fn index_to_race(index: u8) -> u8 {
    match index {
        0 => 1 << 0,
        1 => 1 << 1,
        2 => 1 << 2,
        3 => 1 << 3,
        4 => 1 << 4,
        5 => 1 << 5,
        6 => 1 << 6,
        7 => 1 << 7,
        _ => 1 << 7,
    }
}

pub fn color_bit(index: u8) -> u8 {
    if index < 6 {
        1 << index
    } else {
        0
    }
}

fn c_string(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

pub fn le16(data: &[u8], off: usize) -> u16 {
    u16::from_le_bytes(data[off..off + 2].try_into().unwrap())
}

pub fn le32(data: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(data[off..off + 4].try_into().unwrap())
}

pub fn i32_le(data: &[u8], off: usize) -> i32 {
    le32(data, off) as i32
}
