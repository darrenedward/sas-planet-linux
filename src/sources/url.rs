use super::navionics::NavCreds;
use super::{navionics, SourceDef, SourceKind};
use crate::geo::TileId;
use anyhow::{Context, Result};
use std::path::Path;

/// Per-request secrets a source may need, resolved by the downloader.
#[derive(Debug, Clone, Default)]
pub struct Keys {
    pub navionics: Option<NavCreds>,
    pub google_version: Option<String>,
}

pub fn tile_url(def: &SourceDef, tile: TileId, keys: &Keys) -> Result<String> {
    match &def.kind {
        SourceKind::Template { url } => Ok(expand_template(url, tile, "")),
        SourceKind::Navionics { options } => {
            let creds = keys.navionics.as_ref().context("no Navionics tokens available")?;
            Ok(navionics::tile_url(tile, options, creds))
        }
        SourceKind::Google { versioned_url, fallback_url } => match keys.google_version.as_deref() {
            Some(v) => Ok(expand_template(versioned_url, tile, v)),
            None => Ok(expand_template(fallback_url, tile, "")),
        },
    }
}

/// Replaces `{z}` `{x}` `{y}` `{q}` (quadkey), `{s}` (subdomain 0–3 chosen from
/// the tile so parallel requests spread across hosts) and `{v}`.
pub fn expand_template(template: &str, tile: TileId, version: &str) -> String {
    template
        .replace("{z}", &tile.z.to_string())
        .replace("{x}", &tile.x.to_string())
        .replace("{y}", &tile.y.to_string())
        .replace("{q}", &tile.quadkey())
        .replace("{s}", &subdomain(tile).to_string())
        .replace("{v}", version)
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

/// Builds a template source from a SAS.Planet `.zmp` folder when its script
/// only concatenates `GetURLBase` with the coordinates. Anything more returns
/// `Ok(None)` and needs a hand port.
pub fn template_from_zmp(dir: &Path) -> Result<Option<SourceDef>> {
    let params = super::zmp::read_params(&dir.join("params.txt"))?;
    let get = |k: &str| params.get(k).cloned().unwrap_or_default();
    let base = get("DefURLBase");
    let script = std::fs::read_to_string(dir.join("GetUrlScript.txt")).unwrap_or_default();
    let Some(path) = path_from_script(&script) else {
        return Ok(None);
    };
    let ext = get("Ext");
    let referer = get("RequestHead").lines().find_map(|l| l.trim().strip_prefix("Referer:").map(|r| r.trim().to_owned()));
    let max_zoom = 19;
    Ok(Some(SourceDef {
        id: {
            let id = get("NameInCache");
            if id.is_empty() { get("name") } else { id }
        },
        name: get("name"),
        group: get("ParentSubMenu"),
        kind: SourceKind::Template { url: format!("{base}{path}{ext}") },
        overlay: get("aszoomlayer") == "1",
        max_zoom,
        referer,
        origin: None,
        credit: get("name"),
    }))
}

/// Every `.zmp` under `dir` (up to three levels) that is a plain URL template.
pub fn templates_from_dir(dir: &Path) -> (Vec<SourceDef>, usize) {
    let mut found = Vec::new();
    let mut skipped = 0;
    visit(dir, 0, &mut |zmp| {
        match template_from_zmp(zmp) {
            Ok(Some(def)) => found.push(def),
            Ok(None) => skipped += 1,
            Err(e) => {
                log::warn!("zmp {}: {e:#}", zmp.display());
                skipped += 1;
            }
        }
    });
    (found, skipped)
}

fn visit(dir: &Path, depth: usize, f: &mut impl FnMut(&Path)) {
    if depth > 3 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("zmp")) {
            f(&path);
        } else {
            visit(&path, depth + 1, f);
        }
    }
}

/// The `{z}/{y}/{x}`-style suffix a trivial `GetUrlScript.txt` appends, in the
/// order the script concatenates it. `None` when the script does anything else.
fn path_from_script(script: &str) -> Option<String> {
    let line = script.lines().map(str::trim).find(|l| l.to_ascii_lowercase().contains("resulturl"))?;
    let lower = line.to_ascii_lowercase();
    const SUSPICIOUS: &[&str] = &[
        "downloader", "http", "regexpr", "random", "getdate", "getbetween", "if ", "getq", "quadkey",
    ];
    if SUSPICIOUS.iter().any(|t| lower.contains(t)) {
        return None;
    }
    let mut order: Vec<(usize, &str)> = [("getz", "{z}"), ("getx", "{x}"), ("gety", "{y}")]
        .iter()
        .map(|(k, v)| lower.find(k).map(|p| (p, *v)))
        .collect::<Option<_>>()?;
    order.sort_by_key(|(pos, _)| *pos);
    Some(order.iter().map(|(_, v)| v.to_string()).collect::<Vec<_>>().join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_placeholders() {
        let t = TileId::new(3, 5, 2);
        assert_eq!(expand_template("/{z}/{x}/{y}.png", t, ""), "/3/5/2.png");
        assert_eq!(expand_template("/a{q}.jpeg", t, ""), "/a121.jpeg");
        assert_eq!(expand_template("https://ecn.t{s}.x/{q}", t, ""), "https://ecn.t3.x/121");
    }

    #[test]
    fn navionics_url_carries_layers_and_token() {
        let sources = crate::sources::builtin_sources(Default::default());
        let creds = NavCreds { config: "KEY".into(), bearer: "B".into() };
        let url = tile_url(&sources[0], TileId::new(12, 2400, 1600), &Keys { navionics: Some(creds.clone()), google_version: None }).unwrap();
        assert!(url.starts_with("https://tile1.navionics.com/viewer/api/v1/tile/12/2400/1600?config=KEY&transparent=false"), "{url}");
        let headers = headers_for(&sources[0], &Keys { navionics: Some(creds), google_version: None });
        assert!(headers.contains(&("Authorization", "Bearer B".to_string())));
    }

    #[test]
    fn google_uses_version_or_fallback() {
        let sources = crate::sources::builtin_sources(Default::default());
        let g = sources.iter().find(|s| s.id == "google_sat").unwrap();
        let with = tile_url(g, TileId::new(13, 8105, 5117), &Keys { navionics: None, google_version: Some("1017".into()) }).unwrap();
        assert!(with.contains("khms2.google.com/kh/v=1017"), "{with}");
        let without = tile_url(g, TileId::new(13, 8105, 5117), &Keys::default()).unwrap();
        assert!(without.contains("mt2.google.com/vt/lyrs=s"), "{without}");
    }

    #[test]
    fn script_order_is_respected() {
        let esri = "begin\n ResultURL:=GetURLBase+inttostr(GetZ-1)+'/'+inttostr(GetY)+'/'+inttostr(GetX);\nend.";
        assert_eq!(path_from_script(esri).as_deref(), Some("{z}/{y}/{x}"));
        let osm = "begin\n ResultURL:=GetURLBase+inttostr(GetZ)+'/'+inttostr(GetX)+'/'+inttostr(GetY)+'.png';\nend.";
        assert_eq!(path_from_script(osm).as_deref(), Some("{z}/{x}/{y}"));
        let token = "begin if Assigned(Downloader) then ResultURL:=GetURLBase+inttostr(GetZ); end.";
        assert_eq!(path_from_script(token), None);
    }
}
