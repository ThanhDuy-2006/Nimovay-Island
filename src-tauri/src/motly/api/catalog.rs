use std::collections::{HashMap, HashSet};

use reqwest::Method;
use serde::Deserialize;
use unicode_normalization::UnicodeNormalization;

use crate::motly::api::{SoundCloudClient, SC_API_V2};
use crate::motly::models::{Playlist, Track};

/// Normalizes text to Unicode NFC so Vietnamese combining diacritics render
/// cleanly on precomposed glyphs in `egui` without drifting off base letters.
pub fn normalize_nfc(raw: &str) -> String {
    raw.trim().nfc().collect()
}

#[derive(Debug, Deserialize)]
pub(crate) struct RawUserDto {
    pub id: Option<u64>,
    pub urn: Option<String>,
    pub username: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct RawPublisherMetaDto {
    pub artist: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct RawTrackDto {
    pub id: u64,
    pub urn: Option<String>,
    pub title: Option<String>,
    pub duration: Option<u64>,
    pub full_duration: Option<u64>,
    pub artwork_url: Option<String>,
    pub permalink_url: Option<String>,
    pub track_authorization: Option<String>,
    pub policy: Option<String>,
    pub monetization_model: Option<String>,
    pub access: Option<String>,
    #[serde(default)]
    pub user_favorite: bool,
    pub publisher_metadata: Option<RawPublisherMetaDto>,
    pub user: Option<RawUserDto>,
}

#[derive(Debug, Deserialize)]
struct SearchTracksResponse {
    #[serde(default)]
    collection: Vec<RawTrackDto>,
    next_href: Option<String>,
}

#[derive(Debug, Deserialize)]
struct LikeItemDto {
    track: Option<RawTrackDto>,
}

#[derive(Debug, Deserialize)]
struct TrackLikesResponse {
    #[serde(default)]
    collection: Vec<LikeItemDto>,
    next_href: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum PagedTrackEntryDto {
    Wrapped { track: RawTrackDto },
    Direct(RawTrackDto),
}

impl PagedTrackEntryDto {
    fn into_raw(self) -> RawTrackDto {
        match self {
            Self::Wrapped { track } | Self::Direct(track) => track,
        }
    }
}

#[derive(Debug, Deserialize)]
struct PagedTrackPageResponse {
    #[serde(default)]
    collection: Vec<PagedTrackEntryDto>,
    #[serde(default)]
    page: usize,
    #[serde(default)]
    has_more: bool,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum PagedPlaylistEntryDto {
    Wrapped { playlist: RawPlaylistDto },
    Direct(RawPlaylistDto),
}

impl PagedPlaylistEntryDto {
    fn into_raw(self) -> RawPlaylistDto {
        match self {
            Self::Wrapped { playlist } | Self::Direct(playlist) => playlist,
        }
    }
}

#[derive(Debug, Deserialize)]
struct PagedPlaylistPageResponse {
    #[serde(default)]
    collection: Vec<PagedPlaylistEntryDto>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct RawPlaylistDto {
    pub id: u64,
    pub title: Option<String>,
    pub artwork_url: Option<String>,
    pub track_count: Option<usize>,
    pub user: Option<RawUserDto>,
    #[serde(default)]
    pub tracks: Vec<RawTrackDto>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct PlaylistsResponse {
    #[serde(default)]
    pub collection: Vec<RawPlaylistDto>,
    pub next_href: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RelatedTracksResponse {
    #[serde(default)]
    collection: Vec<RawTrackDto>,
}

#[derive(Debug, Deserialize)]
struct ChartItemDto {
    track: Option<RawTrackDto>,
}

#[derive(Debug, Deserialize)]
struct ChartsResponse {
    #[serde(default)]
    collection: Vec<ChartItemDto>,
}

/// Rewrites SoundCloud artwork URLs to `-t200x200.jpg` so thumbnails stay tiny (~10 KB).
pub fn compact_artwork_url(url: Option<&str>) -> Option<String> {
    let raw = url?.trim();
    if raw.is_empty() {
        return None;
    }
    for size in [
        "-original.",
        "-t500x500.",
        "-crop.",
        "-large.",
        "-t300x300.",
    ] {
        if let Some(pos) = raw.find(size) {
            let mut out = String::with_capacity(raw.len() + 8);
            out.push_str(&raw[..pos]);
            out.push_str("-t200x200.");
            out.push_str(&raw[pos + size.len()..]);
            return Some(out);
        }
    }
    Some(raw.to_string())
}

pub(crate) fn map_raw_track(raw: RawTrackDto, force_liked: bool) -> Option<Track> {
    let title = normalize_nfc(raw.title.as_deref()?);
    if title.is_empty() {
        return None;
    }

    let publisher_artist = raw
        .publisher_metadata
        .as_ref()
        .and_then(|p| p.artist.as_deref())
        .map(normalize_nfc)
        .filter(|s| !s.is_empty());

    let uploader = raw
        .user
        .as_ref()
        .and_then(|u| u.username.as_deref())
        .map(normalize_nfc)
        .filter(|s| !s.is_empty());

    let artist = publisher_artist
        .or(uploader)
        .unwrap_or_else(|| "Unknown Artist".to_string());

    let artist_id = raw.user.as_ref().and_then(|u| u.id).or_else(|| {
        raw.user
            .as_ref()
            .and_then(|u| u.urn.as_deref())
            .and_then(|urn| urn.rsplit(':').next())
            .and_then(|s| s.parse::<u64>().ok())
    });
    let artist_urn = raw
        .user
        .as_ref()
        .and_then(|u| u.urn.clone())
        .or_else(|| artist_id.map(|id| format!("soundcloud:users:{id}")));
    let artist_avatar_url = compact_artwork_url(raw.user.as_ref().and_then(|u| u.avatar_url.as_deref()));

    let avatar = raw.user.as_ref().and_then(|u| u.avatar_url.as_deref());
    let artwork_url = compact_artwork_url(raw.artwork_url.as_deref().or(avatar));

    let duration_ms = raw
        .full_duration
        .filter(|&d| d > 0)
        .or(raw.duration)
        .unwrap_or(0);

    let is_go_plus = matches!(raw.policy.as_deref(), Some("SNIP"))
        || matches!(
            raw.monetization_model.as_deref(),
            Some("SUB_HIGH_TIER" | "SUB_MID_TIER")
        )
        || matches!(raw.access.as_deref(), Some("preview" | "blocked"));

    Some(Track {
        id: raw.id,
        urn: raw
            .urn
            .unwrap_or_else(|| format!("soundcloud:tracks:{}", raw.id)),
        title,
        artist,
        artist_id,
        artist_urn,
        artist_avatar_url,
        duration_ms,
        artwork_url,
        permalink_url: raw.permalink_url,
        track_authorization: raw.track_authorization,
        is_go_plus,
        liked: force_liked || raw.user_favorite,
    })
}

pub(crate) fn map_playlists_from_dtos(items: Vec<(RawPlaylistDto, bool)>) -> Vec<Playlist> {
    let mut seen = HashSet::new();
    let mut playlists = Vec::new();
    for (raw, is_album) in items {
        if !seen.insert(raw.id) {
            continue;
        }
        let creator_id = raw.user.as_ref().and_then(|u| u.id);
        let creator = raw
            .user
            .as_ref()
            .and_then(|u| u.username.as_deref())
            .map(normalize_nfc)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Unknown".to_string());
        let first_art = raw
            .tracks
            .first()
            .and_then(|t| t.artwork_url.as_deref())
            .or_else(|| raw.user.as_ref().and_then(|u| u.avatar_url.as_deref()));
        let artwork_url = compact_artwork_url(raw.artwork_url.as_deref().or(first_art));
        let track_count = raw.track_count.unwrap_or(raw.tracks.len());
        let tracks: Vec<Track> = raw
            .tracks
            .into_iter()
            .filter_map(|t| map_raw_track(t, false))
            .collect();

        let pl_title = raw
            .title
            .as_deref()
            .map(normalize_nfc)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Untitled Playlist".to_string());

        playlists.push(Playlist {
            id: raw.id,
            title: pl_title,
            creator,
            creator_id,
            is_album,
            artwork_url,
            track_count,
            tracks,
        });
    }
    playlists
}

impl SoundCloudClient {
    fn needs_hydration(track: &Track) -> bool {
        track.duration_ms == 0
            || (track.is_go_plus && track.duration_ms <= 30_500)
            || (29_500..=30_500).contains(&track.duration_ms)
    }

    fn apply_hydrated_track(target: &mut Track, hydrated: &Track) {
        if hydrated.duration_ms > target.duration_ms {
            target.duration_ms = hydrated.duration_ms;
        }
        if !hydrated.artist.is_empty() && hydrated.artist != "Unknown Artist" {
            target.artist = hydrated.artist.clone();
        }
        if target.artist_id.is_none() {
            target.artist_id = hydrated.artist_id;
            target.artist_urn = hydrated.artist_urn.clone();
        }
        if target.artwork_url.is_none() {
            target.artwork_url = hydrated.artwork_url.clone();
        }
        if target.permalink_url.is_none() {
            target.permalink_url = hydrated.permalink_url.clone();
        }
        if target.track_authorization.is_none() {
            target.track_authorization = hydrated.track_authorization.clone();
        }
        target.is_go_plus |= hydrated.is_go_plus;
    }

    /// Enriches unhydrated OAuth catalog entries (which often report a 30s preview duration
    /// without `full_duration` or `publisher_metadata`) via SoundCloud `api-v2/tracks?ids=`.
    pub(crate) async fn hydrate_stub_or_preview_tracks(&self, tracks: &mut [Track]) {
        let mut seen = HashSet::new();
        let ids: Vec<u64> = tracks
            .iter()
            .filter(|t| Self::needs_hydration(t) && seen.insert(t.id))
            .map(|t| t.id)
            .collect();
        if ids.is_empty() {
            return;
        }

        let mut hydrated_map: HashMap<u64, Track> = HashMap::with_capacity(ids.len());
        for chunk in ids.chunks(50) {
            let ids_csv = chunk
                .iter()
                .map(u64::to_string)
                .collect::<Vec<_>>()
                .join(",");
            let batch_url =
                format!("{SC_API_V2}/tracks?ids={ids_csv}&access=playable,preview,blocked");
            if let Ok(items) = self
                .api_request_json::<Vec<RawTrackDto>>(Method::GET, &batch_url)
                .await
            {
                for raw in items {
                    let id = raw.id;
                    if let Some(track) = map_raw_track(raw, false) {
                        hydrated_map.insert(id, track);
                    }
                }
            }
        }

        for t in tracks.iter_mut() {
            if let Some(h) = hydrated_map.get(&t.id) {
                Self::apply_hydrated_track(t, h);
            }
        }
    }

    pub async fn search_tracks(
        &self,
        query: &str,
        limit: usize,
        offset: usize,
    ) -> Result<(Vec<Track>, bool), String> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok((Vec::new(), false));
        }
        let encoded_q = urlencoding::encode(trimmed);
        let url = format!(
            "{SC_API_V2}/search/tracks?q={encoded_q}&limit={limit}&offset={offset}&access=playable,preview,blocked&linked_partitioning=1"
        );
        let resp: SearchTracksResponse = self.api_request_json(Method::GET, &url).await?;
        let has_more = resp.next_href.is_some();
        let tracks = resp
            .collection
            .into_iter()
            .filter_map(|raw| map_raw_track(raw, false))
            .collect();
        Ok((tracks, has_more))
    }

    pub async fn fetch_likes(
        &self,
        user_id: u64,
        next_href: Option<&str>,
    ) -> Result<(Vec<Track>, Option<String>), String> {
        if !self.has_direct_token().await && self.current_session_id().await.is_some() {
            let page = next_href
                .and_then(|h| h.strip_prefix("scnative_page:"))
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(0);
            let path = format!("/me/likes/tracks?limit=50&page={page}");
            let resp: PagedTrackPageResponse =
                self.scnative_request_json(Method::GET, &path, None).await?;
            let mut tracks: Vec<Track> = resp
                .collection
                .into_iter()
                .filter_map(|item| map_raw_track(item.into_raw(), true))
                .collect();
            self.hydrate_stub_or_preview_tracks(&mut tracks).await;
            let next = resp
                .has_more
                .then(|| format!("scnative_page:{}", resp.page + 1));
            return Ok((tracks, next));
        }

        let url = match next_href {
            Some(next) if !next.is_empty() => next.to_string(),
            _ => format!(
                "{SC_API_V2}/users/{user_id}/track_likes?limit=50&access=playable,preview,blocked&linked_partitioning=1"
            ),
        };
        let resp: TrackLikesResponse = self.api_request_json(Method::GET, &url).await?;
        let tracks = resp
            .collection
            .into_iter()
            .filter_map(|item| item.track.and_then(|t| map_raw_track(t, true)))
            .collect();
        Ok((tracks, resp.next_href))
    }

    pub async fn set_track_liked(
        &self,
        user_id: u64,
        track_id: u64,
        liked: bool,
    ) -> Result<(), String> {
        if self.has_direct_token().await {
            let url = format!("{SC_API_V2}/users/{user_id}/track_likes/{track_id}");
            let method = if liked { Method::PUT } else { Method::DELETE };
            return self.api_send_empty(method, &url).await;
        }
        if self.current_session_id().await.is_some() {
            let path = format!("/likes/tracks/soundcloud%3Atracks%3A{track_id}");
            let method = if liked { Method::POST } else { Method::DELETE };
            return self.scnative_send_empty(method, &path).await;
        }
        Err("Hãy kết nối SoundCloud để thích bài hát".to_string())
    }

    pub async fn fetch_playlists(&self, user_id: u64) -> Result<Vec<Playlist>, String> {
        if !self.has_direct_token().await && self.current_session_id().await.is_some() {
            let (own, liked) = tokio::join!(
                self.scnative_request_json::<PagedPlaylistPageResponse>(
                    Method::GET,
                    "/me/playlists?limit=50&page=0",
                    None,
                ),
                self.scnative_request_json::<PagedPlaylistPageResponse>(
                    Method::GET,
                    "/me/likes/playlists?limit=50&page=0",
                    None,
                ),
            );
            let mut items = Vec::new();
            if let Ok(r) = own {
                items.extend(r.collection.into_iter().map(|p| (p.into_raw(), false)));
            }
            if let Ok(r) = liked {
                items.extend(r.collection.into_iter().map(|p| (p.into_raw(), false)));
            }
            if !items.is_empty() {
                let mut pls = map_playlists_from_dtos(items);
                for pl in &mut pls {
                    if !pl.tracks.is_empty() && pl.tracks.len() <= 50 {
                        self.hydrate_stub_or_preview_tracks(&mut pl.tracks).await;
                    }
                }
                return Ok(pls);
            }
        }

        let url = format!(
            "{SC_API_V2}/users/{user_id}/playlists/liked_and_owned?limit=50&linked_partitioning=1"
        );
        let resp = match self
            .api_request_json::<PlaylistsResponse>(Method::GET, &url)
            .await
        {
            Ok(r) => r,
            Err(_) => {
                let fallback = format!(
                    "{SC_API_V2}/users/{user_id}/playlists_without_albums?limit=50&linked_partitioning=1"
                );
                self.api_request_json(Method::GET, &fallback).await?
            }
        };

        Ok(map_playlists_from_dtos(
            resp.collection.into_iter().map(|p| (p, false)).collect(),
        ))
    }

    /// Loads a playlist and batch-hydrates SoundCloud stub tracks (`/tracks?ids=...`)
    /// because api-v2 only includes full metadata for the first ~5 tracks.
    pub async fn fetch_playlist_tracks(&self, playlist_id: u64) -> Result<Vec<Track>, String> {
        let url = format!("{SC_API_V2}/playlists/{playlist_id}?representation=full&access=playable,preview,blocked");
        let raw: RawPlaylistDto = self.api_request_json(Method::GET, &url).await?;

        let ordered_ids: Vec<u64> = raw.tracks.iter().map(|t| t.id).collect();
        let mut by_id: HashMap<u64, Track> = HashMap::with_capacity(ordered_ids.len());
        let mut missing_ids = Vec::new();

        for entry in raw.tracks {
            let id = entry.id;
            if let Some(track) = map_raw_track(entry, false) {
                by_id.insert(id, track);
            } else {
                missing_ids.push(id);
            }
        }

        for chunk in missing_ids.chunks(50) {
            let ids_csv = chunk
                .iter()
                .map(u64::to_string)
                .collect::<Vec<_>>()
                .join(",");
            let batch_url = format!("{SC_API_V2}/tracks?ids={ids_csv}&access=playable,preview,blocked");
            if let Ok(hydrated) = self
                .api_request_json::<Vec<RawTrackDto>>(Method::GET, &batch_url)
                .await
            {
                for item in hydrated {
                    let id = item.id;
                    if let Some(track) = map_raw_track(item, false) {
                        by_id.insert(id, track);
                    }
                }
            }
        }

        let tracks = ordered_ids
            .into_iter()
            .filter_map(|id| by_id.remove(&id))
            .collect();
        Ok(tracks)
    }

    pub async fn search_playlists(
        &self,
        query: &str,
        limit: usize,
        offset: usize,
    ) -> Result<(Vec<Playlist>, bool), String> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok((Vec::new(), false));
        }
        let encoded_q = urlencoding::encode(trimmed);
        let url = format!(
            "{SC_API_V2}/search/playlists_without_albums?q={encoded_q}&limit={limit}&offset={offset}&linked_partitioning=1"
        );
        let resp: PlaylistsResponse = self.api_request_json(Method::GET, &url).await?;
        let has_more = resp.next_href.is_some();
        let playlists = map_playlists_from_dtos(
            resp.collection.into_iter().map(|p| (p, false)).collect(),
        );
        Ok((playlists, has_more))
    }

    pub async fn fetch_related_tracks(
        &self,
        track_id: u64,
        limit: usize,
    ) -> Result<Vec<Track>, String> {
        if track_id == 0 {
            return Ok(Vec::new());
        }
        let url = format!(
            "{SC_API_V2}/tracks/{track_id}/related?limit={limit}&access=playable,preview,blocked"
        );
        let resp: RelatedTracksResponse = self.api_request_json(Method::GET, &url).await?;
        Ok(resp
            .collection
            .into_iter()
            .filter_map(|raw| map_raw_track(raw, false))
            .collect())
    }

    pub async fn fetch_trending_charts(&self, limit: usize) -> Result<Vec<Track>, String> {
        let url = format!(
            "{SC_API_V2}/charts?kind=trending&genre=soundcloud%3Agenres%3Aall-music&limit={limit}&linked_partitioning=1"
        );
        let resp: ChartsResponse = self.api_request_json(Method::GET, &url).await?;
        Ok(resp
            .collection
            .into_iter()
            .filter_map(|item| item.track.and_then(|t| map_raw_track(t, false)))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_artwork_url_rewrites_large_variants_to_200px() {
        assert_eq!(
            compact_artwork_url(Some(
                "https://i1.sndcdn.com/artworks-0001-t500x500.jpg"
            ))
            .as_deref(),
            Some("https://i1.sndcdn.com/artworks-0001-t200x200.jpg")
        );
        assert_eq!(
            compact_artwork_url(Some("https://i1.sndcdn.com/avatars-0001-large.png")).as_deref(),
            Some("https://i1.sndcdn.com/avatars-0001-t200x200.png")
        );
        assert_eq!(compact_artwork_url(Some("")), None);
    }

    #[test]
    fn normalize_nfc_composes_vietnamese_diacritics() {
        let nfd = "  Gỡ choa\u{0301}ng ca\u{0301} đâ\u{0300}u - NGHE\u{0300}O THÌ  ";
        assert_eq!(normalize_nfc(nfd), "Gỡ choáng cá đầu - NGHÈO THÌ");
    }

    #[test]
    fn paged_oauth_dtos_deserialize_direct_and_wrapped_entries() {
        let tracks_json = r#"{
            "collection": [
                {"id": 1, "title": "Direct Track"},
                {"created_at": "2026-01-01", "track": {"id": 2, "title": "Wrapped Track"}}
            ],
            "page": 0,
            "has_more": true
        }"#;
        let parsed_tracks: PagedTrackPageResponse =
            serde_json::from_str(tracks_json).expect("paged tracks");
        assert_eq!(parsed_tracks.collection.len(), 2);
        let mut items = parsed_tracks.collection.into_iter();
        assert_eq!(items.next().unwrap().into_raw().id, 1);
        assert_eq!(items.next().unwrap().into_raw().id, 2);

        let pls_json = r#"{
            "collection": [
                {"id": 10, "title": "Direct Playlist"},
                {"created_at": "2026-01-01", "playlist": {"id": 20, "title": "Wrapped Playlist"}}
            ]
        }"#;
        let parsed_pls: PagedPlaylistPageResponse =
            serde_json::from_str(pls_json).expect("paged playlists");
        assert_eq!(parsed_pls.collection.len(), 2);
    }

    #[test]
    fn oauth_preview_and_blocked_access_flags_mark_track_as_go_plus() {
        let preview_dto: RawTrackDto = serde_json::from_str(
            r#"{"id": 91, "title": "Go+ Song", "duration": 30000, "access": "preview"}"#,
        )
        .expect("preview track");
        let blocked_dto: RawTrackDto = serde_json::from_str(
            r#"{"id": 92, "title": "Blocked Song", "duration": 30000, "access": "blocked"}"#,
        )
        .expect("blocked track");

        assert!(map_raw_track(preview_dto, false).unwrap().is_go_plus);
        assert!(map_raw_track(blocked_dto, false).unwrap().is_go_plus);
    }

    #[test]
    fn discover_playlist_related_and_trending_dtos_deserialize() {
        let pl_json = r#"{
            "collection": [{"id": 555, "title": "Chill Vibes", "track_count": 12, "user": {"id": 9, "username": "Curator"}, "tracks": []}],
            "next_href": "https://api-v2.soundcloud.com/next"
        }"#;
        let pl_resp: PlaylistsResponse = serde_json::from_str(pl_json).expect("playlists");
        assert!(pl_resp.next_href.is_some());
        let pls = map_playlists_from_dtos(pl_resp.collection.into_iter().map(|p| (p, false)).collect());
        assert_eq!(pls.len(), 1);
        assert_eq!(pls[0].track_count, 12);

        let rel_json = r#"{"collection": [{"id": 77, "title": "Related Song"}]}"#;
        let rel_resp: RelatedTracksResponse = serde_json::from_str(rel_json).expect("related");
        assert_eq!(rel_resp.collection.len(), 1);

        let chart_json = r#"{"collection": [{"score": 99.1, "track": {"id": 88, "title": "Trending Song"}}, {"score": 1.0, "track": null}]}"#;
        let chart_resp: ChartsResponse = serde_json::from_str(chart_json).expect("charts");
        let tracks: Vec<Track> = chart_resp.collection.into_iter().filter_map(|c| c.track.and_then(|t| map_raw_track(t, false))).collect();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].id, 88);
    }

