use std::collections::{BTreeMap, HashMap, HashSet};

use crate::catalog::{
    catalog, icn_set_name, CatalogObject, GROUP_ADVENTURE_ARTIFACTS, GROUP_ADVENTURE_MISCELLANEOUS,
    GROUP_ADVENTURE_WATER, GROUP_KINGDOM_HEROES, GROUP_KINGDOM_TOWNS, GROUP_LANDSCAPE_FLAGS,
    GROUP_LANDSCAPE_TOWN_BASEMENTS, GROUP_MONSTERS, GROUP_ROADS, GROUP_STREAMS, ICN_BOAT32, ICN_ROAD,
    ICN_STREAM, LAYER_SHADOW,
};
use crate::error::Result;
use crate::fh2m::{
    AdventureMapEventMetadata, ArtifactMetadata, CapturableObjectMetadata, CastleMetadata, DailyEvent, Funds,
    HeroMetadata, MapFormat, MonsterMetadata, SignMetadata, SphinxMetadata, TileInfo, TileObjectInfo, BUILD_CAPTAIN,
    BUILD_CASTLE, BUILD_LEFTTURRET, BUILD_MAGEGUILD1, BUILD_MAGEGUILD2, BUILD_MAGEGUILD3, BUILD_MAGEGUILD4,
    BUILD_MAGEGUILD5, BUILD_MARKETPLACE, BUILD_MOAT, BUILD_RIGHTTURRET, BUILD_SHIPYARD, BUILD_SPEC, BUILD_STATUE,
    BUILD_TAVERN, BUILD_TENT, BUILD_THIEVESGUILD, BUILD_WEL2, BUILD_WELL, DWELLING_MONSTER1, DWELLING_MONSTER2,
    DWELLING_MONSTER3, DWELLING_MONSTER4, DWELLING_MONSTER5, DWELLING_MONSTER6, DWELLING_UPGRADE2, DWELLING_UPGRADE3,
    DWELLING_UPGRADE4, DWELLING_UPGRADE5, DWELLING_UPGRADE6,
};
use crate::mp2::{
    color_bit, i32_le, index_to_race, is_monster_type, le16, le32, object_name, Mp2Map, Mp2Part, OBJ_ARTIFACT,
    OBJ_BOAT, OBJ_BOTTLE, OBJ_CASTLE, OBJ_EVENT, OBJ_HERO, OBJ_JAIL, OBJ_RANDOM_CASTLE, OBJ_RANDOM_TOWN,
    OBJ_RANDOM_ULTIMATE_ARTIFACT, OBJ_SIGN, OBJ_SPHINX, MP2_CASTLE_STRUCTURE_SIZE, MP2_EVENT_MIN_SIZE,
    MP2_HEROES_STRUCTURE_SIZE, MP2_RIDDLE_MIN_SIZE, MP2_SIGN_MIN_SIZE,
};

#[derive(Debug, Clone)]
pub struct Converted {
    pub name: String,
    pub width: u32,
    pub bytes: Vec<u8>,
    pub warnings: Vec<String>,
}

pub fn convert_bytes(input: &[u8]) -> Result<Converted> {
    let mp2 = Mp2Map::parse(input)?;
    convert_map(&mp2)
}

struct Placed {
    tile: usize,
    id: u32,
    group: u8,
    index: u32,
    object_type: u16,
    mp2_uid: u32,
}

#[derive(Clone)]
struct LocatedPart {
    tile: usize,
    x: i32,
    y: i32,
    icn_type: u8,
    icn_index: u16,
    uid: u32,
    layer: u8,
}

