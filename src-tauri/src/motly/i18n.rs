//! Bilingual application localization (`English` default and `Tiếng Việt`).
//!
//! Uses `&'static Strings` lookup tables so UI rendering pays zero heap allocations
//! per frame for static strings while keeping formatting helpers self-contained.

use serde::{Deserialize, Serialize};

/// Supported UI display languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    English,
    Vietnamese,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::English, Self::Vietnamese];

    pub const fn native_name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Vietnamese => "Tiếng Việt",
        }
    }
}

pub struct Strings {
    // Sidebar & Navigation
    pub nav_search: &'static str,
    pub nav_likes: &'static str,
    pub nav_playlists: &'static str,
    pub nav_queue: &'static str,
    pub nav_settings: &'static str,
    pub sidebar_playlists_header: &'static str,
    pub sidebar_expand: &'static str,
    pub sidebar_collapse: &'static str,

    // Top bar & Search
    pub search_placeholder: &'static str,
    pub search_clear: &'static str,
    pub account_signin_tip: &'static str,
    pub account_settings_suffix: &'static str,
    pub search_tab_tracks: &'static str,
    pub search_tab_users: &'static str,
    pub search_users_empty_title: &'static str,
    pub search_users_empty_sub: &'static str,
    pub search_empty_title: &'static str,
    pub search_empty_sub: &'static str,
    pub search_results_label: &'static str,
    pub search_users_label: &'static str,
    pub play_all: &'static str,
    pub load_more: &'static str,
    pub loading: &'static str,

    // Likes, Playlists, Queue & Widgets
    pub likes_signin_title: &'static str,
    pub likes_signin_sub: &'static str,
    pub playlists_signin_title: &'static str,
    pub playlists_signin_sub: &'static str,
    pub signin_with_soundcloud: &'static str,
    pub account_settings_btn: &'static str,
    pub likes_title: &'static str,
    pub likes_refresh_tip: &'static str,
    pub likes_filter_hint: &'static str,
    pub likes_empty_match_title: &'static str,
    pub likes_empty_match_sub: &'static str,
    pub load_more_likes: &'static str,
    pub playlists_title: &'static str,
    pub playlists_refresh_tip: &'static str,
    pub playlists_empty_title: &'static str,
    pub playlists_empty_sub: &'static str,
    pub playlist_badge: &'static str,
    pub album_badge: &'static str,
    pub play_playlist_tip: &'static str,
    pub play_btn: &'static str,
    pub shuffle_btn: &'static str,
    pub clear_btn: &'static str,
    pub queue_title: &'static str,
    pub queue_empty_title: &'static str,
    pub queue_empty_sub: &'static str,
    pub like_tip: &'static str,
    pub unlike_tip: &'static str,
    pub add_to_queue_tip: &'static str,
    pub remove_from_queue_tip: &'static str,

    // Artist Profile View
    pub artist_fallback_name: &'static str,
    pub artist_profile_header: &'static str,
    pub back_tip: &'static str,
    pub refresh_profile_tip: &'static str,
    pub open_in_browser_tip: &'static str,
    pub retry_btn: &'static str,
    pub loading_profile: &'static str,
    pub creator_badge: &'static str,
    pub verified_badge: &'static str,
    pub play_popular_btn: &'static str,
    pub updating_btn: &'static str,
    pub following_btn: &'static str,
    pub follow_btn: &'static str,
    pub prof_popular_label: &'static str,
    pub prof_tracks_label: &'static str,
    pub prof_playlists_label: &'static str,
    pub prof_likes_label: &'static str,
    pub prof_no_tracks_title: &'static str,
    pub prof_no_tracks_sub: &'static str,
    pub prof_no_uploads_title: &'static str,
    pub prof_no_uploads_sub: &'static str,
    pub prof_no_playlists_title: &'static str,
    pub prof_no_playlists_sub: &'static str,
    pub prof_no_likes_title: &'static str,
    pub prof_no_likes_sub: &'static str,

    // Now Playing & Player Bar
    pub now_playing_upper: &'static str,
    pub now_playing_tip: &'static str,
    pub close_now_playing_tip: &'static str,
    pub close_now_playing_esc_tip: &'static str,
    pub nothing_playing: &'static str,
    pub up_next: &'static str,
    pub clear_queue_tip: &'static str,
    pub shuffle_upcoming_tip: &'static str,
    pub like_track_tip: &'static str,
    pub unlike_track_tip: &'static str,
    pub copy_sc_link_tip: &'static str,
    pub ready_to_play: &'static str,
    pub play_space_tip: &'static str,
    pub pause_space_tip: &'static str,
    pub prev_tip: &'static str,
    pub next_tip: &'static str,
    pub shuffle_tip: &'static str,
    pub mute_tip: &'static str,
    pub unmute_tip: &'static str,
    pub audio_eq_speed_tip: &'static str,

    // Window Controls & Tray
    pub win_minimize: &'static str,
    pub win_maximize: &'static str,
    pub win_restore: &'static str,
    pub win_close: &'static str,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub tray_hide: &'static str,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub tray_show: &'static str,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub tray_play_pause: &'static str,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub tray_play: &'static str,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub tray_pause: &'static str,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub tray_next: &'static str,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub tray_prev: &'static str,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub tray_quit: &'static str,