    #[test]
    #[ignore = "Reads public SoundCloud discover endpoints anonymously and validates typed deserialization"]
    fn live_public_discover_endpoints_return_valid_typed_content() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let (playlists, pls_more, trending, related, users, hydrated_pl) = rt.block_on(async {
            let client = SoundCloudClient::new(None, None).expect("client");
            let (playlists, pls_more) = client.search_playlists("lofi chill", 5, 0).await.expect("playlists");
            assert!(!playlists.is_empty(), "search_playlists empty");
            for p in &playlists {
                assert!(p.id > 0 && !p.title.trim().is_empty() && p.track_count > 0, "invalid playlist {p:?}");
                if let Some(ref art) = p.artwork_url {
                    assert!(art.contains("sndcdn.com"), "unexpected playlist artwork host {art}");
                }
            }
            let hydrated_pl = client.fetch_playlist_tracks(playlists[0].id).await.expect("playlist hydration");
            assert!(!hydrated_pl.is_empty(), "hydrated playlist tracks empty");

            let trending = client.fetch_trending_charts(5).await.expect("trending");
            assert!(!trending.is_empty(), "fetch_trending_charts empty");
            for t in &trending {
                assert!(t.id > 0 && !t.title.trim().is_empty() && t.duration_ms > 0, "invalid trending track {}", t.id);
                if let Some(ref link) = t.permalink_url {
                    assert!(link.contains("soundcloud.com"), "unexpected permalink {link}");
                }
            }

            let related = client.fetch_related_tracks(trending[0].id, 5).await.expect("related");
            assert!(!related.is_empty(), "fetch_related_tracks empty");
            for t in &related {
                assert!(t.id > 0 && !t.title.trim().is_empty() && t.duration_ms > 0, "invalid related track {}", t.id);
            }

            let (users, _) = client.search_users("vietnam indie", 5, 0).await.expect("search_users");
            assert!(!users.is_empty(), "search_users empty");
            for u in &users {
                assert!(u.id > 0 && !u.username.trim().is_empty(), "invalid user {}", u.id);
            }

            (playlists, pls_more, trending, related, users, hydrated_pl)
        });
        println!(
            "LIVE_TYPED_DISCOVER playlists={} (more={}, first_id={}, first_hydrated={}) trending={} (first_id={}) related={} users={}",
            playlists.len(),
            pls_more,
            playlists[0].id,
            hydrated_pl.len(),
            trending.len(),
            trending[0].id,
            related.len(),
            users.len()
        );
    }
}
