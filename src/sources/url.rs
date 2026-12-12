use super::navionics::NavCreds;
use super::{navionics, navionics_mcv, zmp_url, SourceDef, SourceKind};
use crate::geo::TileId;
use anyhow::{Context, Result};
use std::collections::HashSet;
use std::path::Path;

/// Per-request secrets a source may need, resolved by the downloader.
#[derive(Debug, Clone, Default)]
pub struct Keys {
    pub navionics: Option<NavCreds>,
    pub navionics_mcv_token: Option<String>,
    pub google_version: Option<String>,
}

pub fn tile_url(def: &SourceDef, tile: TileId, keys: &Keys) -> Result<String> {
    match &def.kind {
        SourceKind::LocalOnly | SourceKind::LocalKap { .. } => {
            Err(anyhow::anyhow!("local source has no online tiles"))
        }
        SourceKind::Template { url } => Ok(expand_template(url, tile, "")),
        SourceKind::Navionics { options } => {
            let creds = keys
                .navionics
                .as_ref()
                .context("no Navionics tokens available")?;
            Ok(navionics::tile_url(tile, options, creds))
        }
        SourceKind::NavionicsMcv => Ok(navionics_mcv::tile_url(
            tile,
            keys.navionics_mcv_token.as_deref(),
        )),
        SourceKind::Google {
            versioned_url,
            fallback_url,
        } => match keys.google_version.as_deref() {
            Some(v) => Ok(expand_template(versioned_url, tile, v)),
            None => Ok(expand_template(fallback_url, tile, "")),
        },
        SourceKind::AquaMaps {
            low_zoom_url,
            high_zoom_url,
        } => {
            let provider_tile = tile
                .ancestor(1)
                .context("Aqua Maps requires an app tile zoom of at least 1")?;
            if tile.z < 9 {
                // C-Map's WebMercator tiles use XYZ rows.
                // Keep the caller's zoom for the source's `{z-1}` template,
                // but use the parent tile's coordinates at that zoom.
                let provider_tile = TileId::new(tile.z, provider_tile.x, provider_tile.y);
                Ok(expand_template(low_zoom_url, provider_tile, ""))
            } else {
                // Global Terra's raster tiles use TMS rows. Convert the app's
                // XYZ tile to its parent before flipping the provider row.
                let provider_tile =
                    TileId::new(provider_tile.z, provider_tile.x, provider_tile.tms_row());
                Ok(expand_template(high_zoom_url, provider_tile, ""))
            }
        }
        SourceKind::CMapHighZoom { url } => {
            let provider_tile = tile
                .ancestor(1)
                .context("C-MAP high zoom requires an app tile zoom of at least 1")?;
            Ok(expand_template(url, provider_tile, ""))
        }
        SourceKind::VectorMap {
            low_zoom_url,
            high_zoom_url,
        } => {
            if tile.z <= 5 {
                Ok(expand_template(low_zoom_url, tile, ""))
            } else {
                let provider_tile = TileId::new(tile.z, tile.x, tile.tms_row());
                Ok(expand_template(high_zoom_url, provider_tile, ""))
            }
        }
    }
}

/// Replaces `{z}` `{x}` `{y}` `{q}` (quadkey), `{s}` (subdomain 0–3 chosen
/// from the tile) and `{v}`. Zoom offsets such as `{z+1}` and `{z-2}` preserve
/// the one-based arithmetic used by SAS.Planet scripts.
pub fn expand_template(template: &str, tile: TileId, version: &str) -> String {
    expand_zoom(template, tile.z)
        .replace("{x}", &tile.x.to_string())
        .replace("{y}", &tile.y.to_string())
        .replace("{q}", &tile.quadkey())
        .replace("{s}", &subdomain(tile).to_string())
        .replace("{v}", version)
}