    // Settings
    pub settings_title: &'static str,
    pub tab_audio: &'static str,
    pub tab_equalizer: &'static str,
    pub tab_appearance: &'static str,
    pub tab_storage: &'static str,
    pub tab_account: &'static str,
    pub tab_about: &'static str,
    pub audio_device_title: &'static str,
    pub audio_device_sub: &'static str,
    pub system_default: &'static str,
    pub rescan_devices_tip: &'static str,
    pub default_endpoint_note: &'static str,
    pub stream_quality_title: &'static str,
    pub stream_quality_sub: &'static str,
    pub prefer_hq_title: &'static str,
    pub prefer_hq_sub: &'static str,
    pub preview_badge_tip: &'static str,
    pub preview_now_playing_note: &'static str,
    pub preview_toast: &'static str,
    pub eq_title: &'static str,
    pub eq_sub: &'static str,
    pub eq_enable: &'static str,
    pub eq_anti_clip: &'static str,
    pub lang_card_title: &'static str,
    pub lang_card_sub: &'static str,
    pub backdrop_title: &'static str,
    pub backdrop_sub: &'static str,
    pub accent_title: &'static str,
    pub accent_sub: &'static str,
    pub density_title: &'static str,
    pub density_sub: &'static str,
    pub compact_rows_title: &'static str,
    pub compact_rows_sub: &'static str,
    pub frameless_title: &'static str,
    pub frameless_sub: &'static str,
    pub cache_title: &'static str,
    pub cache_sub: &'static str,
    pub clear_cache_btn: &'static str,
    pub cache_limit_title: &'static str,
    pub tray_card_title: &'static str,
    pub tray_card_sub: &'static str,
    pub close_to_tray_title: &'static str,
    pub close_to_tray_sub: &'static str,
    pub about_desc: &'static str,
    pub about_engine: &'static str,
    pub about_config_prefix: &'static str,
    pub about_cache_prefix: &'static str,
    pub about_crash_prefix: &'static str,
    pub about_license: &'static str,

    // Login & Account View
    pub account_card_title: &'static str,
    pub account_card_sub: &'static str,
    pub browser_tab_chromium: &'static str,
    pub browser_tab_firefox: &'static str,
    pub browser_tab_manual: &'static str,
    pub recommended_badge: &'static str,
    pub chromium_heading: &'static str,
    pub chromium_desc: &'static str,
    pub signin_browser_allow_btn: &'static str,
    pub connecting_btn: &'static str,
    pub use_backup_server_btn: &'static str,
    pub gateway_hint: &'static str,
    pub waiting_browser_allow: &'static str,
    pub server_motly_badge: &'static str,
    pub server_backup_badge: &'static str,
    pub open_link_btn: &'static str,
    pub copy_link_btn: &'static str,
    pub cancel_btn: &'static str,
    pub firefox_heading: &'static str,
    pub firefox_step1: &'static str,
    pub firefox_step2: &'static str,
    pub import_firefox_btn: &'static str,
    pub firefox_fallback_oauth_btn: &'static str,
    pub manual_heading: &'static str,
    pub manual_step1: &'static str,
    pub manual_step2: &'static str,
    pub manual_step3: &'static str,
    pub show_token_btn: &'static str,
    pub hide_token_btn: &'static str,
    pub clear_input_btn: &'static str,
    pub verifying_btn: &'static str,
    pub signin_btn: &'static str,
    pub view_profile_btn: &'static str,
    pub sync_library_btn: &'static str,
    pub sign_out_btn: &'static str,
    pub standard_account: &'static str,
    pub mode_direct_api: &'static str,
    pub mode_motly_oauth: &'static str,
    pub mode_backup_oauth: &'static str,
    pub mode_signed_in: &'static str,

    // Toasts & Errors
    pub toast_opening_browser: &'static str,
    pub toast_opening_backup_browser: &'static str,
    pub toast_oauth_cancelled: &'static str,
    pub toast_cookie_imported: &'static str,
    pub toast_cookie_not_found: &'static str,
    pub err_invalid_token: &'static str,
    pub toast_signed_out: &'static str,
    pub toast_signin_to_follow: &'static str,
    pub toast_signin_to_like: &'static str,
    pub toast_queue_shuffled: &'static str,
    pub toast_link_copied: &'static str,
    pub toast_track_link_copied: &'static str,
    pub toast_syncing_library: &'static str,
}

