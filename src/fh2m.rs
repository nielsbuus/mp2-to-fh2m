use std::collections::BTreeMap;
use std::io::{Read, Write};

use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;

use crate::error::{Error, Result};
use crate::stream::{BeReader, BeWriter};

pub const MAGIC: &[u8; 6] = b"h2map\0";
pub const CURRENT_VERSION: u16 = 13;
pub const MIN_SUPPORTED_VERSION: u16 = 2;
pub const LANGUAGE_ENGLISH: u8 = 0;

#[derive(Debug, Clone)]
pub struct TileObjectInfo {
    pub id: u32,
    pub group: u8,
    pub index: u32,
}

#[derive(Debug, Clone)]
pub struct TileInfo {
    pub terrain_index: u16,
    pub terrain_flags: u8,
    pub objects: Vec<TileObjectInfo>,
}

#[derive(Debug, Clone, Default)]
pub struct Funds {
    pub wood: i32,
    pub mercury: i32,
    pub ore: i32,
    pub sulfur: i32,
    pub crystal: i32,
    pub gems: i32,
    pub gold: i32,
}

impl Funds {
    fn write(&self, w: &mut BeWriter) {
        w.put_i32(self.wood);
        w.put_i32(self.mercury);
        w.put_i32(self.ore);
        w.put_i32(self.sulfur);
        w.put_i32(self.crystal);
        w.put_i32(self.gems);
        w.put_i32(self.gold);
    }
}

#[derive(Debug, Clone, Default)]
pub struct CastleMetadata {
    pub custom_name: String,
    pub defender_monster_type: [i32; 5],
    pub defender_monster_count: [i32; 5],
    pub custom_buildings: bool,
    pub built_buildings: Vec<u32>,
    pub banned_buildings: Vec<u32>,
    pub must_have_spells: BTreeMap<u8, i32>,
    pub banned_spells: Vec<i32>,
    pub available_to_hire: [i32; 6],
}

impl CastleMetadata {
    pub fn default_town_or_castle(is_castle: bool) -> Self {
        Self {
            defender_monster_type: [-1; 5],
            built_buildings: vec![if is_castle { BUILD_CASTLE } else { BUILD_TENT }],
            available_to_hire: [-1; 6],
            ..Self::default()
        }
    }

    fn write(&self, w: &mut BeWriter) {
        w.put_str(&self.custom_name);
        w.put_array_i32(&self.defender_monster_type);
        w.put_array_i32(&self.defender_monster_count);
        w.put_bool(self.custom_buildings);
        w.put_vec_len(self.built_buildings.len());
        for b in &self.built_buildings {
            w.put_u32(*b);
        }
        w.put_vec_len(self.banned_buildings.len());
        for b in &self.banned_buildings {
            w.put_u32(*b);
        }
        w.put_vec_len(self.must_have_spells.len());
        for (k, v) in &self.must_have_spells {
            w.put_u8(*k);
            w.put_i32(*v);
        }
        w.put_vec_len(self.banned_spells.len());
        for s in &self.banned_spells {
            w.put_i32(*s);
        }
        w.put_array_i32(&self.available_to_hire);
    }
}

pub const BUILD_THIEVESGUILD: u32 = 0x0000_0001;
pub const BUILD_TAVERN: u32 = 0x0000_0002;
pub const BUILD_SHIPYARD: u32 = 0x0000_0004;
pub const BUILD_WELL: u32 = 0x0000_0008;
pub const BUILD_STATUE: u32 = 0x0000_0010;
pub const BUILD_LEFTTURRET: u32 = 0x0000_0020;
pub const BUILD_RIGHTTURRET: u32 = 0x0000_0040;
pub const BUILD_MARKETPLACE: u32 = 0x0000_0080;
pub const BUILD_WEL2: u32 = 0x0000_0100;
pub const BUILD_MOAT: u32 = 0x0000_0200;
pub const BUILD_SPEC: u32 = 0x0000_0400;
pub const BUILD_CASTLE: u32 = 0x0000_0800;
pub const BUILD_CAPTAIN: u32 = 0x0000_1000;
pub const BUILD_MAGEGUILD1: u32 = 0x0000_4000;
pub const BUILD_MAGEGUILD2: u32 = 0x0000_8000;
pub const BUILD_MAGEGUILD3: u32 = 0x0001_0000;
pub const BUILD_MAGEGUILD4: u32 = 0x0002_0000;
pub const BUILD_MAGEGUILD5: u32 = 0x0004_0000;
pub const BUILD_TENT: u32 = 0x0008_0000;
pub const DWELLING_MONSTER1: u32 = 0x0010_0000;
pub const DWELLING_MONSTER2: u32 = 0x0020_0000;
pub const DWELLING_MONSTER3: u32 = 0x0040_0000;
pub const DWELLING_MONSTER4: u32 = 0x0080_0000;
pub const DWELLING_MONSTER5: u32 = 0x0100_0000;
pub const DWELLING_MONSTER6: u32 = 0x0200_0000;
pub const DWELLING_UPGRADE2: u32 = 0x0400_0000;
pub const DWELLING_UPGRADE3: u32 = 0x0800_0000;
pub const DWELLING_UPGRADE4: u32 = 0x1000_0000;
pub const DWELLING_UPGRADE5: u32 = 0x2000_0000;
pub const DWELLING_UPGRADE6: u32 = 0x4000_0000;

