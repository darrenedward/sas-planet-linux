use anyhow::{Context, Result};
use std::collections::HashMap;
use std::path::Path;

/// Parses the `[PARAMS]` section of a SAS.Planet `params.txt`.
///
/// Files are Windows-1251 or UTF-8 with CRLF endings; keys are matched
/// case-insensitively and returned in their canonical casing.
pub fn read_params(path: &Path) -> Result<HashMap<String, String>> {
    let text = read_text(path)?;
    let ini = ini::Ini::load_from_str(&text).context("parsing params.txt")?;
    let mut out = HashMap::new();
    if let Some(section) = ini.section(Some("PARAMS")) {
        for (k, v) in section {
            out.insert(canon(k.trim()), v.trim().to_owned());
        }
    }
    Ok(out)
}

/// Reads either of the two encodings shipped in SAS.Planet map definitions.
pub fn read_text(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    Ok(decode(&bytes))
}

/// The encoding the file was written in; SAS.Planet ships both.
fn decode(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        Err(_) => encoding_rs::WINDOWS_1251.decode(bytes).0.into_owned(),
    }
}

fn canon(key: &str) -> String {
    const KNOWN: &[&str] = &[
        "GUID", "name", "name_en", "NameInCache", "ParentSubMenu", "ParentSubMenu_en",
        "ParentSubMenu_ru", "DefURLBase", "ContentType", "Ext", "projection", "sradiusa",
        "sradiusb", "RequestHead", "asLayer",
        "HotKey", "DefHotKey",
        "IsUseDownloaderInScript", "aszoomlayer", "EPSG", "default_charset", "sleep",
        "modereq", "cache", "Lic", "License", "delimiter", "separator", "DefColorConfig",
        "Iterator", "Eta", "Version", "MemOnCache", "UseOverlay", "Gamma",
    ];
    for k in KNOWN {
        if k.eq_ignore_ascii_case(key) {
            return (*k).to_owned();
        }
    }
    key.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_params_with_crlf_and_case() {
        let text = "[PARAMS]\r\nname=Navionics Marine Charts\r\nDefURLBase=https://x/tile/\r\nprojection=1\r\n";
        let ini = ini::Ini::load_from_str(text).unwrap();
        let s = ini.section(Some("PARAMS")).unwrap();
        assert_eq!(s.get("DefURLBase"), Some("https://x/tile/"));
        assert_eq!(canon("defurlbase"), "DefURLBase");
    }
}