static ENGLISH_STRINGS: Strings = Strings {
    nav_search: "Search",
    nav_likes: "Liked Tracks",
    nav_playlists: "Playlists",
    nav_queue: "Queue",
    nav_settings: "Settings",
    sidebar_playlists_header: "PLAYLISTS",
    sidebar_expand: "Expand sidebar",
    sidebar_collapse: "Collapse sidebar",

    search_placeholder: "Search tracks, artists, remixes...",
    search_clear: "Clear search",
    account_signin_tip: "Sign in to SoundCloud",
    account_settings_suffix: "Account Settings",
    search_tab_tracks: "Tracks",
    search_tab_users: "Artists & Users",
    search_users_empty_title: "Find Artists & Creators",
    search_users_empty_sub: "Search by artist handle or display name, then click a profile card to explore their tracks.",
    search_empty_title: "Search SoundCloud",
    search_empty_sub: "Press Enter or Ctrl+F to find tracks, artists, and DJ sets.",
    search_results_label: "Search Results",
    search_users_label: "Artists & Users",
    play_all: "Play All",
    load_more: "Load More",
    loading: "Loading...",

    likes_signin_title: "Sign in to access Liked Tracks",
    likes_signin_sub: "Authorize with one click in your browser or choose your browser method in Account Settings.",
    playlists_signin_title: "Sign in to browse Playlists",
    playlists_signin_sub: "Authorize with one click in your browser or choose your browser method in Account Settings.",
    signin_with_soundcloud: "Sign in with SoundCloud",
    account_settings_btn: "Account Settings",
    likes_title: "Liked Tracks",
    likes_refresh_tip: "Refresh liked tracks",
    likes_filter_hint: "Filter liked tracks...",
    likes_empty_match_title: "No matching liked tracks",
    likes_empty_match_sub: "Try clearing the filter or refreshing your library.",
    load_more_likes: "Load More Likes",
    playlists_title: "Playlists",
    playlists_refresh_tip: "Refresh playlists",
    playlists_empty_title: "No playlists found",
    playlists_empty_sub: "Create or like playlists on SoundCloud, then refresh.",
    playlist_badge: "PLAYLIST",
    album_badge: "ALBUM",
    play_playlist_tip: "Play playlist",
    play_btn: "Play",
    shuffle_btn: "Shuffle",
    clear_btn: "Clear",
    queue_title: "Queue",
    queue_empty_title: "Your queue is empty",
    queue_empty_sub: "Play any track from Search, Liked Tracks, or Playlists to populate the queue.",
    like_tip: "Like",
    unlike_tip: "Unlike",
    add_to_queue_tip: "Add to queue",
    remove_from_queue_tip: "Remove from queue",

    artist_fallback_name: "Artist",
    artist_profile_header: "Artist Profile",
    back_tip: "Back",
    refresh_profile_tip: "Refresh profile",
    open_in_browser_tip: "Open profile in browser",
    retry_btn: "Retry",
    loading_profile: "Loading profile from SoundCloud...",
    creator_badge: "CREATOR",
    verified_badge: "VERIFIED",
    play_popular_btn: "Play Popular",
    updating_btn: "Updating...",
    following_btn: "Following",
    follow_btn: "Follow",
    prof_popular_label: "Popular",
    prof_tracks_label: "Tracks",
    prof_playlists_label: "Playlists & Albums",
    prof_likes_label: "Likes",
    prof_no_tracks_title: "No tracks found",
    prof_no_tracks_sub: "This creator has no public tracks yet.",
    prof_no_uploads_title: "No tracks uploaded",
    prof_no_uploads_sub: "This creator hasn't posted any public tracks.",
    prof_no_playlists_title: "No public playlists or albums",
    prof_no_playlists_sub: "This creator has no public playlists or albums.",
    prof_no_likes_title: "No public liked tracks",
    prof_no_likes_sub: "This creator's likes are empty or private.",

    now_playing_upper: "NOW PLAYING",
    now_playing_tip: "Now Playing",
    close_now_playing_tip: "Close Now Playing",
    close_now_playing_esc_tip: "Close Now Playing (Esc)",
    nothing_playing: "Nothing playing yet",
    up_next: "Up Next",
    clear_queue_tip: "Clear queue",
    shuffle_upcoming_tip: "Shuffle upcoming",
    like_track_tip: "Like track",
    unlike_track_tip: "Unlike track",
    copy_sc_link_tip: "Copy SoundCloud link",
    ready_to_play: "Ready to play SoundCloud",
    play_space_tip: "Play (Space)",
    pause_space_tip: "Pause (Space)",
    prev_tip: "Previous (Ctrl+Left)",
    next_tip: "Next (Ctrl+Right)",
    shuffle_tip: "Shuffle",
    mute_tip: "Mute",
    unmute_tip: "Unmute",
    audio_eq_speed_tip: "Audio, Equalizer & Speed",

    win_minimize: "Minimize",
    win_maximize: "Maximize",
    win_restore: "Restore",
    win_close: "Close",
    tray_hide: "Hide MotlySCL",
    tray_show: "Show MotlySCL",
    tray_play_pause: "Play / Pause",
    tray_play: "Play",
    tray_pause: "Pause",
    tray_next: "Next Track",
    tray_prev: "Previous Track",
    tray_quit: "Quit",

    settings_title: "Settings",
    tab_audio: "Audio",
    tab_equalizer: "Equalizer",
    tab_appearance: "Appearance",
    tab_storage: "Storage & Cache",
    tab_account: "Account & General",
    tab_about: "About",
    audio_device_title: "Audio Output Device",
    audio_device_sub: "Switch soundcards or headphones live without restarting playback.",
    system_default: "System Default",
    rescan_devices_tip: "Rescan audio output devices",
    default_endpoint_note: "Using active OS default audio endpoint.",
    stream_quality_title: "Streaming Quality & Speed",
    stream_quality_sub: "Control non-DRM 256kbps AAC preference and playback rate. Widevine/PlayReady DRM tracks play a 30s preview.",
    prefer_hq_title: "Prefer High-Bitrate AAC (256kbps Non-DRM Go+)",
    prefer_hq_sub: "Requests 256kbps/160kbps AAC on tracks without Widevine/PlayReady CENC DRM.",
    preview_badge_tip: "Playing 30s official SoundCloud preview — full track uses Widevine/PlayReady DRM (requires browser CDM) or requires Go+.",
    preview_now_playing_note: "30s Official Preview · Full track locked by Widevine/PlayReady DRM",
    preview_toast: "Playing 30s official preview (Widevine/PlayReady DRM track)",
    eq_title: "10-Band Graphic Equalizer",
    eq_sub: "Pure-Rust RBJ biquad filter bank applied live with zero restart and click-free gliding.",
    eq_enable: "Enable Equalizer",
    eq_anti_clip: "Auto-Headroom (Anti-Clip)",
    lang_card_title: "Language / Ngôn ngữ",
    lang_card_sub: "Switch the interface language between English and Tiếng Việt.",
    backdrop_title: "Backdrop Style",
    backdrop_sub: "Choose between animated 3-color cover art or ultra-low-power static themes.",
    accent_title: "Accent Color",
    accent_sub: "Automatically adapt to the active track cover or pin a fixed accent color.",
    density_title: "Interface Density & Window Chrome",
    density_sub: "Tune track list compactness and custom frameless window header.",
    compact_rows_title: "Compact Track Rows",
    compact_rows_sub: "Fit more tracks on screen with tighter 48px row height.",
    frameless_title: "Frameless Integrated Titlebar",
    frameless_sub: "Replaces the OS titlebar with integrated window controls (takes effect on next launch).",
    cache_title: "Streaming Audio Disk Cache",
    cache_sub: "Tracks stream through disk cache so RAM stays flat without buffering full audio files.",
    clear_cache_btn: "Clear Cache",
    cache_limit_title: "Maximum Disk Cache Limit (LRU)",
    tray_card_title: "System Tray & Window Behavior",
    tray_card_sub: "Keep music playing in the background at near-zero CPU when closing the window.",
    close_to_tray_title: "Minimize to System Tray on Close",
    close_to_tray_sub: "Clicking the close button hides MotlySCL to the system tray instead of exiting.",
    about_desc: "Ultra-lightweight pure Native Rust SoundCloud client for Windows.",
    about_engine: "Engine: winit + glutin + egui_glow (OpenGL) + rodio/symphonia + rustls (zero Electron, zero WebView2).",
    about_config_prefix: "Config file:",
    about_cache_prefix: "Audio cache:",
    about_crash_prefix: "Crash log:",
    about_license: "Open Source under GPL-3.0 License. Core API & auth logic adapted from LazerProOk1/soundcloud_mod (MIT License).",

    account_card_title: "SoundCloud Account",
    account_card_sub: "Select your browser below for the easiest, safest sign-in experience.",
    browser_tab_chromium: "Chrome / Edge / Brave & Others",
    browser_tab_firefox: "Firefox / Zen / LibreWolf",
    browser_tab_manual: "Manual Token (F12)",
    recommended_badge: "RECOMMENDED",
    chromium_heading: "1-Click Browser Authorization (Chrome, Edge, Brave, Opera, Cốc Cốc & All Browsers)",
    chromium_desc: "Sign in directly with SoundCloud OAuth 2.1 (PKCE). Your default browser opens SoundCloud's official authorization screen and returns directly to Nimovay's local 127.0.0.1 callback without any third-party relay.",
    signin_browser_allow_btn: "Sign in with SoundCloud (Browser Allow)",
    connecting_btn: "Connecting...",
    use_backup_server_btn: "Reconfigure OAuth App",
    gateway_hint: "Direct SoundCloud OAuth 2.1 (PKCE) via secure.soundcloud.com -> http://127.0.0.1 callback (no third-party proxy)",
    waiting_browser_allow: "Waiting for 'Allow' confirmation in your browser...",
    server_motly_badge: "Direct: secure.soundcloud.com",
    server_backup_badge: "Direct: Local Loopback",
    open_link_btn: "Open Link",
    copy_link_btn: "Copy Link",
    cancel_btn: "Cancel",
    firefox_heading: "Instant Cookie Import (Firefox, Zen Browser, LibreWolf, Floorp, Waterfox)",
    firefox_step1: "1. Make sure you are signed in to soundcloud.com in Firefox, Zen, LibreWolf, Floorp, or Waterfox.",
    firefox_step2: "2. Click below to read a safe temporary copy of cookies.sqlite and unlock Direct api-v2 (non-DRM 256kbps AAC; Widevine tracks play 30s preview).",
    import_firefox_btn: "Auto-Import Firefox / Zen Cookie",
    firefox_fallback_oauth_btn: "Use 1-Click Browser Allow Instead",
    manual_heading: "Direct oauth_token / Smart Paste (Any Browser via DevTools F12)",
    manual_step1: "1. Open soundcloud.com and sign in with your account.",
    manual_step2: "2. Press F12 -> Application (Chrome/Edge/Brave) or Storage (Firefox) -> Cookies -> https://soundcloud.com.",
    manual_step3: "3. Copy the oauth_token cookie (starts with 2-...), or paste a Cookie header / cURL / JSON snippet below:",
    show_token_btn: "Show",
    hide_token_btn: "Hide",
    clear_input_btn: "Clear",
    verifying_btn: "Verifying...",
    signin_btn: "Sign In",
    view_profile_btn: "View Profile",
    sync_library_btn: "Sync Library",
    sign_out_btn: "Sign Out",
    standard_account: "Standard Account",
    mode_direct_api: "Direct api-v2",
    mode_motly_oauth: "SoundCloud OAuth 2.1 (Direct)",
    mode_backup_oauth: "Direct OAuth",
    mode_signed_in: "Signed In",

    toast_opening_browser: "Opening SoundCloud OAuth (secure.soundcloud.com) in your browser...",
    toast_opening_backup_browser: "Opening SoundCloud OAuth in your browser...",
    toast_oauth_cancelled: "Browser sign-in cancelled",
    toast_cookie_imported: "Imported Firefox / Zen session cookie, verifying...",
    toast_cookie_not_found: "No SoundCloud cookie found in Firefox/Zen profiles — use Browser Allow login instead.",
    err_invalid_token: "Invalid token format. Paste oauth_token, Cookie header, cURL, or use Browser Allow sign-in.",
    toast_signed_out: "Signed out",
    toast_signin_to_follow: "Sign in to follow creators",
    toast_signin_to_like: "Sign in to like tracks",
    toast_queue_shuffled: "Queue shuffled",
    toast_link_copied: "Link copied to clipboard",
    toast_track_link_copied: "Track link copied",
    toast_syncing_library: "Syncing SoundCloud library...",
};