#[derive(Debug, Clone)]
pub struct HeroMetadata {
    pub custom_name: String,
    pub custom_portrait: i32,
    pub army_monster_type: [i32; 5],
    pub army_monster_count: [i32; 5],
    pub artifact: [i32; 14],
    pub artifact_metadata: [i32; 14],
    pub available_spells: Vec<i32>,
    pub is_on_patrol: bool,
    pub patrol_radius: u8,
    pub secondary_skill: [i8; 8],
    pub secondary_skill_level: [u8; 8],
    pub custom_level: i16,
    pub custom_experience: i32,
    pub custom_attack: i16,
    pub custom_defense: i16,
    pub custom_knowledge: i16,
    pub custom_spell_power: i16,
    pub magic_points: i16,
    pub race: u8,
}

impl Default for HeroMetadata {
    fn default() -> Self {
        Self {
            custom_name: String::new(),
            custom_portrait: 0,
            army_monster_type: [0; 5],
            army_monster_count: [0; 5],
            artifact: [0; 14],
            artifact_metadata: [0; 14],
            available_spells: Vec::new(),
            is_on_patrol: false,
            patrol_radius: 0,
            secondary_skill: [0; 8],
            secondary_skill_level: [0; 8],
            custom_level: -1,
            custom_experience: -1,
            custom_attack: -1,
            custom_defense: -1,
            custom_knowledge: -1,
            custom_spell_power: -1,
            magic_points: -1,
            race: 0,
        }
    }
}

impl HeroMetadata {
    fn write(&self, w: &mut BeWriter) {
        w.put_str(&self.custom_name);
        w.put_i32(self.custom_portrait);
        w.put_array_i32(&self.army_monster_type);
        w.put_array_i32(&self.army_monster_count);
        w.put_array_i32(&self.artifact);
        w.put_array_i32(&self.artifact_metadata);
        w.put_vec_len(self.available_spells.len());
        for s in &self.available_spells {
            w.put_i32(*s);
        }
        w.put_bool(self.is_on_patrol);
        w.put_u8(self.patrol_radius);
        w.put_array_i8(&self.secondary_skill);
        w.put_array_u8(&self.secondary_skill_level);
        w.put_i16(self.custom_level);
        w.put_i32(self.custom_experience);
        w.put_i16(self.custom_attack);
        w.put_i16(self.custom_defense);
        w.put_i16(self.custom_knowledge);
        w.put_i16(self.custom_spell_power);
        w.put_i16(self.magic_points);
        w.put_u8(self.race);
    }
}

#[derive(Debug, Clone, Default)]
pub struct SphinxMetadata {
    pub riddle: String,
    pub answers: Vec<String>,
    pub artifact: i32,
    pub artifact_metadata: i32,
    pub resources: Funds,
}

impl SphinxMetadata {
    fn write(&self, w: &mut BeWriter) {
        w.put_str(&self.riddle);
        w.put_vec_len(self.answers.len());
        for a in &self.answers {
            w.put_str(a);
        }
        w.put_i32(self.artifact);
        w.put_i32(self.artifact_metadata);
        self.resources.write(w);
    }
}

#[derive(Debug, Clone, Default)]
pub struct SignMetadata {
    pub message: String,
}

impl SignMetadata {
    fn write(&self, w: &mut BeWriter) {
        w.put_str(&self.message);
    }
}