pub fn convert_map(mp2: &Mp2Map) -> Result<Converted> {
    let mut warnings = Vec::new();
    let cat = catalog();
    let width = mp2.width as i32;

    let mut located = Vec::new();
    for (ti, tile) in mp2.tiles.iter().enumerate() {
        let x = (ti as i32) % width;
        let y = (ti as i32) / width;
        for p in &tile.parts {
            located.push(LocatedPart {
                tile: ti,
                x,
                y,
                icn_type: p.icn_type,
                icn_index: p.icn_index as u16,
                uid: p.uid,
                layer: p.layer,
            });
        }
    }

    let mut used = vec![false; located.len()];
    let mut placed: Vec<Placed> = Vec::new();
    let mut used_ids: HashSet<u32> = HashSet::new();

    let place = |placed: &mut Vec<Placed>, used_ids: &mut HashSet<u32>, tile: usize, mp2_uid: u32, group: u8, index: u32, object_type: u16| {
        let preferred = fh2m_uid(mp2_uid);
        let share = group == GROUP_LANDSCAPE_TOWN_BASEMENTS
            || group == GROUP_LANDSCAPE_FLAGS
            || group == GROUP_KINGDOM_TOWNS;
        let id = if share || !used_ids.contains(&preferred) {
            preferred.max(1)
        } else {
            let mut n = used_ids.iter().copied().max().unwrap_or(0).saturating_add(1).max(1);
            while used_ids.contains(&n) {
                n = n.saturating_add(1);
            }
            n
        };
        used_ids.insert(id);
        placed.push(Placed {
            tile,
            id,
            group,
            index,
            object_type,
            mp2_uid,
        });
    };

    // Roads and streams: one catalog object per tile, matched by the (0,0) sprite.
    // Extra neighbor sprites in the catalog are editor stamps; original maps store one sprite per tile.
    for (pi, part) in located.iter().enumerate() {
        if used[pi] {
            continue;
        }
        let group = if part.icn_type == ICN_ROAD {
            GROUP_ROADS
        } else if part.icn_type == ICN_STREAM {
            GROUP_STREAMS
        } else {
            continue;
        };
        if let Some(obj) = best_origin_match(cat.group_objects(group), part.icn_type, part.icn_index) {
            used[pi] = true;
            place(
                &mut placed,
                &mut used_ids,
                part.tile,
                part.uid,
                obj.group,
                obj.index,
                obj.object_type,
            );
        }
    }

    // Remaining parts by UID, then leftovers across the whole map.
    // Original maps often put "top" sprites on the ground layer, so ignore is_top.
    let mut by_uid: HashMap<u32, Vec<usize>> = HashMap::new();
    for (pi, part) in located.iter().enumerate() {
        if used[pi] {
            continue;
        }
        by_uid.entry(part.uid).or_default().push(pi);
    }

    let mut uid_list: Vec<u32> = by_uid.keys().copied().collect();
    uid_list.sort_unstable();

    for uid in uid_list {
        let idxs = by_uid.get(&uid).cloned().unwrap_or_default();
        loop {
            let Some((obj, origin, matched)) = best_match_in(cat, &located, &used, &idxs, width) else {
                break;
            };
            let origin_tile = (origin.0 + origin.1 * width) as usize;
            if origin_tile >= mp2.tiles.len() {
                break;
            }
            for qi in &matched {
                used[*qi] = true;
            }
            place(
                &mut placed,
                &mut used_ids,
                origin_tile,
                uid,
                obj.group,
                obj.index,
                obj.object_type,
            );
        }
    }

    let leftover: Vec<usize> = used
        .iter()
        .enumerate()
        .filter_map(|(i, u)| if *u { None } else { Some(i) })
        .collect();
    if !leftover.is_empty() {
        loop {
            let Some((obj, origin, matched)) = best_match_in(cat, &located, &used, &leftover, width) else {
                break;
            };
            let origin_tile = (origin.0 + origin.1 * width) as usize;
            if origin_tile >= mp2.tiles.len() {
                break;
            }
            for qi in &matched {
                used[*qi] = true;
            }
            let uid = located[matched[0]].uid;
            place(
                &mut placed,
                &mut used_ids,
                origin_tile,
                uid,
                obj.group,
                obj.index,
                obj.object_type,
            );
        }
    }

    // Original editor stores empty boats as OBJNWAT2:23 with tile type OBJ_BOAT.
    // fheroes2 play-load rewrites them to BOAT32:18; do the same so they hit the catalog.
    if let Some(boat) = default_original_boat(cat) {
        let already: HashSet<usize> = placed
            .iter()
            .filter(|p| p.object_type == OBJ_BOAT as u16)
            .map(|p| p.tile)
            .collect();
        for (ti, tile) in mp2.tiles.iter().enumerate() {
            if tile.map_object_type != OBJ_BOAT || already.contains(&ti) {
                continue;
            }
            let uid = located
                .iter()
                .enumerate()
                .find(|(i, p)| p.tile == ti && !used[*i])
                .map(|(_, p)| p.uid)
                .or_else(|| tile.parts.first().map(|p| p.uid))
                .unwrap_or(ti as u32);
            for (pi, part) in located.iter().enumerate() {
                if part.tile == ti {
                    used[pi] = true;
                }
            }
            place(
                &mut placed,
                &mut used_ids,
                ti,
                uid,
                boat.group,
                boat.index,
                boat.object_type,
            );
        }
    }

    let unmatched: Vec<&LocatedPart> = located
        .iter()
        .enumerate()
        .filter(|(i, p)| !used[*i] && p.icn_type != ICN_ROAD && p.icn_type != ICN_STREAM)
        .map(|(_, p)| p)
        .collect();
    push_unmatched_warnings(&mut warnings, &unmatched, &placed, cat, width);

    let mut tiles: Vec<TileInfo> = mp2
        .tiles
        .iter()
        .map(|t| TileInfo {
            terrain_index: t.terrain_image_index,
            terrain_flags: t.terrain_flags,
            objects: Vec::new(),
        })
        .collect();

    for p in &placed {
        tiles[p.tile].objects.push(TileObjectInfo {
            id: p.id,
            group: p.group,
            index: p.index,
        });
    }

    // fheroes2 loads objects in UID order; equal UIDs keep this list order.
    // Basement must be placed before the town so castle walls draw on top of the courtyard.
    for tile in &mut tiles {
        tile.objects.sort_by_key(|o| match o.group {
            GROUP_LANDSCAPE_TOWN_BASEMENTS => 0u8,
            GROUP_LANDSCAPE_FLAGS => 1,
            GROUP_KINGDOM_TOWNS => 2,
            GROUP_KINGDOM_HEROES => 3,
            _ => 1,
        });
    }

    let mut castle_metadata = BTreeMap::new();
    let mut hero_metadata = BTreeMap::new();
    let mut sphinx_metadata = BTreeMap::new();
    let mut sign_metadata = BTreeMap::new();
    let mut event_metadata = BTreeMap::new();
    let mut capturable_metadata = BTreeMap::new();
    let mut monster_metadata = BTreeMap::new();
    let mut artifact_metadata = BTreeMap::new();

    // Default castle/hero metadata required by the editor.
    for p in &placed {
        if p.group == GROUP_KINGDOM_TOWNS {
            let is_castle = cat
                .get(p.group, p.index)
                .map(|o| o.metadata[1] != 0)
                .unwrap_or(true);
            castle_metadata
                .entry(p.id)
                .or_insert_with(|| CastleMetadata::default_town_or_castle(is_castle));
        } else if p.group == GROUP_KINGDOM_HEROES {
            let mut hm = HeroMetadata::default();
            if let Some(obj) = cat.get(p.group, p.index) {
                hm.race = index_to_race(obj.metadata[1] as u8);
            }
            hero_metadata.entry(p.id).or_insert(hm);
        } else if p.group == GROUP_ADVENTURE_MISCELLANEOUS {
            if let Some(obj) = cat.get(p.group, p.index) {
                if obj.object_type == OBJ_JAIL as u16 {
                    let mut hm = HeroMetadata::default();
                    hm.race = 1 << 7;
                    hero_metadata.entry(p.id).or_insert(hm);
                }
            }
        }
    }

    let placed_by_tile: HashMap<usize, Vec<&Placed>> = {
        let mut m: HashMap<usize, Vec<&Placed>> = HashMap::new();
        for p in &placed {
            m.entry(p.tile).or_default().push(p);
        }
        m
    };

    for block in &mp2.info_blocks {
        let Some(ti) = block.tile_index else { continue };
        let Some(list) = placed_by_tile.get(&ti) else { continue };
        let obj_type = mp2.tiles[ti].map_object_type;
        match obj_type {
            OBJ_CASTLE | OBJ_RANDOM_TOWN | OBJ_RANDOM_CASTLE => {
                if let Some(p) = list.iter().find(|p| p.group == GROUP_KINGDOM_TOWNS) {
                    if let Some(meta) = parse_castle(&block.data) {
                        castle_metadata.insert(p.id, meta);
                    }
                }
            }
            OBJ_HERO | OBJ_JAIL => {
                if let Some(p) = list.iter().find(|p| {
                    p.group == GROUP_KINGDOM_HEROES
                        || (p.group == GROUP_ADVENTURE_MISCELLANEOUS && p.object_type == OBJ_JAIL as u16)
                }) {
                    let race = if obj_type == OBJ_JAIL {
                        block.data.get(60).copied().map(index_to_race).unwrap_or(1 << 7)
                    } else {
                        hero_race_from_tile(&mp2.tiles[ti].parts)
                    };
                    if let Some(mut meta) = parse_hero(&block.data, race) {
                        if p.group == GROUP_KINGDOM_HEROES {
                            if let Some(obj) = cat.get(p.group, p.index) {
                                meta.race = index_to_race(obj.metadata[1] as u8);
                            }
                        }
                        hero_metadata.insert(p.id, meta);
                    }
                }
            }
            OBJ_SIGN | OBJ_BOTTLE => {
                if let Some(p) = list.first() {
                    if let Some(msg) = parse_sign(&block.data) {
                        sign_metadata.insert(p.id, SignMetadata { message: msg });
                    }
                }
            }
            OBJ_EVENT => {
                if let Some(p) = list.first() {
                    if let Some(meta) = parse_event(&block.data) {
                        event_metadata.insert(p.id, meta);
                    }
                }
            }
            OBJ_SPHINX => {
                if let Some(p) = list.first() {
                    if let Some(meta) = parse_sphinx(&block.data) {
                        sphinx_metadata.insert(p.id, meta);
                    }
                }
            }
            _ => {}
        }
    }

    for (ti, tile) in mp2.tiles.iter().enumerate() {
        let Some(list) = placed_by_tile.get(&ti) else { continue };
        if is_monster_type(tile.map_object_type) {
            if let Some(p) = list.iter().find(|p| p.group == GROUP_MONSTERS) {
                let count = tile.quantity() as i32;
                if count > 0 {
                    monster_metadata.insert(
                        p.id,
                        MonsterMetadata {
                            count,
                            ..MonsterMetadata::default()
                        },
                    );
                }
            }
        }
        if tile.map_object_type == OBJ_RANDOM_ULTIMATE_ARTIFACT {
            if let Some(p) = list.first() {
                artifact_metadata.insert(
                    p.id,
                    ArtifactMetadata {
                        radius: tile.quantity() as i32,
                        ..ArtifactMetadata::default()
                    },
                );
            }
        }
        if tile.map_object_type == OBJ_ARTIFACT {
            // Spell scroll stores a spell id in quantity.
            let qty = tile.quantity() as i32;
            if qty > 0 {
                if let Some(p) = list.first() {
                    artifact_metadata.insert(
                        p.id,
                        ArtifactMetadata {
                            selected: vec![qty],
                            ..ArtifactMetadata::default()
                        },
                    );
                }
            }
        }
    }

    for p in &placed {
        if p.group == GROUP_KINGDOM_TOWNS {
            let is_castle = cat
                .get(p.group, p.index)
                .map(|o| o.metadata[1] != 0)
                .unwrap_or(true);
            let meta = castle_metadata
                .entry(p.id)
                .or_insert_with(|| CastleMetadata::default_town_or_castle(is_castle));
            meta.built_buildings
                .retain(|b| *b != BUILD_CASTLE && *b != BUILD_TENT);
            meta.built_buildings
                .push(if is_castle { BUILD_CASTLE } else { BUILD_TENT });
            if meta.defender_monster_type.iter().all(|t| *t == 0) {
                meta.defender_monster_type = [-1; 5];
                meta.defender_monster_count = [0; 5];
            }
        } else if p.group == GROUP_MONSTERS {
            monster_metadata.entry(p.id).or_default();
        } else if p.group == GROUP_ADVENTURE_ARTIFACTS {
            artifact_metadata.entry(p.id).or_default();
        } else if p.object_type == OBJ_EVENT as u16 {
            event_metadata.entry(p.id).or_default();
        } else if p.object_type == OBJ_SIGN as u16 || p.object_type == OBJ_BOTTLE as u16 {
            sign_metadata.entry(p.id).or_default();
        } else if p.object_type == OBJ_SPHINX as u16 {
            sphinx_metadata.entry(p.id).or_insert_with(|| SphinxMetadata {
                riddle: String::new(),
                ..SphinxMetadata::default()
            });
        }
    }

    // Capturable objects: mines, sawmills, labs, lighthouses. Town color comes from flags.
    for cap in &mp2.captures {
        let ti = (cap.x + cap.y * width) as usize;
        if let Some(list) = placed_by_tile.get(&ti) {
            if let Some(p) = list.iter().find(|p| {
                p.group != GROUP_ROADS
                    && p.group != GROUP_STREAMS
                    && p.group != GROUP_LANDSCAPE_FLAGS
                    && p.group != GROUP_LANDSCAPE_TOWN_BASEMENTS
                    && p.group != GROUP_KINGDOM_TOWNS
            }) {
                let color = flag_color_near(mp2, ti, width).unwrap_or(0);
                capturable_metadata.insert(
                    p.id,
                    CapturableObjectMetadata { owner_color: color },
                );
            }
        }
    }

    let daily_events = mp2
        .daily_events
        .iter()
        .filter_map(|b| parse_daily_event(b))
        .collect();

    let (victory_type, victory_for_ai, allow_normal, victory_meta) = map_victory(mp2);
    let (loss_type, loss_meta) = map_loss(mp2);

    let fh2m = MapFormat {
        is_campaign: false,
        difficulty: mp2.difficulty,
        available_player_colors: mp2.available_colors,
        human_player_colors: mp2.human_colors,
        computer_player_colors: mp2.computer_colors,
        alliances: Vec::new(),
        player_race: mp2.player_race,
        victory_condition_type: victory_type,
        victory_for_ai,
        allow_normal_victory: allow_normal,
        victory_condition_metadata: victory_meta,
        loss_condition_type: loss_type,
        loss_condition_metadata: loss_meta,
        width,
        name: mp2.name.clone(),
        description: mp2.description.clone(),
        creator_notes: "Converted from MP2 by mp2fh2m.".to_string(),
        tiles,
        daily_events,
        rumors: mp2.rumors.clone(),
        castle_metadata,
        hero_metadata,
        sphinx_metadata,
        sign_metadata,
        adventure_map_event_metadata: event_metadata,
        capturable_objects_metadata: capturable_metadata,
        monster_metadata,
        artifact_metadata,
        resource_metadata: BTreeMap::new(),
    };

    let bytes = fh2m.write()?;
    Ok(Converted {
        name: mp2.name.clone(),
        width: mp2.width,
        bytes,
        warnings,
    })
}