static VIETNAMESE_STRINGS: Strings = Strings {
    nav_search: "Tìm kiếm",
    nav_likes: "Bài đã thích",
    nav_playlists: "Danh sách phát",
    nav_queue: "Hàng đợi",
    nav_settings: "Cài đặt",
    sidebar_playlists_header: "DANH SÁCH PHÁT",
    sidebar_expand: "Mở rộng thanh bên",
    sidebar_collapse: "Thu gọn thanh bên",

    search_placeholder: "Tìm bài hát, nghệ sĩ, bản remix...",
    search_clear: "Xóa tìm kiếm",
    account_signin_tip: "Đăng nhập SoundCloud",
    account_settings_suffix: "Cài đặt tài khoản",
    search_tab_tracks: "Bài hát",
    search_tab_users: "Nghệ sĩ & Người dùng",
    search_users_empty_title: "Tìm Nghệ sĩ & Nhà sáng tạo",
    search_users_empty_sub: "Tìm theo tên hiển thị hoặc handle của nghệ sĩ, sau đó bấm vào thẻ để khám phá nhạc của họ.",
    search_empty_title: "Tìm kiếm trên SoundCloud",
    search_empty_sub: "Nhấn Enter hoặc Ctrl+F để tìm bài hát, nghệ sĩ và DJ set.",
    search_results_label: "Kết quả tìm kiếm",
    search_users_label: "Nghệ sĩ & Người dùng",
    play_all: "Phát tất cả",
    load_more: "Tải thêm",
    loading: "Đang tải...",

    likes_signin_title: "Đăng nhập để xem Bài đã thích",
    likes_signin_sub: "Cấp quyền 1 chạm trên trình duyệt hoặc chọn cách đăng nhập theo trình duyệt trong Cài đặt tài khoản.",
    playlists_signin_title: "Đăng nhập để duyệt Danh sách phát",
    playlists_signin_sub: "Cấp quyền 1 chạm trên trình duyệt hoặc chọn cách đăng nhập theo trình duyệt trong Cài đặt tài khoản.",
    signin_with_soundcloud: "Đăng nhập SoundCloud",
    account_settings_btn: "Cài đặt tài khoản",
    likes_title: "Bài đã thích",
    likes_refresh_tip: "Làm mới bài đã thích",
    likes_filter_hint: "Lọc nhanh bài đã thích...",
    likes_empty_match_title: "Không có bài đã thích phù hợp",
    likes_empty_match_sub: "Thử xóa bộ lọc hoặc làm mới thư viện của bạn.",
    load_more_likes: "Tải thêm bài đã thích",
    playlists_title: "Danh sách phát",
    playlists_refresh_tip: "Làm mới danh sách phát",
    playlists_empty_title: "Chưa có danh sách phát",
    playlists_empty_sub: "Hãy tạo hoặc thích danh sách phát trên SoundCloud rồi làm mới.",
    playlist_badge: "DANH SÁCH PHÁT",
    album_badge: "ALBUM",
    play_playlist_tip: "Phát danh sách",
    play_btn: "Phát",
    shuffle_btn: "Trộn bài",
    clear_btn: "Xóa hết",
    queue_title: "Hàng đợi",
    queue_empty_title: "Hàng đợi đang trống",
    queue_empty_sub: "Phát bất kỳ bài nào từ Tìm kiếm, Bài đã thích hoặc Danh sách phát để thêm vào hàng đợi.",
    like_tip: "Thích",
    unlike_tip: "Bỏ thích",
    add_to_queue_tip: "Thêm vào hàng đợi",
    remove_from_queue_tip: "Xóa khỏi hàng đợi",

    artist_fallback_name: "Nghệ sĩ",
    artist_profile_header: "Hồ sơ Nghệ sĩ",
    back_tip: "Quay lại",
    refresh_profile_tip: "Làm mới hồ sơ",
    open_in_browser_tip: "Mở hồ sơ trên trình duyệt",
    retry_btn: "Thử lại",
    loading_profile: "Đang tải hồ sơ từ SoundCloud...",
    creator_badge: "NGHỆ SĨ",
    verified_badge: "ĐÃ XÁC MINH",
    play_popular_btn: "Phát nổi bật",
    updating_btn: "Đang cập nhật...",
    following_btn: "Đang theo dõi",
    follow_btn: "Theo dõi",
    prof_popular_label: "Nổi bật",
    prof_tracks_label: "Bài hát",
    prof_playlists_label: "Playlist & Album",
    prof_likes_label: "Đã thích",
    prof_no_tracks_title: "Không tìm thấy bài hát",
    prof_no_tracks_sub: "Nghệ sĩ này chưa có bài hát công khai nào.",
    prof_no_uploads_title: "Chưa có bài hát đăng tải",
    prof_no_uploads_sub: "Nghệ sĩ này chưa đăng bài hát công khai nào.",
    prof_no_playlists_title: "Chưa có playlist hoặc album công khai",
    prof_no_playlists_sub: "Nghệ sĩ này chưa có playlist hay album công khai.",
    prof_no_likes_title: "Chưa có bài đã thích công khai",
    prof_no_likes_sub: "Danh sách thích của nghệ sĩ này đang trống hoặc để riêng tư.",

    now_playing_upper: "ĐANG PHÁT",
    now_playing_tip: "Đang phát",
    close_now_playing_tip: "Đóng Đang phát",
    close_now_playing_esc_tip: "Đóng Đang phát (Esc)",
    nothing_playing: "Chưa có bài hát nào đang phát",
    up_next: "Tiếp theo",
    clear_queue_tip: "Xóa hàng đợi",
    shuffle_upcoming_tip: "Trộn danh sách tiếp theo",
    like_track_tip: "Thích bài hát",
    unlike_track_tip: "Bỏ thích bài hát",
    copy_sc_link_tip: "Sao chép liên kết SoundCloud",
    ready_to_play: "Sẵn sàng phát nhạc SoundCloud",
    play_space_tip: "Phát (Space)",
    pause_space_tip: "Tạm dừng (Space)",
    prev_tip: "Bài trước (Ctrl+Left)",
    next_tip: "Bài sau (Ctrl+Right)",
    shuffle_tip: "Phát ngẫu nhiên",
    mute_tip: "Tắt tiếng",
    unmute_tip: "Bật tiếng",
    audio_eq_speed_tip: "Âm thanh, Equalizer & Tốc độ",

    win_minimize: "Thu nhỏ",
    win_maximize: "Phóng to",
    win_restore: "Khôi phục",
    win_close: "Đóng",
    tray_hide: "Ẩn MotlySCL",
    tray_show: "Hiện MotlySCL",
    tray_play_pause: "Phát / Tạm dừng",
    tray_play: "Phát",
    tray_pause: "Tạm dừng",
    tray_next: "Bài tiếp theo",
    tray_prev: "Bài trước",
    tray_quit: "Thoát",

    settings_title: "Cài đặt",
    tab_audio: "Âm thanh",
    tab_equalizer: "Equalizer",
    tab_appearance: "Giao diện",
    tab_storage: "Bộ nhớ đệm",
    tab_account: "Tài khoản & Chung",
    tab_about: "Giới thiệu",
    audio_device_title: "Thiết bị đầu ra âm thanh",
    audio_device_sub: "Chuyển đổi card âm thanh hoặc tai nghe trực tiếp không cần khởi động lại.",
    system_default: "Mặc định hệ thống",
    rescan_devices_tip: "Quét lại thiết bị âm thanh",
    default_endpoint_note: "Đang dùng thiết bị âm thanh mặc định của hệ điều hành.",
    stream_quality_title: "Chất lượng phát & Tốc độ",
    stream_quality_sub: "Điều chỉnh ưu tiên 256kbps AAC (bài không khóa DRM) và tốc độ phát. Bài khóa Widevine/PlayReady phát thử 30s.",
    prefer_hq_title: "Ưu tiên AAC chất lượng cao (256kbps Go+ không DRM)",
    prefer_hq_sub: "Yêu cầu luồng 256kbps/160kbps AAC trên các bài không dính khóa Widevine/PlayReady CENC DRM.",
    preview_badge_tip: "Đang phát bản nghe thử 30s chính chủ — bài gốc dùng khóa Widevine/PlayReady DRM (cần trình duyệt có CDM) hoặc yêu cầu Go+.",
    preview_now_playing_note: "Bản nghe thử 30s · Bài gốc khóa Widevine/PlayReady DRM",
    preview_toast: "Đang phát bản nghe thử 30s (bài khóa Widevine/PlayReady DRM)",
    eq_title: "Bộ cân bằng đồ họa 10 dải (Equalizer)",
    eq_sub: "Bộ lọc RBJ biquad thuần Rust áp dụng tức thì không gián đoạn và chuyển mượt không tiếng lách tách.",
    eq_enable: "Bật Equalizer",
    eq_anti_clip: "Tự động chống méo (Anti-Clip)",
    lang_card_title: "Ngôn ngữ / Language",
    lang_card_sub: "Chuyển đổi ngôn ngữ giao diện giữa Tiếng Anh (English) và Tiếng Việt.",
    backdrop_title: "Kiểu nền động",
    backdrop_sub: "Chọn giữa nền động 3 màu trích xuất từ ảnh bìa hoặc nền tĩnh siêu tiết kiệm pin.",
    accent_title: "Màu nhấn giao diện",
    accent_sub: "Tự động đồng bộ màu theo ảnh bìa bài đang phát hoặc ghim màu cố định.",
    density_title: "Mật độ giao diện & Thanh tiêu đề",
    density_sub: "Điều chỉnh độ thoáng danh sách bài hát và thanh tiêu đề không viền.",
    compact_rows_title: "Hàng bài hát thu gọn",
    compact_rows_sub: "Hiển thị nhiều bài hát hơn trên màn hình với chiều cao hàng 48px.",
    frameless_title: "Thanh tiêu đề tích hợp không viền",
    frameless_sub: "Thay thanh tiêu đề hệ điều hành bằng cụm nút điều khiển tích hợp (áp dụng ở lần mở sau).",
    cache_title: "Bộ nhớ đệm đĩa phát nhạc",
    cache_sub: "Bài hát phát qua bộ nhớ đệm đĩa giúp RAM luôn gọn nhẹ, không ôm toàn bộ tệp âm thanh.",
    clear_cache_btn: "Xóa bộ đệm",
    cache_limit_title: "Giới hạn bộ nhớ đệm tối đa (LRU)",
    tray_card_title: "Khay hệ thống & Hành vi cửa sổ",
    tray_card_sub: "Giữ nhạc phát nền ở mức ~0% CPU khi bấm đóng cửa sổ.",
    close_to_tray_title: "Thu nhỏ xuống khay hệ thống khi bấm Đóng",
    close_to_tray_sub: "Bấm nút đóng sẽ ẩn MotlySCL xuống khay hệ thống thay vì thoát hẳn ứng dụng.",
    about_desc: "Trình nghe nhạc SoundCloud thuần Native Rust siêu nhẹ cho Windows.",
    about_engine: "Nhân xử lý: winit + glutin + egui_glow (OpenGL) + rodio/symphonia + rustls (không Electron, không WebView2).",
    about_config_prefix: "Tệp cấu hình:",
    about_cache_prefix: "Đệm âm thanh:",
    about_crash_prefix: "Nhật ký lỗi:",
    about_license: "Mã nguồn mở giấy phép GPL-3.0. Logic API & xác thực nền tảng tham khảo từ LazerProOk1/soundcloud_mod (MIT).",

    account_card_title: "Tài khoản SoundCloud",
    account_card_sub: "Chọn trình duyệt bạn đang sử dụng bên dưới để được hướng dẫn đăng nhập nhanh và an toàn nhất.",
    browser_tab_chromium: "Chrome / Edge / Brave & Khác",
    browser_tab_firefox: "Firefox / Zen / LibreWolf",
    browser_tab_manual: "Nhập Token (F12)",
    recommended_badge: "KHUYÊN DÙNG",
    chromium_heading: "Đăng nhập 1-Click qua Trình duyệt (Chrome, Edge, Brave, Opera, Cốc Cốc & Mọi trình duyệt)",
    chromium_desc: "Đăng nhập trực tiếp bằng SoundCloud OAuth 2.1 (PKCE). Trình duyệt sẽ mở trang ủy quyền chính thức của SoundCloud và trả mã trực tiếp về cổng cục bộ 127.0.0.1 của Nimovay — không qua máy chủ trung gian.",
    signin_browser_allow_btn: "Đăng nhập SoundCloud (Browser Allow)",
    connecting_btn: "Đang kết nối...",
    use_backup_server_btn: "Cấu hình OAuth App",
    gateway_hint: "Kết nối trực tiếp SoundCloud OAuth 2.1 (PKCE) qua secure.soundcloud.com -> callback 127.0.0.1 (không qua trung gian)",
    waiting_browser_allow: "Đang chờ bạn bấm 'Allow' xác nhận trên trình duyệt...",
    server_motly_badge: "Trực tiếp: secure.soundcloud.com",
    server_backup_badge: "Cục bộ: 127.0.0.1 Callback",
    open_link_btn: "Mở lại liên kết",
    copy_link_btn: "Sao chép liên kết",
    cancel_btn: "Hủy",
    firefox_heading: "Nhập Cookie tức thì (Firefox, Zen Browser, LibreWolf, Floorp, Waterfox)",
    firefox_step1: "1. Đảm bảo bạn đã đăng nhập sẵn soundcloud.com trên Firefox, Zen, LibreWolf, Floorp hoặc Waterfox.",
    firefox_step2: "2. Bấm nút bên dưới để đọc bản sao tạm an toàn của cookies.sqlite, mở khóa Direct api-v2 (256kbps AAC cho bài không khóa Widevine; bài khóa DRM phát 30s preview).",
    import_firefox_btn: "Tự động nhập Cookie Firefox / Zen",
    firefox_fallback_oauth_btn: "Dùng đăng nhập 1-Click trình duyệt",
    manual_heading: "Nhập trực tiếp oauth_token / Dán thông minh (Mọi trình duyệt qua F12)",
    manual_step1: "1. Mở soundcloud.com trên trình duyệt và đăng nhập tài khoản của bạn.",
    manual_step2: "2. Nhấn F12 -> Application (Chrome/Edge/Brave) hoặc Storage (Firefox) -> Cookies -> https://soundcloud.com.",
    manual_step3: "3. Sao chép giá trị oauth_token (bắt đầu bằng 2-...), hoặc dán cả chuỗi Cookie / lệnh cURL / JSON vào ô bên dưới:",
    show_token_btn: "Hiện",
    hide_token_btn: "Ẩn",
    clear_input_btn: "Xóa",
    verifying_btn: "Đang xác thực...",
    signin_btn: "Đăng nhập",
    view_profile_btn: "Xem hồ sơ",
    sync_library_btn: "Đồng bộ thư viện",
    sign_out_btn: "Đăng xuất",
    standard_account: "Tài khoản Tiêu chuẩn",
    mode_direct_api: "Direct api-v2",
    mode_motly_oauth: "SoundCloud OAuth 2.1 (Trực tiếp)",
    mode_backup_oauth: "OAuth Trực tiếp",
    mode_signed_in: "Đã đăng nhập",

    toast_opening_browser: "Đang mở trang ủy quyền SoundCloud (secure.soundcloud.com)...",
    toast_opening_backup_browser: "Đang mở trang ủy quyền SoundCloud...",
    toast_oauth_cancelled: "Đã hủy đăng nhập qua trình duyệt",
    toast_cookie_imported: "Đã nhập cookie từ Firefox / Zen, đang xác thực...",
    toast_cookie_not_found: "Không tìm thấy cookie SoundCloud trong Firefox/Zen — hãy dùng đăng nhập 1-Click Browser Allow.",
    err_invalid_token: "Định dạng token không hợp lệ. Hãy dán oauth_token, Cookie header, cURL hoặc dùng Browser Allow.",
    toast_signed_out: "Đã đăng xuất",
    toast_signin_to_follow: "Hãy đăng nhập để theo dõi nghệ sĩ",
    toast_signin_to_like: "Hãy đăng nhập để thích bài hát",
    toast_queue_shuffled: "Đã trộn hàng đợi",
    toast_link_copied: "Đã sao chép liên kết",
    toast_track_link_copied: "Đã sao chép liên kết bài hát",
    toast_syncing_library: "Đang đồng bộ thư viện SoundCloud...",
};