#[derive(Debug, Clone, Default)]
pub struct AdventureMapEventMetadata {
    pub message: String,
    pub human_player_colors: u8,
    pub computer_player_colors: u8,
    pub is_recurring_event: bool,
    pub artifact: i32,
    pub artifact_metadata: i32,
    pub resources: Funds,
    pub attack: i16,
    pub defense: i16,
    pub knowledge: i16,
    pub spell_power: i16,
    pub experience: i32,
    pub secondary_skill: u8,
    pub secondary_skill_level: u8,
    pub monster_type: i32,
    pub monster_count: i32,
}

impl AdventureMapEventMetadata {
    fn write(&self, w: &mut BeWriter) {
        w.put_str(&self.message);
        w.put_u8(self.human_player_colors);
        w.put_u8(self.computer_player_colors);
        w.put_bool(self.is_recurring_event);
        w.put_i32(self.artifact);
        w.put_i32(self.artifact_metadata);
        self.resources.write(w);
        w.put_i16(self.attack);
        w.put_i16(self.defense);
        w.put_i16(self.knowledge);
        w.put_i16(self.spell_power);
        w.put_i32(self.experience);
        w.put_u8(self.secondary_skill);
        w.put_u8(self.secondary_skill_level);
        w.put_i32(self.monster_type);
        w.put_i32(self.monster_count);
    }
}

#[derive(Debug, Clone, Default)]
pub struct CapturableObjectMetadata {
    pub owner_color: u8,
}

impl CapturableObjectMetadata {
    fn write(&self, w: &mut BeWriter) {
        w.put_u8(self.owner_color);
    }
}

#[derive(Debug, Clone, Default)]
pub struct MonsterMetadata {
    pub count: i32,
    pub join_condition: i32,
    pub is_weekly_growth_disabled: bool,
    pub selected: Vec<i32>,
}