fn fh2m_uid(mp2_uid: u32) -> u32 {
    mp2_uid.saturating_add(1)
}

fn counted_name(n: usize, singular: &str) -> String {
    if n == 1 {
        return format!("1 {singular}");
    }
    let plural = if singular.ends_with('s') {
        singular.to_string()
    } else {
        format!("{singular}s")
    };
    format!("{n} {plural}")
}

fn format_coords(pts: &mut Vec<(i32, i32)>) -> String {
    pts.sort_unstable();
    pts.dedup();
    const LIMIT: usize = 6;
    let extra = pts.len().saturating_sub(LIMIT);
    let shown: Vec<String> = pts.iter().take(LIMIT).map(|(x, y)| format!("({x},{y})")).collect();
    if extra > 0 {
        format!("{} and {extra} more", shown.join(", "))
    } else {
        shown.join(", ")
    }
}

fn parent_for_uid<'a>(placed: &'a [Placed], uid: u32) -> Option<&'a Placed> {
    let mut best: Option<&Placed> = None;
    for p in placed {
        if p.mp2_uid != uid {
            continue;
        }
        let rank = match p.group {
            GROUP_KINGDOM_TOWNS => 4u8,
            GROUP_KINGDOM_HEROES | GROUP_MONSTERS => 3,
            GROUP_LANDSCAPE_FLAGS | GROUP_LANDSCAPE_TOWN_BASEMENTS | GROUP_ROADS | GROUP_STREAMS => 0,
            _ => 2,
        };
        let better = match best {
            None => true,
            Some(prev) => {
                let prev_rank = match prev.group {
                    GROUP_KINGDOM_TOWNS => 4u8,
                    GROUP_KINGDOM_HEROES | GROUP_MONSTERS => 3,
                    GROUP_LANDSCAPE_FLAGS | GROUP_LANDSCAPE_TOWN_BASEMENTS | GROUP_ROADS | GROUP_STREAMS => 0,
                    _ => 2,
                };
                rank > prev_rank
            }
        };
        if better {
            best = Some(p);
        }
    }
    best
}