pub const fn tr(lang: Language) -> &'static Strings {
    match lang {
        Language::English => &ENGLISH_STRINGS,
        Language::Vietnamese => &VIETNAMESE_STRINGS,
    }
}

pub fn tracks_count(lang: Language, count: usize) -> String {
    match lang {
        Language::English => format!("{count} tracks"),
        Language::Vietnamese => format!("{count} bài hát"),
    }
}

pub fn playlist_subtitle(lang: Language, track_count: usize, creator: &str) -> String {
    match lang {
        Language::English => format!("{track_count} tracks · {creator}"),
        Language::Vietnamese => format!("{track_count} bài hát · {creator}"),
    }
}

pub fn followers_tracks(lang: Language, followers: &str, tracks: u64) -> String {
    match lang {
        Language::English => format!("{followers} followers · {tracks} tracks"),
        Language::Vietnamese => format!("{followers} người theo dõi · {tracks} bài hát"),
    }
}

pub fn profile_stats_line(
    lang: Language,
    followers: &str,
    following: &str,
    tracks: u64,
    likes: &str,
) -> String {
    match lang {
        Language::English => format!(
            "{followers} followers  ·  {following} following  ·  {tracks} tracks  ·  {likes} likes"
        ),
        Language::Vietnamese => format!(
            "{followers} người theo dõi  ·  {following} đang theo dõi  ·  {tracks} bài hát  ·  {likes} lượt thích"
        ),
    }
}