fn expand_zoom(template: &str, zoom: u8) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(start) = rest.find("{z") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find('}') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let offset = match &after[..end] {
            "" => Some(0),
            n if n.starts_with('+') => n[1..].parse::<i32>().ok(),
            n if n.starts_with('-') => n.parse::<i32>().ok(),
            _ => None,
        };
        if let Some(offset) = offset {
            out.push_str(&(i32::from(zoom) + offset).to_string());
        } else {
            out.push_str(&rest[start..start + end + 3]);
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

pub fn subdomain(tile: TileId) -> u8 {
    ((tile.x + tile.y) % 4) as u8
}

/// Headers every request for this source should carry, including the
/// Navionics bearer when the source needs one.
pub fn headers_for(def: &SourceDef, keys: &Keys) -> Vec<(&'static str, String)> {
    let mut h = Vec::new();
    if let Some(r) = &def.referer {
        h.push(("Referer", r.clone()));
    }
    if let Some(o) = &def.origin {
        h.push(("Origin", o.clone()));
    }
    if let Some(creds) = &keys.navionics {
        if matches!(def.kind, SourceKind::Navionics { .. }) {
            h.push(("Authorization", format!("Bearer {}", creds.bearer)));
        }
    }
    h
}

/// Builds a template source from a SAS.Planet `.zmp` folder when its complete
/// request can be represented as a deterministic XYZ/quadkey URL template.
pub fn template_from_zmp(dir: &Path) -> Result<Option<SourceDef>> {
    let params = super::zmp::read_params(&dir.join("params.txt"))?;
    let get = |k: &str| params.get(k).cloned().unwrap_or_default();
    if get("GUID").eq_ignore_ascii_case("{95d71f02-f100-48d5-83c9-3d0d1f837bce}") {
        return Ok(Some(SourceDef {
            id: source_id(&get("NameInCache"), "Aqua_Maps"),
            name: "Aqua Maps".into(),
            group: "Marine maps".into(),
            hotkey: None,
            kind: SourceKind::AquaMaps {
                low_zoom_url:
                    "https://tiles.c-map.com/wmts/maxnp_noaa/webmercator/{z-1}/{x}/{y}.png".into(),
                high_zoom_url: "https://www.globalterramaps.com/GetMyPNG.php?z={z}&x={x}&y={y}"
                    .into(),
            },
            overlay: false,
            max_zoom: 24,
            referer: Some("https://www.c-map.com/chartexplorer".into()),
            origin: None,
            credit: "Aqua Maps / C-Map".into(),
        }));
    }
    let script_path = dir.join("GetUrlScript.txt");
    let script = if script_path.exists() {
        super::zmp::read_text(&script_path)?
    } else {
        String::new()
    };
    let Some(url) = zmp_url::compile(&script, &get("DefURLBase"), &get("Version")) else {
        return Ok(None);
    };
    let localized = |key: &str| {
        let english = get(&format!("{key}_en"));
        if english.is_empty() {
            get(key)
        } else {
            english
        }
    };
    let mut name = localized("name");
    let fallback_id = dir
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("zmp_source");
    let id = source_id(&get("NameInCache"), fallback_id);
    if name.is_empty() {
        name = fallback_id.to_string();
    }
    let mut group = localized("ParentSubMenu");
    if group.is_empty() {
        group = dir
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("Other maps")
            .to_string();
    }
    let request_head = get("RequestHead")
        .replace("\\r\\n", "\n")
        .replace("\\n", "\n");
    let referer = request_head.lines().find_map(|line| {
        let (name, value) = line.trim().split_once(':')?;
        name.trim()
            .eq_ignore_ascii_case("referer")
            .then(|| value.trim().to_owned())
    });
    let credit = {
        let license = get("License");
        if license.is_empty() {
            name.clone()
        } else {
            license
        }
    };
    let hotkey = get("HotKey")
        .parse::<u16>()
        .or_else(|_| get("DefHotKey").parse::<u16>())
        .ok()
        .filter(|shortcut| *shortcut != 0);
    let max_zoom = if group.eq_ignore_ascii_case("Marine maps") {
        24
    } else {
        19
    };
    Ok(Some(SourceDef {
        id,
        name,
        group,
        hotkey,
        kind: SourceKind::Template { url },
        overlay: get("aszoomlayer") == "1" || get("asLayer") == "1",
        max_zoom,
        referer,
        origin: None,
        credit,
    }))
}

fn source_id(name_in_cache: &str, fallback: &str) -> String {
    let raw = if name_in_cache.trim().is_empty() {
        fallback
    } else {
        name_in_cache.trim()
    };
    let mut id: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect();
    while id.contains("__") {
        id = id.replace("__", "_");
    }
    let id = id.trim_matches(['_', '.', '-']);
    if id.is_empty() {
        "zmp_source".into()
    } else {
        id.to_string()
    }
}

/// Every safe `.zmp` template under `dir`, including nested Google Earth
/// definitions. Broken and low-quality archival folders are intentionally
/// excluded, as in SAS.Planet.
pub fn templates_from_dir(dir: &Path) -> (Vec<SourceDef>, usize) {
    let mut found = Vec::new();
    let mut skipped = 0;
    visit(dir, 0, &mut |zmp| match template_from_zmp(zmp) {
        Ok(Some(def)) => found.push(def),
        Ok(None) => skipped += 1,
        Err(e) => {
            log::warn!("zmp {}: {e:#}", zmp.display());
            skipped += 1;
        }
    });
    found.sort_by_key(|s| (s.group.to_lowercase(), s.name.to_lowercase(), s.id.clone()));
    let mut ids = HashSet::new();
    found.retain(|s| ids.insert(s.id.clone()));
    found.retain(|s| !super::is_disabled_source(&s.id));
    for def in &mut found {
        if let Some(group) = super::group_override(&def.id) {
            def.group = group.to_string();
        }
    }
    (found, skipped)
}

fn visit(dir: &Path, depth: usize, f: &mut impl FnMut(&Path)) {
    const MAX_SCAN_DEPTH: usize = 8;
    if depth > MAX_SCAN_DEPTH {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir()
            || path
                .file_name()
                .is_some_and(|n| n == "_broken_maps" || n == "_low_quality_")
        {
            continue;
        }
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("zmp"))
        {
            f(&path);
        } else {
            visit(&path, depth + 1, f);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_placeholders_and_zoom_offsets() {
        let t = TileId::new(3, 5, 2);
        assert_eq!(expand_template("/{z}/{x}/{y}.png", t, ""), "/3/5/2.png");
        assert_eq!(expand_template("/a{q}.jpeg", t, ""), "/a121.jpeg");
        assert_eq!(
            expand_template("https://ecn.t{s}.x/{q}", t, ""),
            "https://ecn.t3.x/121"
        );
        assert_eq!(expand_template("/{z+1}/{z-1}/{z-2}", t, ""), "/4/2/1");
    }

    #[test]
    fn navionics_url_carries_layers_and_token() {
        let sources = crate::sources::builtin_sources(Default::default());
        let def = sources.iter().find(|s| s.id == "navionics").unwrap();
        let creds = NavCreds {
            config: "KEY".into(),
            bearer: "B".into(),
        };
        let url = tile_url(
            def,
            TileId::new(12, 2400, 1600),
            &Keys {
                navionics: Some(creds.clone()),
                navionics_mcv_token: None,
                google_version: None,
            },
        )
        .unwrap();
        assert!(url.starts_with("https://tile1.navionics.com/viewer/api/v1/tile/12/2400/1600?config=KEY&transparent=false"), "{url}");
        let headers = headers_for(
            def,
            &Keys {
                navionics: Some(creds),
                navionics_mcv_token: None,
                google_version: None,
            },
        );
        assert!(headers.contains(&("Authorization", "Bearer B".to_string())));
    }

    #[test]
    fn navionics_mcv_test_source_uses_captured_tile_request_without_token() {
        let sources = crate::sources::builtin_sources(Default::default());
        let def = sources
            .iter()
            .find(|source| source.id == "navionics_mcv_test")
            .expect("experimental MCV source is selectable");

        assert_eq!(def.name, "Navionics MCV (test)");
        assert!(!def.overlay);
        assert_eq!(
            tile_url(def, TileId::new(11, 584, 816), &Keys::default()).unwrap(),
            "https://mcv3.marine.garmin.com/api/tile/11/584/816.png?units=m&charttype=nav&safetydepth=2&seabedAreas=true"
        );
    }

    #[test]
    fn navionics_mcv_test_source_uses_runtime_token_when_available() {
        let sources = crate::sources::builtin_sources(Default::default());
        let def = sources
            .iter()
            .find(|source| source.id == "navionics_mcv_test")
            .expect("experimental MCV source is selectable");
        let keys = Keys {
            navionics_mcv_token: Some("fresh-test-token".into()),
            ..Keys::default()
        };

        assert_eq!(
            tile_url(def, TileId::new(11, 584, 816), &keys).unwrap(),
            "https://mcv3.marine.garmin.com/api/tile/11/584/816.png?units=m&charttype=nav&safetydepth=2&seabedAreas=true&token=fresh-test-token"
        );
    }

    #[test]
    fn google_uses_version_or_fallback() {
        let sources = crate::sources::builtin_sources(Default::default());
        let g = sources.iter().find(|s| s.id == "google_sat").unwrap();
        let with = tile_url(
            g,
            TileId::new(13, 8105, 5117),
            &Keys {
                navionics: None,
                navionics_mcv_token: None,
                google_version: Some("1017".into()),
            },
        )
        .unwrap();
        assert!(with.contains("khms2.google.com/kh/v=1017"), "{with}");
        let without = tile_url(g, TileId::new(13, 8105, 5117), &Keys::default()).unwrap();
        assert!(without.contains("mt2.google.com/vt/lyrs=s"), "{without}");
    }

    #[test]
    fn cache_ids_cannot_escape_the_cache_directory() {
        assert_eq!(
            source_id("../Aqua Maps/World", "fallback"),
            "Aqua_Maps_World"
        );
        assert_eq!(source_id("", "Mapnik.zmp"), "Mapnik.zmp");
    }

    #[test]
    fn formats_delphi_map_shortcuts() {
        assert_eq!(
            crate::sources::shortcut_label(16462).as_deref(),
            Some("Ctrl+N")
        );
        assert_eq!(
            crate::sources::shortcut_label(32850).as_deref(),
            Some("Alt+R")
        );
        assert_eq!(crate::sources::shortcut_label(0), None);
    }

    #[test]
    fn waze_and_gomaps_have_their_own_map_groups() {
        assert_eq!(crate::sources::group_override("waze"), Some("Waze Maps"));
        assert_eq!(crate::sources::group_override("GoMap_map"), Some("GoMaps"));
        assert_eq!(crate::sources::group_override("google_sat"), None);
    }

    #[test]
    fn builtin_catalogue_includes_global_google_earth_sources() {
        let sources = crate::sources::builtin_sources(Default::default());
        let earth = sources
            .iter()
            .find(|source| source.id == "google_earth")
            .unwrap();
        assert_eq!(earth.group, "GoogleEarth");
        assert_eq!(earth.max_zoom, 21);
        assert!(sources
            .iter()
            .any(|source| source.id == "google_earth_terrain"));
    }

    #[test]
    fn globalterra_dem_test_uses_live_endpoint_and_browser_headers() {
        let sources = crate::sources::builtin_overlays();
        let dem = sources
            .iter()
            .find(|source| source.id == "globalterra_dem_test")
            .expect("Global Terra DEM is available as an experimental overlay");

        assert!(dem.overlay);
        assert_eq!(
            tile_url(dem, TileId::new(10, 1010, 399), &Keys::default()).unwrap(),
            "https://open-maps.gec-it.com/dem?z=10&x=1010&y=399"
        );
        let headers = headers_for(dem, &Keys::default());
        assert!(headers.contains(&("Origin", "https://www.globalterramaps.com".to_string())));
        assert!(headers.contains(&("Referer", "https://www.globalterramaps.com/".to_string())));
    }

    #[test]
    fn cmap_high_zoom_test_uses_parent_xyz_url_and_referer() {
        let sources = crate::sources::builtin_sources(Default::default());
        let cmap = sources
            .iter()
            .find(|source| source.id == "cmap_high_zoom_test")
            .expect("experimental C-MAP high-zoom source is selectable");

        assert_eq!(cmap.max_zoom, 20);
        assert_eq!(
            tile_url(cmap, TileId::new(13, 8105, 5117), &Keys::default()).unwrap(),
            "https://tiles.c-map.com/wmts/maxnp_noaa/webmercator/12/4052/2558.png"
        );
        let headers = headers_for(cmap, &Keys::default());
        assert!(headers.contains(&("Referer", "https://www.c-map.com/chartexplorer".to_string())));
    }

    #[test]
    fn pbf_sources_use_planis_xyz_then_composite_tms_rows() {
        let sources = crate::sources::builtin_sources(Default::default());
        let aqua = sources
            .iter()
            .find(|source| source.id == "aqua_maps_pbf_test")
            .expect("experimental Aqua PBF source is selectable");
        let terra = sources
            .iter()
            .find(|source| source.id == "globalterra_pbf_test")
            .expect("experimental Global Terra PBF source is selectable");

        assert_eq!(
            tile_url(aqua, TileId::new(5, 10, 11), &Keys::default()).unwrap(),
            "https://open-maps.gec-it.com/pbf/aqua?z=5&x=10&y=11"
        );
        assert_eq!(
            tile_url(aqua, TileId::new(12, 4036, 2499), &Keys::default()).unwrap(),
            "https://open-maps.gec-it.com/pbf/aqua?z=12&x=4036&y=1596"
        );
        assert_eq!(
            tile_url(terra, TileId::new(12, 4036, 2499), &Keys::default()).unwrap(),
            "https://open-maps.gec-it.com/pbf/terra?z=12&x=4036&y=1596"
        );
    }

    #[test]
    fn aqua_maps_converts_app_tiles_to_provider_zoom_and_scheme() {
        let def = SourceDef {
            id: "aqua_maps".into(),
            name: "Aqua Maps".into(),
            group: "Marine maps".into(),
            hotkey: None,
            kind: SourceKind::AquaMaps {
                low_zoom_url: "https://low/{z-1}/{x}/{y}".into(),
                high_zoom_url: "https://high?z={z}&x={x}&y={y}".into(),
            },
            overlay: false,
            max_zoom: 24,
            referer: None,
            origin: None,
            credit: "Aqua Maps".into(),
        };
        assert_eq!(
            tile_url(&def, TileId::new(8, 100, 200), &Keys::default()).unwrap(),
            "https://low/7/50/100"
        );
        assert_eq!(
            tile_url(&def, TileId::new(13, 8105, 5117), &Keys::default()).unwrap(),
            "https://high?z=12&x=4052&y=1537"
        );
        assert_eq!(
            tile_url(&def, TileId::new(15, 32416, 12282), &Keys::default()).unwrap(),
            "https://high?z=14&x=16208&y=10242"
        );
    }
}