fn push_unmatched_warnings(
    warnings: &mut Vec<String>,
    unmatched: &[&LocatedPart],
    placed: &[Placed],
    cat: &crate::catalog::Catalog,
    width: i32,
) {
    if unmatched.is_empty() {
        return;
    }

    struct ExtraGroup {
        object_type: u16,
        sprites: usize,
        origins: Vec<(i32, i32)>,
        overlay: bool,
    }
    struct DroppedGroup {
        in_catalog: bool,
        icn_type: u8,
        objects: usize,
        sprites: usize,
        origins: Vec<(i32, i32)>,
    }

    let mut extras: HashMap<u16, ExtraGroup> = HashMap::new();
    let mut dropped: HashMap<(bool, u8), DroppedGroup> = HashMap::new();

    let mut by_uid: HashMap<u32, Vec<&LocatedPart>> = HashMap::new();
    for part in unmatched {
        by_uid.entry(part.uid).or_default().push(*part);
    }

    for (uid, parts) in by_uid {
        if let Some(parent) = parent_for_uid(placed, uid) {
            let ox = (parent.tile as i32) % width;
            let oy = (parent.tile as i32) / width;
            let overlay = parts.iter().all(|p| p.layer == LAYER_SHADOW || p.layer == 3);
            let g = extras.entry(parent.object_type).or_insert(ExtraGroup {
                object_type: parent.object_type,
                sprites: 0,
                origins: Vec::new(),
                overlay: true,
            });
            g.sprites += parts.len();
            g.origins.push((ox, oy));
            g.overlay &= overlay;
            continue;
        }

        let in_catalog = parts.iter().any(|p| !cat.candidates(p.icn_type, p.icn_index).is_empty());
        let icn_type = parts[0].icn_type;
        let (x, y) = parts
            .iter()
            .min_by_key(|p| (p.y, p.x))
            .map(|p| (p.x, p.y))
            .unwrap_or((0, 0));
        let g = dropped.entry((in_catalog, icn_type)).or_insert(DroppedGroup {
            in_catalog,
            icn_type,
            objects: 0,
            sprites: 0,
            origins: Vec::new(),
        });
        g.objects += 1;
        g.sprites += parts.len();
        g.origins.push((x, y));
    }

    let mut extra_list: Vec<ExtraGroup> = extras.into_values().collect();
    extra_list.sort_by(|a, b| b.sprites.cmp(&a.sprites).then(a.object_type.cmp(&b.object_type)));
    for mut g in extra_list {
        let name = object_name(g.object_type);
        let nobj = g.origins.len();
        let objects = counted_name(nobj, name);
        let coords = format_coords(&mut g.origins);
        let kind = if g.overlay {
            "edge overlay tiles"
        } else {
            "extra sprites"
        };
        let verb = if nobj == 1 { "is" } else { "are" };
        warnings.push(format!(
            "{objects} {verb} on the map. Original-editor {kind} ({n} sprite{s}) were omitted because the fheroes2 catalog does not define them. At {coords}.",
            n = g.sprites,
            s = if g.sprites == 1 { "" } else { "s" },
        ));
    }

    let mut drop_list: Vec<DroppedGroup> = dropped.into_values().collect();
    drop_list.sort_by(|a, b| b.sprites.cmp(&a.sprites).then(a.icn_type.cmp(&b.icn_type)));
    for mut g in drop_list {
        let set = icn_set_name(g.icn_type);
        let coords = format_coords(&mut g.origins);
        if g.in_catalog {
            warnings.push(format!(
                "Omitted {} incomplete {set} stamp{} ({n} sprite{s}) because neighboring tiles required by the catalog were missing. At {coords}.",
                g.objects,
                if g.objects == 1 { "" } else { "s" },
                n = g.sprites,
                s = if g.sprites == 1 { "" } else { "s" },
            ));
        } else {
            warnings.push(format!(
                "Omitted {} {set} sprite{} with no matching fheroes2 catalog object. At {coords}.",
                g.sprites,
                if g.sprites == 1 { "" } else { "s" },
            ));
        }
    }
}