pub fn view_artist_profile_tip(lang: Language, artist: &str) -> String {
    match lang {
        Language::English => format!("View {artist} profile"),
        Language::Vietnamese => format!("Xem hồ sơ {artist}"),
    }
}

pub fn back_to_tip(lang: Language, label: &str) -> String {
    match lang {
        Language::English => format!("Back to {label}"),
        Language::Vietnamese => format!("Quay lại {label}"),
    }
}

pub fn playback_speed_label(lang: Language, speed: f32) -> String {
    match lang {
        Language::English => format!("Playback Speed: {speed:.2}×"),
        Language::Vietnamese => format!("Tốc độ phát: {speed:.2}×"),
    }
}

pub fn brightness_label(lang: Language, pct: i32) -> String {
    match lang {
        Language::English => format!("Backdrop Brightness: {pct}%"),
        Language::Vietnamese => format!("Độ sáng nền: {pct}%"),
    }
}

pub fn cache_used_label(lang: Language, mb: f64, tracks: usize) -> String {
    match lang {
        Language::English => format!("{mb:.1} MB used  ·  {tracks} cached tracks"),
        Language::Vietnamese => format!("Đã dùng {mb:.1} MB  ·  {tracks} bài đã đệm"),
    }
}

pub fn cache_folder_label(lang: Language, path: &str) -> String {
    match lang {
        Language::English => format!("Folder: {path}"),
        Language::Vietnamese => format!("Thư mục: {path}"),
    }
}

