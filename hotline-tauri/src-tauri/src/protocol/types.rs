// Hotline protocol types
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BookmarkType {
    Server,
    Tracker,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub id: String,
    pub name: String,
    pub address: String,
    pub port: u16,
    pub login: String,
    /// Password — used for IPC transit. Stripped before writing to disk.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    /// True when a password is stored in the secure vault.
    #[serde(default, rename = "hasPassword", alias = "has_password", skip_serializing_if = "std::ops::Not::not")]
    pub has_password: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<u16>,
    #[serde(default, rename = "autoConnect", alias = "auto_connect")]
    pub auto_connect: bool,
    #[serde(default)]
    pub tls: bool,
    #[serde(default)]
    pub hope: bool,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub bookmark_type: Option<BookmarkType>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackerServer {
    pub address: String,
    pub port: u16,
    pub users: u16,
    pub name: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerInfo {
    pub name: String,
    pub description: String,
    pub version: String,
    #[serde(rename = "hopeEnabled", default)]
    pub hope_enabled: bool,
    #[serde(rename = "hopeTransport", default)]
    pub hope_transport: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agreement: Option<String>,
    /// Server supports chat history extension (capability bit 4).
    #[serde(rename = "chatHistorySupported", default)]
    pub chat_history_supported: bool,
    /// Server retention policy: max messages (0 = unlimited). Informational only.
    #[serde(rename = "historyMaxMsgs", skip_serializing_if = "Option::is_none")]
    pub history_max_msgs: Option<u32>,
    /// Server retention policy: max days (0 = unlimited). Informational only.
    #[serde(rename = "historyMaxDays", skip_serializing_if = "Option::is_none")]
    pub history_max_days: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: u32,
    pub name: String,
    pub icon: u16,
    pub flags: u16,
    pub is_admin: bool,
    pub is_idle: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConnectionStatus {
    Disconnected,
    Connecting,
    Connected,
    LoggingIn,
    LoggedIn,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewsCategory {
    #[serde(rename = "type")]
    pub category_type: u16, // 2 = bundle (folder), 3 = category
    pub count: u16,         // Number of items inside
    pub name: String,
    pub path: Vec<String>,  // Full path to this category
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewsArticle {
    pub id: u32,
    pub parent_id: u32,     // 0 if root article
    pub flags: u32,
    pub title: String,
    pub poster: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    pub path: Vec<String>,  // Path to containing category
}

/// Wire text encoding selected by the server's capability reply.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TextEncoding {
    #[default]
    Macintosh,
    Utf8,
}

impl TextEncoding {
    pub fn negotiated(capabilities: u64) -> Self {
        if capabilities & super::constants::CAPABILITY_TEXT_ENCODING != 0 {
            Self::Utf8
        } else {
            Self::Macintosh
        }
    }
}

pub fn decode_bytes(data: &[u8], encoding: TextEncoding) -> String {
    // Try UTF-8 first regardless of the negotiated encoding. Modern
    // clients send UTF-8, classic clients send MacRoman, and the wire
    // carries no tag saying which is which, so the negotiated encoding
    // only tells us what the server supports, not what each connected
    // client sent. When the bytes are not valid UTF-8, fall back to
    // MacRoman, so a classic nickname like "°syko™" (MacRoman bytes
    // 0xA1 "syko" 0xAA) and a modern one like "°Psycho™" (UTF-8 bytes)
    // both display correctly no matter which client typed them and
    // which encoding the server negotiated. The negotiated encoding
    // still governs what this client SENDS (see encode_text).
    let text = match String::from_utf8(data.to_vec()) {
        Ok(s) => s,
        Err(_) => encoding_rs::MACINTOSH.decode(data).0.into_owned(),
    };
    text.replace("\r\n", "\n").replace('\r', "\n")
}

pub fn encode_text(text: &str, encoding: TextEncoding) -> Vec<u8> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    if encoding == TextEncoding::Utf8 {
        return normalized.into_bytes();
    }
    // encoding_rs emits numeric HTML references for unmappable characters.
    // Hotline requires a single '?' instead, while preserving other text.
    let mut bytes = Vec::with_capacity(text.len());
    for ch in normalized.chars() {
        if ch == '\n' { bytes.push(b'\r'); continue; }
        let mut buf = [0; 4];
        let (encoded, _, unmappable) = encoding_rs::MACINTOSH.encode(ch.encode_utf8(&mut buf));
        if unmappable { bytes.push(b'?'); } else { bytes.extend_from_slice(&encoded); }
    }
    bytes
}

#[cfg(test)]
mod text_encoding_tests {
    use super::*;

    #[test]
    fn bookmark_flags_survive_ipc_and_legacy_disk_roundtrips() {
        for (password_key, auto_key) in [("hasPassword", "autoConnect"), ("has_password", "auto_connect")] {
            let mut input = serde_json::json!({
                "id": "saved", "name": "Server", "address": "localhost", "port": 5500, "login": "admin"
            });
            input[password_key] = true.into();
            input[auto_key] = true.into();
            let bookmark: Bookmark = serde_json::from_value(input).unwrap();
            assert!(bookmark.has_password);
            assert!(bookmark.auto_connect);
            let saved = serde_json::to_value(&bookmark).unwrap();
            assert_eq!(saved["hasPassword"], true);
            assert_eq!(saved["autoConnect"], true);
            assert!(saved.get("has_password").is_none());
            assert!(saved.get("password").is_none());
            let loaded: Bookmark = serde_json::from_value(saved).unwrap();
            assert!(loaded.has_password && loaded.auto_connect);
        }
    }

    #[test]
    fn decoding_prefers_utf8_with_macintosh_fallback() {
        // Valid UTF-8 decodes as UTF-8 under either negotiated encoding.
        assert_eq!(decode_bytes(b"\xc3\xa9", TextEncoding::Utf8), "é");
        assert_eq!(decode_bytes(b"\xc3\xa9", TextEncoding::Macintosh), "é");
        // MacRoman bytes fall back to Macintosh under either encoding,
        // so a classic nickname keeps its ring and trademark.
        assert_eq!(decode_bytes(b"\xa1syko\xaa", TextEncoding::Utf8), "°syko™");
        assert_eq!(decode_bytes(b"\xa1syko\xaa", TextEncoding::Macintosh), "°syko™");
        // A modern UTF-8 nickname decodes correctly even when the server
        // negotiated Macintosh, instead of showing as "¬∞Psycho‚Ñ¢".
        assert_eq!(decode_bytes("°Psycho™".as_bytes(), TextEncoding::Macintosh), "°Psycho™");
        assert_eq!(decode_bytes("°Psycho™".as_bytes(), TextEncoding::Utf8), "°Psycho™");
        for encoding in [TextEncoding::Macintosh, TextEncoding::Utf8] {
            assert_eq!(decode_bytes(&encode_text("åäö café", encoding), encoding), "åäö café");
        }
        assert_eq!(encode_text("café 日本語", TextEncoding::Macintosh), b"caf\x8e ???");
        assert_eq!(decode_bytes(&encode_text("日本語", TextEncoding::Utf8), TextEncoding::Utf8), "日本語");
        assert_eq!(decode_bytes(b"a\r\nb\rc\nd", TextEncoding::Utf8), "a\nb\nc\nd");
        assert_eq!(decode_bytes(b"\xff", TextEncoding::Utf8), "ˇ");
    }

    #[test]
    fn utf8_requires_server_confirmation() {
        assert_eq!(TextEncoding::negotiated(0), TextEncoding::Macintosh);
        assert_eq!(TextEncoding::negotiated(0xfffd), TextEncoding::Macintosh);
        assert_eq!(TextEncoding::negotiated(2), TextEncoding::Utf8);
    }
}