fn default_original_boat(cat: &crate::catalog::Catalog) -> Option<&CatalogObject> {
    cat.group_objects(GROUP_ADVENTURE_WATER).iter().find(|obj| {
        obj.object_type == OBJ_BOAT as u16
            && obj.parts.iter().any(|p| {
                p.dx == 0 && p.dy == 0 && p.icn_type == ICN_BOAT32 && p.icn_index == 18
            })
    })
}

fn best_origin_match(objects: &[CatalogObject], icn_type: u8, icn_index: u16) -> Option<&CatalogObject> {
    let mut best: Option<&CatalogObject> = None;
    for obj in objects {
        let Some(main) = obj.main() else { continue };
        if main.dx != 0 || main.dy != 0 {
            continue;
        }
        if main.icn_type != icn_type || main.icn_index != icn_index {
            continue;
        }
        match best {
            None => best = Some(obj),
            Some(prev) => {
                if obj.parts.len() < prev.parts.len() {
                    best = Some(obj);
                }
            }
        }
    }
    best
}

fn best_match_in<'a>(
    cat: &'a crate::catalog::Catalog,
    located: &[LocatedPart],
    used: &[bool],
    idxs: &[usize],
    width: i32,
) -> Option<(&'a CatalogObject, (i32, i32), Vec<usize>)> {
    let mut best_obj: Option<&CatalogObject> = None;
    let mut best_score = 0usize;
    let mut best_origin = (0i32, 0i32);
    let mut best_matched: Vec<usize> = Vec::new();

    for &pi in idxs {
        if used[pi] {
            continue;
        }
        let part = &located[pi];
        if part.icn_type == ICN_ROAD || part.icn_type == ICN_STREAM {
            continue;
        }
        for &(g, oi) in cat.candidates(part.icn_type, part.icn_index) {
            if g == GROUP_ROADS || g == GROUP_STREAMS {
                continue;
            }
            let Some(obj) = cat.get(g, oi) else { continue };
            if obj.parts.is_empty() {
                continue;
            }
            let Some(main) = obj.main() else { continue };
            for cat_part in obj
                .parts
                .iter()
                .filter(|cp| cp.icn_type == part.icn_type && cp.icn_index == part.icn_index)
            {
                let ox = part.x - cat_part.dx as i32;
                let oy = part.y - cat_part.dy as i32;
                let main_x = ox + main.dx as i32;
                let main_y = oy + main.dy as i32;
                if main_x < 0 || main_y < 0 || main_x >= width || main_y >= width {
                    continue;
                }

                let mut matched = Vec::new();
                let mut ok = true;
                for cp in &obj.parts {
                    let tx = ox + cp.dx as i32;
                    let ty = oy + cp.dy as i32;
                    let found = idxs.iter().copied().find(|&qi| {
                        if used[qi] && !matched.contains(&qi) {
                            return false;
                        }
                        let q = &located[qi];
                        q.x == tx && q.y == ty && q.icn_type == cp.icn_type && q.icn_index == cp.icn_index
                    });
                    if cp.layer != LAYER_SHADOW {
                        if found.is_none() {
                            ok = false;
                            break;
                        }
                    }
                    if let Some(qi) = found {
                        if !matched.contains(&qi) {
                            matched.push(qi);
                        }
                    }
                }
                if !ok || matched.is_empty() {
                    continue;
                }
                let score = matched.len() * 10 + obj.parts.len();
                let better = best_obj.is_none()
                    || score > best_score
                    || (score == best_score && obj.parts.len() > best_obj.map(|o| o.parts.len()).unwrap_or(0));
                if better {
                    best_score = score;
                    best_obj = Some(obj);
                    best_origin = (ox, oy);
                    best_matched = matched;
                }
            }
        }
    }

    best_obj.map(|obj| (obj, best_origin, best_matched))
}

