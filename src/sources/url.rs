use super::{navionics, SourceDef, SourceKind};
use crate::geo::TileId;
use anyhow::{Context, Result};
use std::path::Path;

/// Request URL for `tile`, needing a Navionics `token` for Navionics sources.
pub fn tile_url(def: &SourceDef, tile: TileId, token: Option<&str>) -> Result<String> {
    match &def.kind {
        SourceKind::Template { url } => Ok(expand_template(url, tile)),
        SourceKind::Navionics { options } => {
            let token = token.context("no Navionics token available")?;
            Ok(format!(
                "{}{}/{}/{}?{}&navtoken={}",
                navionics::TILE_BASE,
                tile.z,
                tile.x,
                tile.y,
                options.query(),
                token
            ))
        }
    }
}

/// Replaces `{z}` `{x}` `{y}` `{q}`; 0-based XYZ like every standard tile server.
pub fn expand_template(template: &str, tile: TileId) -> String {
    template
        .replace("{z}", &tile.z.to_string())
        .replace("{x}", &tile.x.to_string())
        .replace("{y}", &tile.y.to_string())
        .replace("{q}", &tile.quadkey())
}

/// Headers every request for this source should carry.
pub fn headers_for(def: &SourceDef) -> Vec<(&'static str, &str)> {
    let mut h = Vec::new();
    if let Some(r) = &def.referer {
        h.push(("Referer", r.as_str()));
    }
    if let Some(o) = &def.origin {
        h.push(("Origin", o.as_str()));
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
    Ok(Some(SourceDef {
        id: {
            let id = get("NameInCache");
            if id.is_empty() { get("name") } else { id }
        },
        name: get("name"),
        kind: SourceKind::Template { url: format!("{base}{path}{ext}") },
        overlay: get("aszoomlayer") == "1",
        min_zoom: 0,
        max_zoom: 19,
        referer: None,
        origin: None,
        credit: get("name"),
    }))
}

/// The `{z}/{y}/{x}`-style suffix a trivial `GetUrlScript.txt` appends, in the
/// order the script concatenates it. `None` when the script does anything else.
fn path_from_script(script: &str) -> Option<String> {
    let line = script
        .lines()
        .map(str::trim)
        .find(|l| l.to_ascii_lowercase().contains("resulturl"))?;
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
    fn expands_xyz_and_quadkey() {
        let t = TileId::new(3, 5, 2);
        assert_eq!(expand_template("/{z}/{x}/{y}.png", t), "/3/5/2.png");
        assert_eq!(expand_template("/{q}.png", t), "/120.png");
    }

    #[test]
    fn navionics_url_carries_layers_and_token() {
        let sources = crate::sources::builtin_sources(Default::default());
        let url = tile_url(&sources[0], TileId::new(12, 2400, 1600), Some("KEY")).unwrap();
        assert!(url.starts_with("https://backend.navionics.com/tile/12/2400/1600?LAYERS=config_1_10.00_0"), "{url}");
        assert!(url.ends_with("&navtoken=KEY"));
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
