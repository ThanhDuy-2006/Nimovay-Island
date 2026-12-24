use crate::motly::i18n::Language;
use serde::{Deserialize, Serialize};

/// Authenticated SoundCloud user profile.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: u64,
    #[serde(default)]
    pub urn: Option<String>,
    pub username: String,
    pub avatar_url: Option<String>,
    pub permalink_url: Option<String>,
    pub subscription_plan: Option<String>,
    pub is_go_plus: bool,
}

/// Public artist / creator profile displayed in the clickable Profile View and People Search.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserProfile {
    pub id: u64,
    pub urn: String,
    pub username: String,
    pub full_name: String,
    pub description: Option<String>,
    pub city: Option<String>,
    pub country_code: Option<String>,
    pub avatar_url: Option<String>,
    pub banner_url: Option<String>,
    pub permalink_url: Option<String>,
    pub followers_count: u64,
    pub followings_count: u64,
    pub track_count: u64,
    pub playlist_count: u64,
    pub likes_count: u64,
    pub verified: bool,
    pub is_following: bool,
}

/// Core track metadata displayed in track lists and the player bar.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: u64,
    pub urn: String,
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub artist_id: Option<u64>,
    #[serde(default)]
    pub artist_urn: Option<String>,
    #[serde(default)]
    pub artist_avatar_url: Option<String>,
    pub duration_ms: u64,
    pub artwork_url: Option<String>,
    pub permalink_url: Option<String>,
    pub track_authorization: Option<String>,
    pub is_go_plus: bool,
    pub liked: bool,
}

/// User or liked playlist summary + optionally loaded tracks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub id: u64,
    pub title: String,
    pub creator: String,
    #[serde(default)]
    pub creator_id: Option<u64>,
    #[serde(default)]
    pub is_album: bool,
    pub artwork_url: Option<String>,
    pub track_count: usize,
    pub tracks: Vec<Track>,
}

/// Browser guidance tabs inside Settings -> Account Login.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoginBrowserTab {
    #[default]
    ChromiumAndAll,
    FirefoxFamily,
    ManualToken,
}

/// Search target filter inside the Search page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchMode {
    #[default]
    Tracks,
    Users,
}

/// Sub-tabs inside a viewed artist / user profile page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProfileTab {
    #[default]
    Popular,
    Tracks,
    Playlists,
    Likes,
}

/// Primary sidebar navigation destinations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTab {
    Search,
    Likes,
    Playlists,
    Queue,
    Settings,
}

/// Sections inside the Settings view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    Audio,
    Equalizer,
    Appearance,
    Storage,
    Account,
    About,
}

/// Playback repeat cycle modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }

    pub fn label(self, lang: Language) -> &'static str {
        match (lang, self) {
            (Language::English, Self::Off) => "Repeat: Off",
            (Language::English, Self::All) => "Repeat: All",
            (Language::English, Self::One) => "Repeat: One",
            (Language::Vietnamese, Self::Off) => "Lặp: Tắt",
            (Language::Vietnamese, Self::All) => "Lặp: Tất cả",
            (Language::Vietnamese, Self::One) => "Lặp: Một bài",
        }
    }
}

/// Severity for floating glass toast notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

/// Transient floating toast displayed above the player bar.
#[derive(Debug, Clone)]
pub struct Toast {
    pub message: String,
    pub kind: ToastKind,
    pub created_at: f64,
}

/// Active audio stream quality tier reported to the player bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamQuality {
    Hq256,
    Hq160,
    SqMp3,
    SqOpus,
    Standard,
    Preview,
}

impl StreamQuality {
    pub fn badge(self) -> &'static str {
        match self {
            Self::Hq256 => "256K AAC",
            Self::Hq160 => "160K AAC",
            Self::SqMp3 => "MP3 128",
            Self::SqOpus => "OPUS",
            Self::Standard => "SQ",
            Self::Preview => "PREVIEW 30S",
        }
    }

    pub fn is_hq(self) -> bool {
        matches!(self, Self::Hq256 | Self::Hq160)
    }

    pub fn is_preview(self) -> bool {
        matches!(self, Self::Preview)
    }
}

/// Asynchronous events emitted from background tasks to the UI thread.
#[derive(Debug)]
pub enum AppEvent {
    AuthVerified {
        user: User,
        client_id: Option<String>,
    },
    AuthFailed(String),
    OAuthLoginUrlReady {
        auth_url: String,
        api_host: String,
        flow_gen: u64,
    },
    OAuthSessionCompleted {
        session_id: String,
        api_host: String,
        user: User,
        flow_gen: u64,
    },
    SearchResults {
        tracks: Vec<Track>,
        has_more: bool,
        append: bool,
    },
    SearchFailed(String),
    UserSearchResults {
        users: Vec<UserProfile>,
        has_more: bool,
        append: bool,
    },
    UserSearchFailed(String),
    ProfileLoaded {
        user_id: u64,
        profile: Box<UserProfile>,
        popular: Vec<Track>,
        tracks: Vec<Track>,
        tracks_next: Option<String>,
        playlists: Vec<Playlist>,
    },
    ProfileFailed {
        user_id: u64,
        error: String,
    },
    ProfileTracksPage {
        user_id: u64,
        tracks: Vec<Track>,
        next_href: Option<String>,
    },
    ProfileLikesPage {
        user_id: u64,
        tracks: Vec<Track>,
        next_href: Option<String>,
    },
    FollowToggleResult {
        user_id: u64,
        is_following: bool,
        error: Option<String>,
    },
    LikesLoaded {
        tracks: Vec<Track>,
        next_href: Option<String>,
        append: bool,
    },
    LikesFailed(String),
    PlaylistsLoaded(Vec<Playlist>),
    PlaylistsFailed(String),
    PlaylistTracksLoaded {
        playlist_id: u64,
        tracks: Vec<Track>,
    },
    PlaylistTracksFailed(String),
    LikeToggleFailed {
        track_id: u64,
        revert_to: bool,
        error: String,
    },
    TrackBuffering {
        generation: u64,
        buffering: bool,
    },
    TrackLoadReady {
        generation: u64,
        quality: StreamQuality,
    },
    TrackLoadFailed {
        generation: u64,
        error: String,
    },
    AudioEnded,
}