fn hero_race_from_tile(parts: &[Mp2Part]) -> u8 {
    for p in parts {
        if p.icn_type == crate::catalog::ICN_MINIHERO {
            let race_idx = p.icn_index % 7;
            let idx = if race_idx == 6 { 7 } else { race_idx };
            return index_to_race(idx);
        }
    }
    1 << 7
}

fn flag_color_near(mp2: &Mp2Map, tile: usize, width: i32) -> Option<u8> {
    let x = (tile as i32) % width;
    let y = (tile as i32) / width;
    for dx in [-1, 1] {
        let nx = x + dx;
        if nx < 0 || nx >= width {
            continue;
        }
        let ti = (nx + y * width) as usize;
        for p in &mp2.tiles[ti].parts {
            if p.icn_type == crate::catalog::ICN_FLAG32 {
                let color_index = p.icn_index / 2;
                return Some(color_bit(color_index));
            }
        }
    }
    None
}

fn parse_castle(data: &[u8]) -> Option<CastleMetadata> {
    if data.len() != MP2_CASTLE_STRUCTURE_SIZE {
        return None;
    }
    let mut meta = CastleMetadata {
        available_to_hire: [-1; 6],
        ..CastleMetadata::default()
    };
    let custom_buildings = data[1] != 0;
    meta.custom_buildings = custom_buildings;
    let mut built = Vec::new();
    if custom_buildings {
        let common = le16(data, 2);
        if common & 0x0002 != 0 {
            built.push(BUILD_THIEVESGUILD);
        }
        if common & 0x0004 != 0 {
            built.push(BUILD_TAVERN);
        }
        if common & 0x0008 != 0 {
            built.push(BUILD_SHIPYARD);
        }
        if common & 0x0010 != 0 {
            built.push(BUILD_WELL);
        }
        if common & 0x0080 != 0 {
            built.push(BUILD_STATUE);
        }
        if common & 0x0100 != 0 {
            built.push(BUILD_LEFTTURRET);
        }
        if common & 0x0200 != 0 {
            built.push(BUILD_RIGHTTURRET);
        }
        if common & 0x0400 != 0 {
            built.push(BUILD_MARKETPLACE);
        }
        if common & 0x0800 != 0 {
            built.push(BUILD_WEL2);
        }
        if common & 0x1000 != 0 {
            built.push(BUILD_MOAT);
        }
        if common & 0x2000 != 0 {
            built.push(BUILD_SPEC);
        }
        let dwellings = le16(data, 4);
        if dwellings & 0x0008 != 0 {
            built.push(DWELLING_MONSTER1);
        }
        if dwellings & 0x0010 != 0 {
            built.push(DWELLING_MONSTER2);
        }
        if dwellings & 0x0020 != 0 {
            built.push(DWELLING_MONSTER3);
        }
        if dwellings & 0x0040 != 0 {
            built.push(DWELLING_MONSTER4);
        }
        if dwellings & 0x0080 != 0 {
            built.push(DWELLING_MONSTER5);
        }
        if dwellings & 0x0100 != 0 {
            built.push(DWELLING_MONSTER6);
        }
        if dwellings & 0x0200 != 0 {
            built.push(DWELLING_UPGRADE2);
            if !built.contains(&DWELLING_MONSTER2) {
                built.push(DWELLING_MONSTER2);
            }
        }
        if dwellings & 0x0400 != 0 {
            built.push(DWELLING_UPGRADE3);
            if !built.contains(&DWELLING_MONSTER3) {
                built.push(DWELLING_MONSTER3);
            }
        }
        if dwellings & 0x0800 != 0 {
            built.push(DWELLING_UPGRADE4);
            if !built.contains(&DWELLING_MONSTER4) {
                built.push(DWELLING_MONSTER4);
            }
        }
        if dwellings & 0x1000 != 0 {
            built.push(DWELLING_UPGRADE5);
            if !built.contains(&DWELLING_MONSTER5) {
                built.push(DWELLING_MONSTER5);
            }
        }
        if dwellings & 0x2000 != 0 {
            built.push(DWELLING_UPGRADE6);
            if !built.contains(&DWELLING_MONSTER6) {
                built.push(DWELLING_MONSTER6);
            }
        }
        let guild = data[6];
        if guild >= 1 {
            built.push(BUILD_MAGEGUILD1);
        }
        if guild >= 2 {
            built.push(BUILD_MAGEGUILD2);
        }
        if guild >= 3 {
            built.push(BUILD_MAGEGUILD3);
        }
        if guild >= 4 {
            built.push(BUILD_MAGEGUILD4);
        }
        if guild >= 5 {
            built.push(BUILD_MAGEGUILD5);
        }
    }
    let custom_defenders = data[7] != 0;
    if custom_defenders {
        for i in 0..5 {
            let raw = data[8 + i] as i32;
            meta.defender_monster_type[i] = if raw == 0 { 0 } else { raw + 1 };
            meta.defender_monster_count[i] = le16(data, 13 + i * 2) as i32;
        }
    } else {
        meta.defender_monster_type = [-1; 5];
        meta.defender_monster_count = [0; 5];
    }
    if data[23] != 0 {
        built.push(BUILD_CAPTAIN);
    }
    if data[24] != 0 {
        meta.custom_name = c_string(&data[25..38]);
    }
    let is_castle = data[39] != 0;
    built.push(if is_castle { BUILD_CASTLE } else { BUILD_TENT });
    if data[40] != 0 {
        meta.banned_buildings.push(BUILD_CASTLE);
    }
    meta.built_buildings = built;
    Some(meta)
}

