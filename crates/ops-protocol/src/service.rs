//! Notices, maintenance windows and feature switches. Both servers check notice text here,
//! so the console's early answer and the game server's decision are the same rule.
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

/// The game's eight languages; English is required and stands in for a missing one.
pub const NOTICE_LOCALES: [&str; 8] = ["en", "ko", "ja", "zh-CN", "es", "pt-BR", "de", "fr"];
/// Notices that have not ended yet, maintenance notices included.
pub const ACTIVE_NOTICE_LIMIT: i64 = 3;
pub const TITLE_GRAPHEMES: usize = 40;
pub const TITLE_BYTES: usize = 160;
pub const BODY_GRAPHEMES: usize = 280;
pub const BODY_BYTES: usize = 1120;
pub const BODY_LINE_BREAKS: usize = 4;
pub const NOTICE_SPAN_SECONDS: i64 = 30 * 24 * 3600;
pub const MAINTENANCE_MIN_SECONDS: i64 = 5 * 60;
pub const MAINTENANCE_MAX_SECONDS: i64 = 24 * 3600;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum NoticeKind {
    Info,
    Incident,
}
impl NoticeKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Incident => "incident",
        }
    }
}

/// Why a notice, a maintenance window or a switch changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ServiceReason {
    PlannedMaintenance,
    IncidentResponse,
    ServiceAnnouncement,
    AbuseMitigation,
    IssuedInError,
}
impl ServiceReason {
    pub const ALL: [Self; 5] = [
        Self::PlannedMaintenance,
        Self::IncidentResponse,
        Self::ServiceAnnouncement,
        Self::AbuseMitigation,
        Self::IssuedInError,
    ];
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PlannedMaintenance => "planned_maintenance",
            Self::IncidentResponse => "incident_response",
            Self::ServiceAnnouncement => "service_announcement",
            Self::AbuseMitigation => "abuse_mitigation",
            Self::IssuedInError => "issued_in_error",
        }
    }
}

/// Every switch starts on; turning one off stops new entries to that part of the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SwitchKey {
    QuickMatch,
    FriendRooms,
    MultiplayerRooms,
    BotBackfill,
    DailyOfficial,
    PlayerReports,
    Ads,
}
impl SwitchKey {
    pub const ALL: [Self; 7] = [
        Self::QuickMatch,
        Self::FriendRooms,
        Self::MultiplayerRooms,
        Self::BotBackfill,
        Self::DailyOfficial,
        Self::PlayerReports,
        Self::Ads,
    ];
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::QuickMatch => "quick_match",
            Self::FriendRooms => "friend_rooms",
            Self::MultiplayerRooms => "multiplayer_rooms",
            Self::BotBackfill => "bot_backfill",
            Self::DailyOfficial => "daily_official",
            Self::PlayerReports => "player_reports",
            Self::Ads => "ads",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|key| key.as_str() == value)
    }
}

/// One language of a notice. Plain text: screens draw it as text and never make links.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct NoticeText {
    pub locale: String,
    pub title: String,
    pub body: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidNotice;

/// The texts as stored: trimmed and composed, each language once, English among them.
pub fn notice_texts(texts: &[NoticeText]) -> Result<Vec<NoticeText>, InvalidNotice> {
    if texts.is_empty() || texts.len() > NOTICE_LOCALES.len() {
        return Err(InvalidNotice);
    }
    let mut seen = Vec::with_capacity(texts.len());
    let mut checked = Vec::with_capacity(texts.len());
    for text in texts {
        let locale = text.locale.as_str();
        if !NOTICE_LOCALES.contains(&locale) || seen.contains(&locale) {
            return Err(InvalidNotice);
        }
        seen.push(locale);
        checked.push(NoticeText {
            locale: text.locale.clone(),
            title: line(&text.title, TITLE_GRAPHEMES, TITLE_BYTES, 0)?,
            body: line(&text.body, BODY_GRAPHEMES, BODY_BYTES, BODY_LINE_BREAKS)?,
        });
    }
    if !seen.contains(&"en") {
        return Err(InvalidNotice);
    }
    Ok(checked)
}

fn line(
    value: &str,
    graphemes: usize,
    bytes: usize,
    breaks: usize,
) -> Result<String, InvalidNotice> {
    if value.len() > 4 * bytes {
        return Err(InvalidNotice);
    }
    let value: String = value.trim().nfc().collect();
    let count = value.graphemes(true).count();
    let hidden = value
        .chars()
        .any(|character| character != '\n' && hidden(character));
    if count == 0
        || count > graphemes
        || value.len() > bytes
        || hidden
        || value.matches('\n').count() > breaks
    {
        return Err(InvalidNotice);
    }
    Ok(value)
}

/// Control, zero-width and direction characters could hide or reorder what players read.
fn hidden(character: char) -> bool {
    character.is_control()
        || matches!(character, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

/// The shape a notice's times must have before the server compares them with its clock.
pub fn notice_span(starts_at: Option<i64>, ends_at: i64) -> bool {
    match starts_at {
        Some(starts_at) => {
            starts_at >= 0 && ends_at > starts_at && ends_at - starts_at <= NOTICE_SPAN_SECONDS
        }
        None => ends_at > 0,
    }
}

pub fn maintenance_span(starts_at: i64, ends_at: i64) -> bool {
    starts_at >= 0
        && (MAINTENANCE_MIN_SECONDS..=MAINTENANCE_MAX_SECONDS)
            .contains(&ends_at.saturating_sub(starts_at))
}
