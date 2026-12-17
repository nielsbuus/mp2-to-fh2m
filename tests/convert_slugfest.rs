use mp2fh2m::{convert_bytes, inspect, Mp2Map, CURRENT_VERSION};
use std::path::PathBuf;

fn maps_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../MAPS")
}

fn read_map(name: &str) -> Option<Vec<u8>> {
    let path = maps_dir().join(name);
    match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(_) => {
            eprintln!(
                "skipping: {} not found (original HoMM2 MAPS directory required)",
                path.display()
            );
            None
        }
    }
}

fn slugfest() -> Option<Vec<u8>> {
    read_map("SLUGFEST.MP2")
}

#[test]
fn parse_slugfest_header() {
    let Some(data) = slugfest() else {
        return;
    };
    let mp2 = Mp2Map::parse(&data).unwrap();
    assert_eq!(mp2.name, "Slugfest");
    assert_eq!(mp2.width, 36);
    assert_eq!(mp2.tiles.len(), 36 * 36);
    assert_eq!(mp2.available_colors, 0b111111);
}

#[test]
fn convert_slugfest_roundtrip_structure() {
    let Some(data) = slugfest() else {
        return;
    };
    let converted = convert_bytes(&data).unwrap();
    assert_eq!(converted.name, "Slugfest");
    assert_eq!(converted.width, 36);

    let info = inspect(&converted.bytes).expect("inspect fh2m");
    assert_eq!(info.version, CURRENT_VERSION);
    assert_eq!(info.width, 36);
    assert_eq!(info.name, "Slugfest");
    assert_eq!(info.tile_count, 36 * 36);
    assert!(info.object_count > 200, "expected placed objects, got {}", info.object_count);
    assert_eq!(&converted.bytes[0..6], b"h2map\0");
}

#[test]
fn convert_broken_alliance_has_towns() {
    let Some(data) = read_map("BROKENA.MP2") else {
        return;
    };
    let converted = convert_bytes(&data).unwrap();
    assert_eq!(converted.name, "Broken Alliance");
    assert_eq!(converted.width, 72);
    let info = inspect(&converted.bytes).expect("inspect fh2m");
    assert_eq!(info.tile_count, 72 * 72);
    assert!(info.object_count > 200, "expected placed objects, got {}", info.object_count);
}

#[test]
fn convert_broken_alliance_remaps_original_boats() {
    let Some(data) = read_map("BROKENA.MP2") else {
        return;
    };
    let mp2 = Mp2Map::parse(&data).unwrap();
    let boat_tiles = mp2
        .tiles
        .iter()
        .filter(|t| t.map_object_type == 171)
        .count();
    assert_eq!(boat_tiles, 2, "Broken Alliance stores two original-editor boats");

    let converted = convert_bytes(&data).unwrap();
    assert!(
        converted
            .warnings
            .iter()
            .all(|w| !w.contains("icn40:23") && !w.to_lowercase().contains("boat")),
        "original boat placeholders should be consumed: {:?}",
        converted.warnings
    );
    let joined = converted.warnings.join("\n").to_lowercase();
    assert!(joined.contains("water lake"), "expected water-lake overlay warning, got {:?}", converted.warnings);
    assert!(joined.contains("tar pit"), "expected tar-pit overlay warning, got {:?}", converted.warnings);
    assert!(joined.contains("swampy lake"), "expected swampy-lake overlay warning, got {:?}", converted.warnings);
    assert!(joined.contains("catalog"), "{:?}", converted.warnings);

    let info = inspect(&converted.bytes).expect("inspect fh2m");
    // ADVENTURE_WATER group 15, right-facing boat is catalog index 4 (BOAT32:18).
    let boats = info
        .objects
        .iter()
        .filter(|(group, index)| *group == 15 && *index == 4)
        .count();
    assert_eq!(boats, 2, "expected two remapped boats, got {boats}");
}
