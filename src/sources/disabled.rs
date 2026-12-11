//! Sources verified live as not working (2026-12 audit), disabled
//! until fixed. The audit is repeatable any time with:
//! `cargo test live_sources -- --ignored --nocapture`
//! (set SAS_PLANET_MAPS_DIR to include .zmp sources).
//! Reasons are short builder notes; repair work is tracked in
//! WISHLIST.md. Re-enable a source by removing its entry here
//! after the live audit passes for it.

pub const DISABLED_SOURCES: &[(&str, &str)] = &[
    // tile host unreachable
    ("43.geohub.full", "tile host unreachable (live audit 2026-12)"),
    ("43.geohub.houses", "tile host unreachable (live audit 2026-12)"),
    ("43.geohub.hybrid", "tile host unreachable (live audit 2026-12)"),
    ("43.geohub.les", "tile host unreachable (live audit 2026-12)"),
    ("43.geohub.orto", "tile host unreachable (live audit 2026-12)"),
    ("43.geohub.relief", "tile host unreachable (live audit 2026-12)"),
    ("43.geohub.sat", "tile host unreachable (live audit 2026-12)"),
    ("C-Map_4D", "tile host unreachable (live audit 2026-12)"),
    ("C-Map_4D_Extra", "tile host unreachable (live audit 2026-12)"),
    ("Navteq.hyb.mq", "tile host unreachable (live audit 2026-12)"),
    ("Navteq.map.mq", "tile host unreachable (live audit 2026-12)"),
    ("Point_md", "tile host unreachable (live audit 2026-12)"),
    ("Rosreestr_hyb", "tile host unreachable (live audit 2026-12)"),
    ("Terskey", "tile host unreachable (live audit 2026-12)"),
    ("TomTom", "tile host unreachable (live audit 2026-12)"),
    ("atyrau", "tile host unreachable (live audit 2026-12)"),
    ("betamap_meta_ua", "tile host unreachable (live audit 2026-12)"),
    ("cover.megafon.2g", "tile host unreachable (live audit 2026-12)"),
    ("cover.megafon.3g", "tile host unreachable (live audit 2026-12)"),
    ("cover.megafon.4g", "tile host unreachable (live audit 2026-12)"),
    ("cover.megafon.4g300", "tile host unreachable (live audit 2026-12)"),
    ("geocenter-consulting", "tile host unreachable (live audit 2026-12)"),
    ("geohub.full", "tile host unreachable (live audit 2026-12)"),
    ("geohub.hybrid", "tile host unreachable (live audit 2026-12)"),
    ("gpdor", "tile host unreachable (live audit 2026-12)"),
    ("gpdor1", "tile host unreachable (live audit 2026-12)"),
    ("here.traffic2", "tile host unreachable (live audit 2026-12)"),
    ("igis_izhevsk", "tile host unreachable (live audit 2026-12)"),
    ("luxena", "tile host unreachable (live audit 2026-12)"),
    ("maps.yandex.com.Hybrid", "tile host unreachable (live audit 2026-12)"),
    ("maps.yandex.com.Map", "tile host unreachable (live audit 2026-12)"),
    ("mapsurfer_altitude_contour", "tile host unreachable (live audit 2026-12)"),
    ("rekod_ru", "tile host unreachable (live audit 2026-12)"),
    ("rosreestr", "tile host unreachable (live audit 2026-12)"),
    ("rosrr_osm2016", "tile host unreachable (live audit 2026-12)"),
    ("sat_meta_ua", "tile host unreachable (live audit 2026-12)"),
    ("shtrmn-st_ru", "tile host unreachable (live audit 2026-12)"),
    ("sibreg_org", "tile host unreachable (live audit 2026-12)"),
    ("topomapper.com", "tile host unreachable (live audit 2026-12)"),
    ("yanarodmap", "tile host unreachable (live audit 2026-12)"),
    ("yanarodnaya", "tile host unreachable (live audit 2026-12)"),
    ("yanarodscheme", "tile host unreachable (live audit 2026-12)"),
    ("yanarodscheme2015", "tile host unreachable (live audit 2026-12)"),
    ("yaphoto", "tile host unreachable (live audit 2026-12)"),
    // tile endpoint returns HTTP 500
    ("43.geohub.pl500", "tile endpoint returns HTTP 500 (live audit 2026-12)"),
    ("Garmin", "tile endpoint returns HTTP 500 (live audit 2026-12)"),
    // tile endpoint returns 404
    ("Aqua_Maps", "tile endpoint returns 404 (live audit 2026-12)"),
    ("Gsh_moscow", "tile endpoint returns 404 (live audit 2026-12)"),
    ("Kemerovo", "tile endpoint returns 404 (live audit 2026-12)"),
    ("cheboksary.new", "tile endpoint returns 404 (live audit 2026-12)"),
    ("rusoutdoors", "tile endpoint returns 404 (live audit 2026-12)"),
    ("rusoutdoors_lite", "tile endpoint returns 404 (live audit 2026-12)"),
    ("sky_Spitzer", "tile endpoint returns 404 (live audit 2026-12)"),
    ("sky_chandracomp", "tile endpoint returns 404 (live audit 2026-12)"),
    ("topo_marshruty", "tile endpoint returns 404 (live audit 2026-12)"),
    ("ufakarta_ru", "tile endpoint returns 404 (live audit 2026-12)"),
    ("yanarodmap2015", "tile endpoint returns 404 (live audit 2026-12)"),
    // returns a non-image response
    ("Irkmap", "returns a non-image response (live audit 2026-12)"),
    ("djungarii", "returns a non-image response (live audit 2026-12)"),
    // redirect loop
    ("gis-center_com_ukr", "redirect loop (live audit 2026-12)"),
    // tile endpoint returns 403
    ("gptrans", "tile endpoint returns 403 (live audit 2026-12)"),
    ("mosday.1912", "tile endpoint returns 403 (live audit 2026-12)"),
    ("orda.of.by.1v", "tile endpoint returns 403 (live audit 2026-12)"),
    // tile endpoint returns 410 Gone
    ("gptrans1", "tile endpoint returns 410 Gone (live audit 2026-12)"),
    ("here.com.map", "tile endpoint returns 410 Gone (live audit 2026-12)"),
    ("nadoloni_com", "tile endpoint returns 410 Gone (live audit 2026-12)"),
    // expired embedded token (401)
    ("yandextracks", "expired embedded token (401) (live audit 2026-12)"),
    // Regional base map: works in Azerbaijan, blank tiles everywhere
    // else. Needs per-source coverage handling before re-enabling.
    ("GoMap_map", "regional base map (Azerbaijan only); blank tiles outside coverage — coverage handling needed"),
    // Service discontinued; returns a blank tile everywhere.
    ("Pano", "service discontinued; returns blank tiles everywhere (live audit 2026-12)"),
];

pub fn is_disabled_source(id: &str) -> bool {
    DISABLED_SOURCES.iter().any(|(disabled, _)| *disabled == id)
}