pub fn eq_preset_label(lang: Language, preset_key: &'static str) -> &'static str {
    match lang {
        Language::English => preset_key,
        Language::Vietnamese => match preset_key {
            "Flat" => "Phẳng (Flat)",
            "Bass Boost" => "Tăng Bass",
            "Vocal" => "Giọng hát (Vocal)",
            "Electronic" => "Điện tử (EDM)",
            "Rock" => "Rock",
            "Pop" => "Pop",
            "Acoustic" => "Acoustic",
            "Late Night" => "Nghe đêm (Late Night)",
            other => other,
        },
    }
}

pub fn signed_in_toast(lang: Language, username: &str) -> String {
    match lang {
        Language::English => format!("Signed in as {username}"),
        Language::Vietnamese => format!("Đã đăng nhập với tên {username}"),
    }
}

pub fn signed_in_oauth_toast(lang: Language, username: &str, is_primary: bool) -> String {
    match (lang, is_primary) {
        (Language::English, true) => {
            format!("Signed in via direct SoundCloud OAuth as {username}")
        }
        (Language::English, false) => format!("Signed in directly as {username}"),
        (Language::Vietnamese, true) => {
            format!("Đã đăng nhập trực tiếp SoundCloud OAuth với tên {username}")
        }
        (Language::Vietnamese, false) => {
            format!("Đã đăng nhập trực tiếp với tên {username}")
        }
    }
}

pub fn playback_failed_toast(lang: Language, err: &str) -> String {
    match lang {
        Language::English => format!("Playback failed: {err}"),
        Language::Vietnamese => format!("Phát nhạc thất bại: {err}"),
    }
}

pub fn added_to_queue_toast(lang: Language, title: &str) -> String {
    match lang {
        Language::English => format!("Added '{title}' to queue"),
        Language::Vietnamese => format!("Đã thêm '{title}' vào hàng đợi"),
    }
}

pub fn audio_output_toast(lang: Language, device: &str) -> String {
    match lang {
        Language::English => format!("Audio output: {device}"),
        Language::Vietnamese => format!("Đầu ra âm thanh: {device}"),
    }
}

pub fn cleared_cache_toast(lang: Language, count: usize) -> String {
    match lang {
        Language::English => format!("Cleared {count} cached audio files"),
        Language::Vietnamese => format!("Đã xóa {count} tệp nhạc đệm"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_language_is_english_and_all_variants_have_distinct_translations() {
        assert_eq!(Language::default(), Language::English);
        let en = tr(Language::English);
        let vi = tr(Language::Vietnamese);

        assert_ne!(en.settings_title, vi.settings_title);
        assert_ne!(en.account_card_title, vi.account_card_title);
        assert_ne!(en.nav_search, vi.nav_search);
        assert!(!en.chromium_desc.is_empty());
        assert!(!vi.chromium_desc.is_empty());
        assert!(en.gateway_hint.contains("secure.soundcloud.com"));
        assert!(vi.gateway_hint.contains("secure.soundcloud.com"));
    }

    #[test]
    fn formatted_helpers_render_clean_english_and_vietnamese() {
        assert_eq!(tracks_count(Language::English, 5), "5 tracks");
        assert_eq!(tracks_count(Language::Vietnamese, 5), "5 bài hát");
        assert_eq!(
            eq_preset_label(Language::Vietnamese, "Bass Boost"),
            "Tăng Bass"
        );
        assert!(signed_in_oauth_toast(Language::Vietnamese, "Minh", true).contains("SoundCloud OAuth"));
    }
}
