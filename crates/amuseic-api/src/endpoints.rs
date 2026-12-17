mod audio_analysis;
mod browse;
mod catalog;
mod concerts;
mod library;
mod lyrics;
mod mapping;
mod search;
mod social;

#[cfg(test)]
mod tests;

pub use audio_analysis::{
    AudioAnalysisPayload, AudioBeats, AudioBpm, AudioFades, AudioKey, AudioLoudness,
    AutomaticCrossfadePlan, CrossfadeCurveHint, FadeWindowMs, LoudnessSection, MusicalKey,
    SectionMetric, VocalActivitySpan, VocalStrength, fetch_song_audio_analysis,
    parse_audio_analysis_response,
};
pub use browse::{
    fetch_artist_see_all_page, fetch_charts_page, fetch_curator, fetch_grouping_by_id,
    fetch_home_recommendations, fetch_home_recommendations_voice, fetch_home_upsell,
    fetch_multiroom_page, fetch_new_page, fetch_radio_page, fetch_recommendations_see_all_page,
    fetch_replay_page, fetch_room_page, fetch_station_detail, parse_recommendations_page,
};
pub use catalog::{
    create_continuous_station, fetch_album, fetch_artist, fetch_container_tracks,
    fetch_music_video, fetch_playlist, fetch_song_credits, fetch_song_songwriters,
    fetch_song_to_album_page, fetch_station_next_tracks, fetch_track_editorial_video,
};
pub use concerts::{fetch_artist_concerts_page, fetch_concert_detail_page, fetch_concerts_page};
pub use library::{
    add_to_library, add_to_playlist, create_playlist, delete_from_library,
    fetch_library_album_detail, fetch_library_album_detail_for_storefront, fetch_library_albums,
    fetch_library_albums_page, fetch_library_all_playlists, fetch_library_artist_detail,
    fetch_library_artists, fetch_library_collection_total, fetch_library_made_for_you,
    fetch_library_music_videos, fetch_library_playlist_detail,
    fetch_library_playlist_detail_for_storefront, fetch_library_playlist_fingerprints,
    fetch_library_playlist_folder, fetch_library_recently_added,
    fetch_library_recently_added_top_ids, fetch_library_search, fetch_library_song_tracks,
    fetch_library_songs, fetch_library_songs_page, fetch_library_songs_window,
    fetch_library_songs_window_for_storefront, fetch_playlist_suggested_songs_shelf,
    library_song_snapshot_total_matches, set_favorite, set_rating, warm_library_song_snapshot,
};
pub use lyrics::{
    LyricsSnippetPayload, SongLyricsPayload, fetch_lyrics_snippet, fetch_song_lyrics,
};
pub use mapping::{fetch_track_favorite_state, local_timezone_offset};
pub use search::{
    SearchSuggestionItem, fetch_search_landing, fetch_search_results,
    fetch_search_suggestion_items, fetch_search_suggestions, fetch_track_artists_and_relations,
    fetch_track_relations, parse_search_suggestion_items, resolve_artist_id_by_name,
};
pub use social::{
    fetch_resolved_social_badging_map, fetch_social_profile_editor_data, fetch_social_profile_page,
};