fn parse_hero(data: &[u8], race: u8) -> Option<HeroMetadata> {
    if data.len() != MP2_HEROES_STRUCTURE_SIZE {
        return None;
    }
    let mut meta = HeroMetadata {
        race,
        ..HeroMetadata::default()
    };
    if data[1] != 0 {
        for i in 0..5 {
            let raw = data[2 + i] as i32;
            meta.army_monster_type[i] = if raw == 0 { 0 } else { raw + 1 };
            meta.army_monster_count[i] = le16(data, 7 + i * 2) as i32;
        }
    }
    if data[17] != 0 {
        meta.custom_portrait = data[18] as i32 + 1;
    }
    meta.artifact[0] = data[19] as i32 + 1;
    meta.artifact[1] = data[20] as i32 + 1;
    meta.artifact[2] = data[21] as i32 + 1;
    meta.custom_experience = le32(data, 23) as i32;
    if data[27] != 0 {
        for i in 0..8 {
            meta.secondary_skill[i] = data[28 + i] as i8 + 1;
            meta.secondary_skill_level[i] = data[36 + i];
        }
    }
    if data[45] != 0 {
        meta.custom_name = c_string(&data[46..59]);
    }
    meta.is_on_patrol = data[59] != 0;
    if meta.is_on_patrol {
        meta.patrol_radius = data[60];
    }
    Some(meta)
}

fn parse_sign(data: &[u8]) -> Option<String> {
    if data.len() < MP2_SIGN_MIN_SIZE || data[0] != 1 {
        return None;
    }
    Some(c_string(&data[9..]))
}

