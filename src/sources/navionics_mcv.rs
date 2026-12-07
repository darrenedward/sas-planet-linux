use crate::geo::TileId;

pub const TOKEN_ENV: &str = "SAS_PLANET_NAVIONICS_MCV_TOKEN";
const TILE_BASE: &str = "https://mcv3.marine.garmin.com/api/tile";

pub fn tile_url(tile: TileId, token: Option<&str>) -> String {
    let mut url = format!(
        "{TILE_BASE}/{}/{}/{}.png?units=m&charttype=nav&safetydepth=2&seabedAreas=true",
        tile.z, tile.x, tile.y
    );
    if let Some(token) = token.filter(|value| !value.is_empty()) {
        url.push_str("&token=");
        url.push_str(&encode_query_value(token));
    }
    url
}

pub fn token_from_env() -> Option<String> {
    std::env::var(TOKEN_ENV)
        .ok()
        .map(|token| token.trim().to_owned())
        .filter(|token| !token.is_empty())
}

pub fn redact_token(url: &str) -> String {
    let Some((base, query)) = url.split_once('?') else {
        return url.to_owned();
    };
    let safe_query = query
        .split('&')
        .map(|part| match part.split_once('=') {
            Some(("token", _)) => "token=[redacted]".to_owned(),
            _ => part.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("&");
    format!("{base}?{safe_query}")
}

fn encode_query_value(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_is_encoded_and_redacted_from_request_logs() {
        let url = tile_url(TileId::new(11, 584, 816), Some("secret token"));
        assert!(url.ends_with("&token=secret%20token"));
        assert!(
            redact_token(&url).ends_with("&token=[redacted]"),
            "redacted URL was {redacted}",
            redacted = redact_token(&url)
        );
    }
}