impl MonsterMetadata {
    fn write(&self, w: &mut BeWriter) {
        w.put_i32(self.count);
        w.put_i32(self.join_condition);
        w.put_bool(self.is_weekly_growth_disabled);
        w.put_vec_len(self.selected.len());
        for s in &self.selected {
            w.put_i32(*s);
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ArtifactMetadata {
    pub radius: i32,
    pub capture_condition: i32,
    pub selected: Vec<i32>,
}

impl ArtifactMetadata {
    fn write(&self, w: &mut BeWriter) {
        w.put_i32(self.radius);
        w.put_i32(self.capture_condition);
        w.put_vec_len(self.selected.len());
        for s in &self.selected {
            w.put_i32(*s);
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ResourceMetadata {
    pub count: i32,
}

impl ResourceMetadata {
    fn write(&self, w: &mut BeWriter) {
        w.put_i32(self.count);
    }
}

#[derive(Debug, Clone, Default)]
pub struct DailyEvent {
    pub message: String,
    pub human_player_colors: u8,
    pub computer_player_colors: u8,
    pub first_occurrence_day: u32,
    pub repeat_period_in_days: u32,
    pub resources: Funds,
}

impl DailyEvent {
    fn write(&self, w: &mut BeWriter) {
        w.put_str(&self.message);
        w.put_u8(self.human_player_colors);
        w.put_u8(self.computer_player_colors);
        w.put_u32(self.first_occurrence_day);
        w.put_u32(self.repeat_period_in_days);
        self.resources.write(w);
    }
}

#[derive(Debug, Clone)]
pub struct MapFormat {
    pub is_campaign: bool,
    pub difficulty: u8,
    pub available_player_colors: u8,
    pub human_player_colors: u8,
    pub computer_player_colors: u8,
    pub alliances: Vec<u8>,
    pub player_race: [u8; 6],
    pub victory_condition_type: u8,
    pub victory_for_ai: bool,
    pub allow_normal_victory: bool,
    pub victory_condition_metadata: Vec<u32>,
    pub loss_condition_type: u8,
    pub loss_condition_metadata: Vec<u32>,
    pub width: i32,
    pub name: String,
    pub description: String,
    pub creator_notes: String,
    pub tiles: Vec<TileInfo>,
    pub daily_events: Vec<DailyEvent>,
    pub rumors: Vec<String>,
    pub castle_metadata: BTreeMap<u32, CastleMetadata>,
    pub hero_metadata: BTreeMap<u32, HeroMetadata>,
    pub sphinx_metadata: BTreeMap<u32, SphinxMetadata>,
    pub sign_metadata: BTreeMap<u32, SignMetadata>,
    pub adventure_map_event_metadata: BTreeMap<u32, AdventureMapEventMetadata>,
    pub capturable_objects_metadata: BTreeMap<u32, CapturableObjectMetadata>,
    pub monster_metadata: BTreeMap<u32, MonsterMetadata>,
    pub artifact_metadata: BTreeMap<u32, ArtifactMetadata>,
    pub resource_metadata: BTreeMap<u32, ResourceMetadata>,
}

impl MapFormat {
    pub fn write(&self) -> Result<Vec<u8>> {
        if self.tiles.len() != (self.width as usize) * (self.width as usize) {
            return Err(Error::invalid("tile count does not match width²"));
        }

        let mut file = BeWriter::new();
        for b in MAGIC {
            file.put_u8(*b);
        }

        file.put_u16(CURRENT_VERSION);
        file.put_bool(self.is_campaign);
        file.put_u8(self.difficulty);
        file.put_u8(self.available_player_colors);
        file.put_u8(self.human_player_colors);
        file.put_u8(self.computer_player_colors);
        file.put_vec_len(self.alliances.len());
        for a in &self.alliances {
            file.put_u8(*a);
        }
        file.put_array_u8(&self.player_race);
        file.put_u8(self.victory_condition_type);
        file.put_bool(self.victory_for_ai);
        file.put_bool(self.allow_normal_victory);
        file.put_vec_len(self.victory_condition_metadata.len());
        for v in &self.victory_condition_metadata {
            file.put_u32(*v);
        }
        file.put_u8(self.loss_condition_type);
        file.put_vec_len(self.loss_condition_metadata.len());
        for v in &self.loss_condition_metadata {
            file.put_u32(*v);
        }
        file.put_i32(self.width);
        file.put_u8(LANGUAGE_ENGLISH);
        file.put_str(&self.name);
        file.put_str(&self.description);
        file.put_str(&self.creator_notes);
        file.put_vec_len(0); // translations

        let compressed = zlib_compress(&compressed_body(self))?;
        let mut out = file.into_inner();
        out.extend_from_slice(&compressed);
        Ok(out)
    }
}

fn write_uid_map<T>(w: &mut BeWriter, map: &BTreeMap<u32, T>, write: impl Fn(&T, &mut BeWriter)) {
    w.put_vec_len(map.len());
    for (k, v) in map {
        w.put_u32(*k);
        write(v, w);
    }
}

fn compressed_body(map: &MapFormat) -> Vec<u8> {
    let mut body = BeWriter::new();
    body.put_vec_len(0); // additionalInfo
    body.put_vec_len(map.tiles.len());
    for tile in &map.tiles {
        body.put_u16(tile.terrain_index);
        body.put_u8(tile.terrain_flags);
        body.put_vec_len(tile.objects.len());
        for obj in &tile.objects {
            body.put_u32(obj.id);
            body.put_u8(obj.group);
            body.put_u32(obj.index);
        }
    }
    body.put_vec_len(map.daily_events.len());
    for e in &map.daily_events {
        e.write(&mut body);
    }
    body.put_vec_len(map.rumors.len());
    for r in &map.rumors {
        body.put_str(r);
    }
    write_uid_map(&mut body, &map.castle_metadata, CastleMetadata::write);
    write_uid_map(&mut body, &map.hero_metadata, HeroMetadata::write);
    write_uid_map(&mut body, &map.sphinx_metadata, SphinxMetadata::write);
    write_uid_map(&mut body, &map.sign_metadata, SignMetadata::write);
    write_uid_map(
        &mut body,
        &map.adventure_map_event_metadata,
        AdventureMapEventMetadata::write,
    );
    body.put_vec_len(0); // selectionObjectMetadata
    write_uid_map(
        &mut body,
        &map.capturable_objects_metadata,
        CapturableObjectMetadata::write,
    );
    write_uid_map(&mut body, &map.monster_metadata, MonsterMetadata::write);
    write_uid_map(&mut body, &map.artifact_metadata, ArtifactMetadata::write);
    write_uid_map(&mut body, &map.resource_metadata, ResourceMetadata::write);
    body.put_vec_len(0); // translationInfo
    body.into_inner()
}

fn zlib_compress(data: &[u8]) -> Result<Vec<u8>> {
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
    enc.write_all(data)?;
    Ok(enc.finish()?)
}

fn zlib_decompress(data: &[u8]) -> Result<Vec<u8>> {
    let mut dec = ZlibDecoder::new(data);
    let mut out = Vec::new();
    dec.read_to_end(&mut out)?;
    Ok(out)
}

#[derive(Debug)]
pub struct Inspected {
    pub version: u16,
    pub width: i32,
    pub name: String,
    pub tile_count: usize,
    pub object_count: usize,
    /// `(group, index)` for every placed object, in tile order.
    pub objects: Vec<(u8, u32)>,
}

/// Structural check: magic, version, decompressed tile count equals width².
pub fn inspect(bytes: &[u8]) -> Result<Inspected> {
    if bytes.len() < 8 || &bytes[0..6] != MAGIC {
        return Err(Error::invalid("not an fh2m file (missing h2map magic)"));
    }
    let mut r = BeReader::new(&bytes[6..]);
    let version = r.get_u16().map_err(Error::invalid)?;
    if !(MIN_SUPPORTED_VERSION..=CURRENT_VERSION).contains(&version) {
        return Err(Error::invalid(format!("unsupported fh2m version {version}")));
    }
    let _ = r.get_u8().map_err(Error::invalid)?;
    let _ = r.get_u8().map_err(Error::invalid)?;
    let _ = r.get_u8().map_err(Error::invalid)?;
    let _ = r.get_u8().map_err(Error::invalid)?;
    let _ = r.get_u8().map_err(Error::invalid)?;
    let n_alliances = r.get_u32().map_err(Error::invalid)? as usize;
    for _ in 0..n_alliances {
        r.get_u8().map_err(Error::invalid)?;
    }
    let race_len = r.get_u32().map_err(Error::invalid)?;
    if race_len != 6 {
        return Err(Error::invalid(format!("playerRace array length {race_len}, expected 6")));
    }
    for _ in 0..6 {
        r.get_u8().map_err(Error::invalid)?;
    }
    let _ = r.get_u8().map_err(Error::invalid)?;
    let _ = r.get_u8().map_err(Error::invalid)?;
    let _ = r.get_u8().map_err(Error::invalid)?;
    let n_vic = r.get_u32().map_err(Error::invalid)? as usize;
    for _ in 0..n_vic {
        r.get_u32().map_err(Error::invalid)?;
    }
    let _ = r.get_u8().map_err(Error::invalid)?;
    let n_loss = r.get_u32().map_err(Error::invalid)? as usize;
    for _ in 0..n_loss {
        r.get_u32().map_err(Error::invalid)?;
    }
    let width = r.get_i32().map_err(Error::invalid)?;
    let _ = r.get_u8().map_err(Error::invalid)?;
    let name = r.get_str().map_err(Error::invalid)?;
    let _ = r.get_str().map_err(Error::invalid)?;
    let _ = r.get_str().map_err(Error::invalid)?;
    let n_tr = r.get_u32().map_err(Error::invalid)?;
    if n_tr != 0 {
        return Err(Error::invalid("unexpected translations in header"));
    }

    let header_consumed = bytes.len() - 6 - r.remaining();
    let compressed = &bytes[6 + header_consumed..];
    let body = zlib_decompress(compressed)?;
    let mut b = BeReader::new(&body);
    let extra = b.get_u32().map_err(Error::invalid)?;
    if extra != 0 {
        return Err(Error::invalid("additionalInfo should be empty in this writer"));
    }
    let tile_count = b.get_u32().map_err(Error::invalid)? as usize;
    let expected = (width as usize) * (width as usize);
    if tile_count != expected {
        return Err(Error::invalid(format!(
            "tile count {tile_count} != width² {expected}"
        )));
    }

    let mut object_count = 0usize;
    let mut objects = Vec::new();
    for _ in 0..tile_count {
        let _ = b.get_u16().map_err(Error::invalid)?;
        let _ = b.get_u8().map_err(Error::invalid)?;
        let nobj = b.get_u32().map_err(Error::invalid)? as usize;
        object_count += nobj;
        for _ in 0..nobj {
            let _ = b.get_u32().map_err(Error::invalid)?;
            let group = b.get_u8().map_err(Error::invalid)?;
            let index = b.get_u32().map_err(Error::invalid)?;
            objects.push((group, index));
        }
    }

    Ok(Inspected {
        version,
        width,
        name,
        tile_count,
        object_count,
        objects,
    })
}