fn parse_event(data: &[u8]) -> Option<AdventureMapEventMetadata> {
    if data.len() < MP2_EVENT_MIN_SIZE || data[0] != 1 {
        return None;
    }
    let resources = read_funds(data, 1);
    let artifact = le16(data, 29) as i32 + 1;
    let computer = data[31] != 0;
    let once = data[32] != 0;
    let mut colors = 0u8;
    for i in 0..6 {
        if data[43 + i] != 0 {
            colors |= 1 << i;
        }
    }
    let message = c_string(&data[49..]);
    Some(AdventureMapEventMetadata {
        message,
        human_player_colors: colors,
        computer_player_colors: if computer { colors } else { 0 },
        is_recurring_event: !once,
        artifact,
        resources,
        ..AdventureMapEventMetadata::default()
    })
}

fn parse_sphinx(data: &[u8]) -> Option<SphinxMetadata> {
    if data.len() < MP2_RIDDLE_MIN_SIZE || data[0] != 0 {
        return None;
    }
    let resources = read_funds(data, 1);
    let artifact = le16(data, 29) as i32 + 1;
    let mut answer_count = data[31] as usize;
    let mut answers = Vec::new();
    for i in 0..8 {
        let start = 32 + i * 13;
        if start + 13 > data.len() {
            break;
        }
        let ans = c_string(&data[start..start + 13]).to_lowercase();
        if answer_count > 0 {
            answer_count -= 1;
            if !ans.is_empty() {
                answers.push(ans);
            }
        }
    }
    let riddle = c_string(&data[32 + 8 * 13..]);
    if riddle.is_empty() {
        return None;
    }
    Some(SphinxMetadata {
        riddle,
        answers,
        artifact,
        artifact_metadata: 0,
        resources,
    })
}

fn parse_daily_event(data: &[u8]) -> Option<DailyEvent> {
    if data.len() < MP2_EVENT_MIN_SIZE {
        return None;
    }
    let resources = read_funds(data, 1);
    let first = le16(data, 31) as u32;
    let repeat = le16(data, 33) as u32;
    let computer = data[35] != 0;
    let mut colors = 0u8;
    for i in 0..6 {
        if data.get(42 + i).copied().unwrap_or(0) != 0 {
            colors |= 1 << i;
        }
    }
    let message = if data.len() > 48 {
        c_string(&data[48..])
    } else {
        String::new()
    };
    Some(DailyEvent {
        message,
        human_player_colors: colors,
        computer_player_colors: if computer { colors } else { 0 },
        first_occurrence_day: first.max(1),
        repeat_period_in_days: repeat,
        resources,
    })
}

fn read_funds(data: &[u8], off: usize) -> Funds {
    Funds {
        wood: i32_le(data, off),
        mercury: i32_le(data, off + 4),
        ore: i32_le(data, off + 8),
        sulfur: i32_le(data, off + 12),
        crystal: i32_le(data, off + 16),
        gems: i32_le(data, off + 20),
        gold: i32_le(data, off + 24),
    }
}

fn c_string(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

const VICTORY_DEFEAT_EVERYONE: u8 = 0;
const VICTORY_CAPTURE_TOWN: u8 = 1;
const VICTORY_KILL_HERO: u8 = 2;
const VICTORY_OBTAIN_ARTIFACT: u8 = 3;
const VICTORY_COLLECT_GOLD: u8 = 5;

const LOSS_EVERYTHING: u8 = 0;
const LOSS_TOWN: u8 = 1;
const LOSS_HERO: u8 = 2;
const LOSS_OUT_OF_TIME: u8 = 3;

fn map_victory(mp2: &Mp2Map) -> (u8, bool, bool, Vec<u32>) {
    match mp2.victory_condition_type {
        VICTORY_DEFEAT_EVERYONE => (VICTORY_DEFEAT_EVERYONE, true, true, Vec::new()),
        VICTORY_CAPTURE_TOWN | VICTORY_KILL_HERO => {
            let index = mp2.victory_params[0] as u32 + mp2.victory_params[1] as u32 * mp2.width;
            (
                mp2.victory_condition_type,
                mp2.comp_also_wins,
                mp2.allow_normal_victory,
                vec![index, mp2.available_colors as u32],
            )
        }
        VICTORY_OBTAIN_ARTIFACT => (
            VICTORY_OBTAIN_ARTIFACT,
            mp2.comp_also_wins,
            mp2.allow_normal_victory,
            vec![mp2.victory_params[0] as u32],
        ),
        VICTORY_COLLECT_GOLD => (
            VICTORY_COLLECT_GOLD,
            mp2.comp_also_wins,
            mp2.allow_normal_victory,
            vec![mp2.victory_params[0] as u32 * 1000],
        ),
        _ => (VICTORY_DEFEAT_EVERYONE, true, true, Vec::new()),
    }
}

fn map_loss(mp2: &Mp2Map) -> (u8, Vec<u32>) {
    match mp2.loss_condition_type {
        LOSS_EVERYTHING => (LOSS_EVERYTHING, Vec::new()),
        LOSS_TOWN | LOSS_HERO => {
            let index = mp2.loss_params[0] as u32 + mp2.loss_params[1] as u32 * mp2.width;
            (mp2.loss_condition_type, vec![index, mp2.human_colors as u32])
        }
        LOSS_OUT_OF_TIME => (LOSS_OUT_OF_TIME, vec![mp2.loss_params[0] as u32]),
        _ => (LOSS_EVERYTHING, Vec::new()),
    }
}

