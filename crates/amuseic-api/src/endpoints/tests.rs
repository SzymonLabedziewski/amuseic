use super::browse::fetch_grouping;
use super::catalog::parse_artist_response;
use super::lyrics::{extract_ttml_from_lyrics_response, parse_lyrics_snippet_response};
use super::search::{parse_search_results_page, parse_search_suggestions_response};
use super::*;

#[test]
fn parse_recommendations_maps_powerswoosh_reason_and_bg_color() {
    let raw = serde_json::json!({
        "data": [{ "id": "rec-1", "type": "personal-recommendation" }],
        "resources": {
            "personal-recommendation": {
                "rec-1": {
                    "id": "rec-1",
                    "type": "personal-recommendation",
                    "attributes": {
                        "title": { "stringForDisplay": "Top Picks for You" },
                        "display": {
                            "kind": "MusicNotesHeroShelf",
                            "decorations": ["explanation"]
                        }
                    },
                    "relationships": {
                        "contents": {
                            "data": [{
                                "id": "pl.u-1",
                                "type": "playlists",
                                "meta": {
                                    "reason": { "stringForDisplay": "Made for You" }
                                }
                            }]
                        }
                    }
                }
            },
            "playlists": {
                "pl.u-1": {
                    "id": "pl.u-1",
                    "type": "playlists",
                    "attributes": {
                        "name": "Heavy Rotation Mix",
                        "artistNames": "Denny Caknan, Bernadya",
                        "artwork": {
                            "url": "https://is1-ssl.mzstatic.com/image/thumb/x/{w}x{h}bb.{f}",
                            "bgColor": "f5a623"
                        }
                    }
                }
            }
        }
    });

    let page = parse_recommendations_page(&raw);
    assert_eq!(page.shelves.len(), 1);
    let s = &page.shelves[0];
    assert_eq!(s.kind, "powerswoosh");
    assert_eq!(s.title, "Top Picks for You");
    assert!(s.hide_chevron);
    assert_eq!(s.items[0].eyebrow, "Made for You");
    assert_eq!(s.items[0].subtitle, "Denny Caknan, Bernadya");
    assert_eq!(s.items[0].bg_color, "#f5a623");
    assert_eq!(s.items[0].aspect_ratio, "chin");
}

#[test]
fn parse_recommendations_prefers_motion_tall_and_primary_content_header() {
    let raw = serde_json::json!({
        "data": [
            { "id": "rec-1", "type": "personal-recommendation" },
            { "id": "rec-2", "type": "personal-recommendation" }
        ],
        "resources": {
            "personal-recommendation": {
                "rec-1": {
                    "id": "rec-1",
                    "type": "personal-recommendation",
                    "attributes": {
                        "title": { "stringForDisplay": "Top Picks for You" },
                        "display": { "kind": "MusicNotesHeroShelf", "decorations": ["explanation"] }
                    },
                    "relationships": {
                        "contents": {
                            "data": [{
                                "id": "pl.pm-heavy",
                                "type": "playlists",
                                "meta": { "reason": { "stringForDisplay": "Made for You" } }
                            }]
                        }
                    }
                },
                "rec-2": {
                    "id": "rec-2",
                    "type": "personal-recommendation",
                    "attributes": {
                        "title": { "stringForDisplay": "More from Daft Punk" },
                        "display": { "kind": "MusicCoverShelf", "decorations": [] }
                    },
                    "relationships": {
                        "primary-content": { "data": [{ "id": "5468295", "type": "artists" }] },
                        "contents": { "data": [{ "id": "1440857781", "type": "albums" }] }
                    }
                }
            },
            "playlists": {
                "pl.pm-heavy": {
                    "id": "pl.pm-heavy",
                    "type": "playlists",
                    "attributes": {
                        "name": "Heavy Rotation",
                        "playlistType": "personal-mix",
                        "artistNames": "Bridgit Mendler, J-Rocks",
                        "editorialVideo": {
                            "motionTallVideo3x4": {
                                "previewFrame": {
                                    "url": "https://is1-ssl.mzstatic.com/image/thumb/Video211/v4/x/{w}x{h}bb.{f}"
                                }
                            }
                        },
                        "artwork": { "url": "https://is1-ssl.mzstatic.com/image/thumb/x/{w}x{h}cc.{f}", "bgColor": "cb6900" }
                    }
                }
            },
            "artists": {
                "5468295": {
                    "id": "5468295",
                    "type": "artists",
                    "attributes": {
                        "name": "Daft Punk",
                        "artwork": { "url": "https://is1-ssl.mzstatic.com/image/thumb/a/{w}x{h}ac.{f}" }
                    }
                }
            },
            "albums": {
                "1440857781": {
                    "id": "1440857781",
                    "type": "albums",
                    "attributes": {
                        "name": "Random Access Memories",
                        "artistName": "Daft Punk",
                        "artwork": { "url": "https://is1-ssl.mzstatic.com/image/thumb/b/{w}x{h}bb.{f}" }
                    }
                }
            }
        }
    });

    let page = parse_recommendations_page(&raw);
    assert_eq!(page.shelves.len(), 2);
    assert_eq!(page.shelves[0].items[0].aspect_ratio, "tall");
    assert!(page.shelves[0].items[0].hide_title);
    assert!(
        page.shelves[0].items[0]
            .hero_artwork_url
            .contains("900x1200")
    );
    assert_eq!(page.shelves[1].header_eyebrow, "More From");
    assert_eq!(page.shelves[1].title, "Daft Punk");
    assert_eq!(page.shelves[1].header_artwork_kind, "artists");
    assert!(!page.shelves[1].hide_chevron);
}

#[test]
fn parse_recommendations_preserves_sht_crop_in_super_hero_tall() {
    let raw = serde_json::json!({
        "data": [{
            "id": "rec-sht",
            "type": "personal-recommendation"
        }],
        "resources": {
            "personal-recommendation": {
                "rec-sht": {
                    "id": "rec-sht",
                    "type": "personal-recommendation",
                    "attributes": {
                        "title": { "stringForDisplay": "Top Picks for You" },
                        "display": { "kind": "MusicNotesHeroShelf" }
                    },
                    "relationships": {
                        "contents": {
                            "data": [{ "id": "alb-1", "type": "albums" }]
                        }
                    }
                }
            },
            "albums": {
                "alb-1": {
                    "id": "alb-1",
                    "type": "albums",
                    "attributes": {
                        "name": "Test Album",
                        "artistName": "Test Artist",
                        "artwork": {
                            "url": "https://is1-ssl.mzstatic.com/image/thumb/Music20/v4/cover.jpg/{w}x{h}bb.{f}"
                        },
                        "editorialArtwork": {
                            "superHeroTall": {
                                "url": "https://is1-ssl.mzstatic.com/image/thumb/Music20/v4/cover.jpg/{w}x{h}SHT.AMTPPS01.{f}?l=en-GB"
                            }
                        }
                    }
                }
            }
        }
    });

    let page = parse_recommendations_page(&raw);
    assert_eq!(page.shelves[0].items[0].aspect_ratio, "tall");
    assert_eq!(
        page.shelves[0].items[0].hero_artwork_url,
        "https://is1-ssl.mzstatic.com/image/thumb/Music20/v4/cover.jpg/900x1200SHT.AMTPPS01.jpg?l=en-GB"
    );
}

#[test]
fn parses_amp_singular_search_results_and_top_results_suggestions() {
    let raw_search = serde_json::json!({
        "results": {
            "top": {
                "name": "Top Results",
                "data": [{ "id": "159260351", "type": "artists" }]
            },
            "song": {
                "name": "Songs",
                "data": [{ "id": "1001", "type": "songs" }]
            },
            "album": {
                "name": "Albums",
                "data": [{ "id": "2001", "type": "albums" }]
            }
        },
        "resources": {
            "artists": {
                "159260351": {
                    "id": "159260351",
                    "type": "artists",
                    "attributes": { "name": "Taylor Swift", "genreNames": ["Pop"] }
                }
            },
            "songs": {
                "1001": {
                    "id": "1001",
                    "type": "songs",
                    "attributes": {
                        "name": "Cruel Summer",
                        "artistName": "Taylor Swift",
                        "albumName": "Lover",
                        "durationInMillis": 178000
                    }
                }
            },
            "albums": {
                "2001": {
                    "id": "2001",
                    "type": "albums",
                    "attributes": { "name": "1989 (Taylor's Version)", "artistName": "Taylor Swift" }
                }
            }
        }
    });
    let page = parse_search_results_page(&raw_search, "taylor swift");
    assert_eq!(page.shelves.len(), 3);
    assert_eq!(page.shelves[0].id, "search-top");
    assert_eq!(page.shelves[0].items[0].title, "Taylor Swift");
    assert_eq!(page.shelves[1].id, "search-songs");
    assert_eq!(page.shelves[1].tracks[0].title, "Cruel Summer");
    assert_eq!(page.shelves[2].id, "search-albums");
    assert_eq!(page.shelves[2].items[0].title, "1989 (Taylor's Version)");

    let raw_sug = serde_json::json!({
        "results": {
            "suggestions": [
                { "kind": "terms", "displayTerm": "taylor swift", "searchTerm": "taylor swift" },
                { "kind": "topResults", "content": { "id": "159260351", "type": "artists" } }
            ]
        },
        "resources": {
            "artists": {
                "159260351": {
                    "id": "159260351",
                    "type": "artists",
                    "attributes": { "name": "Taylor Swift" }
                }
            }
        }
    });
    let sugs = parse_search_suggestions_response(&raw_sug);
    assert_eq!(sugs, vec!["taylor swift"]);

    let raw_sug2 = serde_json::json!({
        "results": {
            "suggestions": [
                { "kind": "terms", "displayTerm": "taylor", "searchTerm": "taylor" },
                { "kind": "topResults", "content": { "id": "159260351", "type": "artists" } }
            ]
        },
        "resources": {
            "artists": {
                "159260351": {
                    "id": "159260351",
                    "type": "artists",
                    "attributes": { "name": "Taylor Swift" }
                }
            }
        }
    });
    let sugs2 = parse_search_suggestions_response(&raw_sug2);
    assert_eq!(sugs2, vec!["taylor", "Taylor Swift"]);
}

#[test]
fn extracts_ttml_and_parses_lyrics_snippet() {
    let raw_lyr = serde_json::json!({
        "data": [{
            "id": "123",
            "type": "syllable-lyrics",
            "attributes": { "ttml": "<tt><body><div><p begin=\"1.0\" end=\"2.0\">Hi</p></div></body></tt>" }
        }]
    });
    assert!(
        extract_ttml_from_lyrics_response(&raw_lyr, "en-gb")
            .unwrap()
            .contains("Hi")
    );

    let raw_loc = serde_json::json!({
        "data": [{
            "id": "123",
            "type": "syllable-lyrics",
            "attributes": {
                "ttml": "<tt><body><div><p begin=\"1.0\" end=\"2.0\">Hola</p></div></body></tt>",
                "ttmlLocalizations": {
                    "en": "<tt><head><metadata><iTunesMetadata><translations><translation xml:lang=\"en\"><text for=\"L1\">Hello</text></translation></translations></iTunesMetadata></metadata></head><body><div><p begin=\"1.0\" end=\"2.0\" itunes:key=\"L1\">Hola</p></div></body></tt>"
                }
            }
        }]
    });
    assert!(
        extract_ttml_from_lyrics_response(&raw_loc, "en-gb")
            .unwrap()
            .contains("<translations")
    );

    let raw_snip = serde_json::json!({
        "data": [{
            "id": "123",
            "type": "songs",
            "attributes": {
                "name": "Cruel Summer",
                "artistName": "Taylor Swift",
                "albumName": "Lover",
                "url": "https://music.apple.com/us/lyrics/123?ts=1000&te=5000",
                "artwork": { "url": "https://is1-ssl.mzstatic.com/image/thumb/x/{w}x{h}bb.{f}" }
            }
        }],
        "meta": {
            "snippet": {
                "lines": ["Fever dream high in the quiet of the night"]
            }
        }
    });
    let snip = parse_lyrics_snippet_response(&raw_snip, "123", 1000, 5000);
    assert_eq!(snip.song_name, "Cruel Summer");
    assert_eq!(snip.snippet_lines.len(), 1);
}

#[tokio::test]
async fn lyrics_snippet_sends_platform_web_and_parses_results_shape() {
    let pke_body = serde_json::json!({
        "results": {
            "text": "Fever dream high\nQuiet of the night",
            "album": {
                "attributes": {
                    "name": "Lover",
                    "artistName": "Taylor Swift",
                    "url": "https://music.apple.com/us/album/lover/1468058165",
                    "artwork": {
                        "url": "https://is1-ssl.mzstatic.com/image/thumb/x/{w}x{h}bb.{f}"
                    }
                }
            }
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let captured_path = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let cap = captured_path.clone();
    let body_bytes = serde_json::to_vec(&pke_body).unwrap();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        if let Ok((mut sock, _)) = listener.accept().await {
            let mut buf = [0u8; 4096];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            if let Some(first_line) = req.lines().next() {
                *cap.lock().unwrap() = first_line.to_owned();
            }
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body_bytes.len()
            );
            let _ = sock.write_all(resp.as_bytes()).await;
            let _ = sock.write_all(&body_bytes).await;
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    let snip = fetch_lyrics_snippet(&client, "us", "en-us", "123", 1000, 5000, "tok")
        .await
        .unwrap();

    let req_line = captured_path.lock().unwrap().clone();
    assert!(
        req_line.contains("platform=web"),
        "expected platform=web in request line: {req_line}"
    );
    assert_eq!(
        snip.snippet_lines,
        vec!["Fever dream high", "Quiet of the night"]
    );
    assert!(
        snip.artwork_url.contains("600x600"),
        "expected artwork_url from results.album.attributes.artwork, got {:?}",
        snip.artwork_url
    );
    assert!(
        snip.share_url
            .contains("https://music.apple.com/us/album/lover/1468058165")
            && snip.share_url.contains("i=123"),
        "expected share_url from results.album.attributes.url with i=123, got {:?}",
        snip.share_url
    );
}

#[tokio::test]
async fn library_detail_user_state_hydration_uses_active_storefront() {
    let lib_album_body = serde_json::json!({
        "data": [{
            "id": "l.1",
            "type": "library-albums",
            "attributes": { "name": "Test Album", "artistName": "Test Artist" },
            "relationships": {
                "catalog": { "data": [{ "id": "1440857781", "type": "albums" }] },
                "tracks": { "data": [{ "id": "i.1", "type": "library-songs" }] }
            }
        }],
        "resources": {
            "library-songs": {
                "i.1": {
                    "id": "i.1",
                    "type": "library-songs",
                    "attributes": { "name": "Track 1", "artistName": "Test Artist", "playParams": { "id": "i.1", "catalogId": "1001", "kind": "song" } }
                }
            },
            "albums": {
                "1440857781": {
                    "id": "1440857781",
                    "type": "albums",
                    "attributes": { "name": "Test Album", "artistName": "Test Artist" }
                }
            }
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let paths = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let paths_c = paths.clone();
    let lib_bytes = serde_json::to_vec(&lib_album_body).unwrap();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let paths_c = paths_c.clone();
            let lib_bytes = lib_bytes.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("").to_owned();
                paths_c.lock().unwrap().push(first.clone());
                let body_bytes = if first.contains("/v1/me/library/albums/") {
                    lib_bytes
                } else {
                    b"{}".to_vec()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body_bytes.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.write_all(&body_bytes).await;
            });
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    client.set_user_token(Some("user-tok".into())).await;
    let _ = fetch_container_tracks(&client, "gb", "en-gb", "library-albums", "l.1")
        .await
        .unwrap();

    let captured = paths.lock().unwrap().clone();
    assert!(
        captured.iter().any(|p| p.contains("/v1/catalog/gb?")),
        "expected /v1/catalog/gb? user-state hydration, got {captured:?}"
    );
}

#[tokio::test]
async fn library_album_detail_falls_back_to_track_artist_and_artwork() {
    let track_art = "https://store-033.blobstore.apple.com/sq-mq-us-033-000002/e5/image?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Signature=deadbeef";
    let body = serde_json::json!({
        "data": [{ "id": "l.RTexEG7", "type": "library-albums" }],
        "resources": {
            "library-albums": {
                "l.RTexEG7": {
                    "id": "l.RTexEG7",
                    "type": "library-albums",
                    "attributes": { "name": "Eusa Kills" },
                    "relationships": {
                        "tracks": { "data": [{ "id": "i.1", "type": "library-songs" }] }
                    }
                }
            },
            "library-songs": {
                "i.1": {
                    "id": "i.1",
                    "type": "library-songs",
                    "attributes": {
                        "name": "Now I Fall",
                        "artistName": "The Dead C",
                        "trackNumber": 5,
                        "discNumber": 1,
                        "durationInMillis": 220160,
                        "artwork": { "url": track_art }
                    },
                    "relationships": {
                        "artists": { "data": [{ "id": "r.deadc", "type": "library-artists" }] }
                    }
                }
            },
            "library-artists": {
                "r.deadc": {
                    "id": "r.deadc",
                    "type": "library-artists",
                    "attributes": { "name": "The Dead C" }
                }
            }
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let body_bytes = serde_json::to_vec(&body).unwrap();
    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let body_bytes = body_bytes.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let _ = sock.read(&mut buf).await;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body_bytes.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.write_all(&body_bytes).await;
            });
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    let page = fetch_library_album_detail_for_storefront(&client, "gb", "en-gb", "l.RTexEG7")
        .await
        .unwrap();
    assert_eq!(page.title, "Eusa Kills");
    assert_eq!(page.subtitle, "The Dead C");
    assert_eq!(page.artist_id, "r.deadc");
    assert_eq!(page.artists.len(), 1);
    assert_eq!(page.artists[0].name, "The Dead C");
    assert_eq!(page.artwork_url, track_art);
}

/// Serves `second` for any request whose line contains `offset=1` and `first` otherwise.
async fn serve_album_track_pages(
    first: serde_json::Value,
    second: serde_json::Value,
) -> crate::client::AmpClient {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let first = serde_json::to_vec(&first).unwrap();
    let second = serde_json::to_vec(&second).unwrap();
    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let first = first.clone();
            let second = second.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let body = if req.contains("offset=1") {
                    second
                } else {
                    first
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.write_all(&body).await;
            });
        }
    });
    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    client
}

#[tokio::test]
async fn fetch_album_follows_track_pagination_cursor() {
    let first = serde_json::json!({
        "data": [{ "id": "1", "type": "albums" }],
        "resources": {
            "albums": {
                "1": {
                    "id": "1",
                    "type": "albums",
                    "attributes": { "name": "Long Album", "artistName": "Artist" },
                    "relationships": {
                        "tracks": {
                            "data": [{ "id": "t1", "type": "songs" }],
                            "next": "/v1/catalog/us/albums/alb-1/tracks?offset=1"
                        }
                    }
                }
            },
            "songs": {
                "t1": {
                    "id": "t1",
                    "type": "songs",
                    "attributes": { "name": "Track 1", "artistName": "Artist", "trackNumber": 1, "discNumber": 1 }
                }
            }
        }
    });
    let second = serde_json::json!({
        "data": [{ "id": "t2", "type": "songs" }],
        "resources": {
            "songs": {
                "t2": {
                    "id": "t2",
                    "type": "songs",
                    "attributes": { "name": "Track 2", "artistName": "Artist", "trackNumber": 2, "discNumber": 1 }
                }
            }
        }
    });
    let client = serve_album_track_pages(first, second).await;
    let page = fetch_album(&client, "us", "en-us", "alb-1").await.unwrap();
    let ids: Vec<&str> = page.tracks.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, ["t1", "t2"]);
    assert_eq!(page.tracks[1].album_id, "alb-1");
    assert_eq!(page.tracks[1].artist_id, "");
}

#[tokio::test]
async fn library_album_detail_follows_track_pagination_cursor() {
    let first = serde_json::json!({
        "data": [{ "id": "l.1", "type": "library-albums" }],
        "resources": {
            "library-albums": {
                "l.1": {
                    "id": "l.1",
                    "type": "library-albums",
                    "attributes": { "name": "Long Album", "artistName": "Artist" },
                    "relationships": {
                        "tracks": {
                            "data": [{ "id": "i.1", "type": "library-songs" }],
                            "next": "/v1/me/library/albums/l.1/tracks?offset=1"
                        }
                    }
                }
            },
            "library-songs": {
                "i.1": {
                    "id": "i.1",
                    "type": "library-songs",
                    "attributes": { "name": "Track 1", "artistName": "Artist", "trackNumber": 1, "discNumber": 1 }
                }
            }
        }
    });
    let second = serde_json::json!({
        "data": [{ "id": "i.2", "type": "library-songs" }],
        "resources": {
            "library-songs": {
                "i.2": {
                    "id": "i.2",
                    "type": "library-songs",
                    "attributes": { "name": "Track 2", "artistName": "Artist", "trackNumber": 2, "discNumber": 1 }
                }
            }
        }
    });
    let client = serve_album_track_pages(first, second).await;
    let page = fetch_library_album_detail_for_storefront(&client, "us", "en-us", "l.1")
        .await
        .unwrap();
    let ids: Vec<&str> = page.tracks.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, ["i.1", "i.2"]);
    assert_eq!(page.tracks[1].album_id, "l.1");
}

#[tokio::test]
async fn fetch_album_hydrates_all_requested_views_and_params() {
    let album_body = serde_json::json!({
        "data": [{ "id": "alb-1", "type": "albums" }],
        "resources": {
            "albums": {
                "alb-1": {
                    "id": "alb-1",
                    "type": "albums",
                    "attributes": { "name": "Album 1", "artistName": "Artist 1" },
                    "views": {
                        "more-by-artist": { "data": [{ "id": "alb-2", "type": "albums" }] },
                        "related-videos": { "data": [{ "id": "mv-1", "type": "music-videos" }] },
                        "audio-extras": { "data": [{ "id": "alb-3", "type": "albums" }] },
                        "video-extras": { "data": [{ "id": "mv-2", "type": "music-videos" }] }
                    }
                },
                "alb-2": { "id": "alb-2", "type": "albums", "attributes": { "name": "More Album", "artistName": "Artist 1" } },
                "alb-3": { "id": "alb-3", "type": "albums", "attributes": { "name": "Audio Extra", "artistName": "Artist 1" } }
            },
            "music-videos": {
                "mv-1": { "id": "mv-1", "type": "music-videos", "attributes": { "name": "Related Video", "artistName": "Artist 1" } },
                "mv-2": { "id": "mv-2", "type": "music-videos", "attributes": { "name": "Video Extra", "artistName": "Artist 1" } }
            }
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let req_line = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let req_c = req_line.clone();
    let body_bytes = serde_json::to_vec(&album_body).unwrap();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        if let Ok((mut sock, _)) = listener.accept().await {
            let mut buf = [0u8; 4096];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            *req_c.lock().unwrap() = req.lines().next().unwrap_or("").to_owned();
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body_bytes.len()
            );
            let _ = sock.write_all(resp.as_bytes()).await;
            let _ = sock.write_all(&body_bytes).await;
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    let page = fetch_album(&client, "us", "en-us", "alb-1").await.unwrap();

    let shelf_ids: Vec<&str> = page.shelves.iter().map(|s| s.id.as_str()).collect();
    for expected in [
        "album-more-by-artist",
        "album-related-videos",
        "album-audio-extras",
        "album-video-extras",
    ] {
        assert!(
            shelf_ids.contains(&expected),
            "missing shelf {expected}, got {shelf_ids:?}"
        );
    }
    let line = req_line.lock().unwrap().clone();
    assert!(
        line.contains("include%5Bmusic-videos%5D=artists"),
        "missing include[music-videos]: {line}"
    );
    assert!(
        line.contains("fields%5Bartists%5D=name%2Curl"),
        "missing fields[artists]: {line}"
    );
    assert!(
        line.contains("fields%5Brecord-labels%5D=name%2Curl"),
        "missing fields[record-labels]: {line}"
    );
}

#[tokio::test]
async fn fetch_library_search_hydrates_library_music_videos() {
    let search_body = serde_json::json!({
        "results": {
            "library-music-videos": {
                "data": [{ "id": "i.mv1", "type": "library-music-videos" }]
            }
        },
        "resources": {
            "library-music-videos": {
                "i.mv1": {
                    "id": "i.mv1",
                    "type": "library-music-videos",
                    "attributes": { "name": "My Library MV", "artistName": "Artist 1" }
                }
            }
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let body_bytes = serde_json::to_vec(&search_body).unwrap();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let body_bytes = body_bytes.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("");
                let body = if first.contains("/v1/me/library/search") {
                    body_bytes
                } else {
                    b"{}".to_vec()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.write_all(&body).await;
            });
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    client.set_user_token(Some("user-tok".into())).await;
    let page = fetch_library_search(&client, "en-us", "mv").await.unwrap();

    assert!(
        page.shelves
            .iter()
            .any(|s| s.id == "library-search-library-music-videos" && s.items.len() == 1),
        "expected library-search-library-music-videos shelf, got {:?}",
        page.shelves.iter().map(|s| &s.id).collect::<Vec<_>>()
    );
}

#[tokio::test]
async fn fetch_library_search_filters_songs_by_all_query_tokens() {
    let search_body = serde_json::json!({ "results": {} });
    let songs_body = serde_json::json!({
        "data": [
            { "id": "i.1", "type": "library-songs" },
            { "id": "i.2", "type": "library-songs" },
            { "id": "i.3", "type": "library-songs" }
        ],
        "resources": {
            "library-songs": {
                "i.1": {
                    "id": "i.1",
                    "type": "library-songs",
                    "attributes": { "name": "Something in the Way", "artistName": "Nirvana", "albumName": "Nevermind" }
                },
                "i.2": {
                    "id": "i.2",
                    "type": "library-songs",
                    "attributes": { "name": "Smells Like Teen Spirit", "artistName": "Nirvana", "albumName": "Nevermind" }
                },
                "i.3": {
                    "id": "i.3",
                    "type": "library-songs",
                    "attributes": { "name": "Yellow", "artistName": "Coldplay", "albumName": "Parachutes" }
                }
            }
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let search_bytes = serde_json::to_vec(&search_body).unwrap();
    let songs_bytes = serde_json::to_vec(&songs_body).unwrap();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let search_bytes = search_bytes.clone();
            let songs_bytes = songs_bytes.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("");
                let body = if first.contains("/v1/me/library/search") {
                    search_bytes
                } else {
                    songs_bytes
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.write_all(&body).await;
            });
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    let page = fetch_library_search(&client, "en-us", "  SoMeThInG   NIRVANA ")
        .await
        .unwrap();

    let shelf = page
        .shelves
        .iter()
        .find(|s| s.id == "library-search-songs")
        .expect("expected library-search-songs shelf");
    assert_eq!(shelf.kind, "song_grid");
    let titles: Vec<&str> = shelf.tracks.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(titles, vec!["Something in the Way"]);
    assert_eq!(shelf.tracks[0].id, "i.1");
    assert_eq!(shelf.tracks[0].artist_name, "Nirvana");
}

#[tokio::test]
async fn fetch_library_search_requires_all_words_and_ranks_closest_first() {
    let search_body = serde_json::json!({ "results": {} });
    let songs_body = serde_json::json!({
        "data": [
            { "id": "i.1", "type": "library-songs" },
            { "id": "i.2", "type": "library-songs" },
            { "id": "i.3", "type": "library-songs" },
            { "id": "i.4", "type": "library-songs" }
        ],
        "resources": {
            "library-songs": {
                "i.1": {
                    "id": "i.1",
                    "type": "library-songs",
                    "attributes": { "name": "Something in the Way", "artistName": "Nirvana", "albumName": "Nevermind" }
                },
                "i.2": {
                    "id": "i.2",
                    "type": "library-songs",
                    "attributes": { "name": "Something About You", "artistName": "Other Artist", "albumName": "Other Album" }
                },
                "i.3": {
                    "id": "i.3",
                    "type": "library-songs",
                    "attributes": { "name": "Nevermind", "artistName": "Other Artist", "albumName": "Other Album" }
                },
                "i.4": {
                    "id": "i.4",
                    "type": "library-songs",
                    "attributes": { "name": "Some", "artistName": "Thing Band", "albumName": "Nevermind" }
                }
            }
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let search_bytes = serde_json::to_vec(&search_body).unwrap();
    let songs_bytes = serde_json::to_vec(&songs_body).unwrap();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let search_bytes = search_bytes.clone();
            let songs_bytes = songs_bytes.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("");
                let body = if first.contains("/v1/me/library/search") {
                    search_bytes
                } else {
                    songs_bytes
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.write_all(&body).await;
            });
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    let page = fetch_library_search(&client, "en-us", "something nevermind")
        .await
        .unwrap();

    let shelf = page
        .shelves
        .iter()
        .find(|s| s.id == "library-search-songs")
        .expect("expected library-search-songs shelf");
    let titles: Vec<&str> = shelf.tracks.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(titles, vec!["Something in the Way", "Some"]);
}

#[tokio::test]
async fn fetch_library_search_blank_query_matches_no_songs() {
    let search_body = serde_json::json!({ "results": {} });
    let songs_body = serde_json::json!({
        "data": [{ "id": "i.1", "type": "library-songs" }],
        "resources": {
            "library-songs": {
                "i.1": {
                    "id": "i.1",
                    "type": "library-songs",
                    "attributes": { "name": "Something in the Way", "artistName": "Nirvana", "albumName": "Nevermind" }
                }
            }
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let search_bytes = serde_json::to_vec(&search_body).unwrap();
    let songs_bytes = serde_json::to_vec(&songs_body).unwrap();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let search_bytes = search_bytes.clone();
            let songs_bytes = songs_bytes.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("");
                let body = if first.contains("/v1/me/library/search") {
                    search_bytes
                } else {
                    songs_bytes
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.write_all(&body).await;
            });
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    let page = fetch_library_search(&client, "en-us", "   ").await.unwrap();

    assert!(
        !page.shelves.iter().any(|s| s.id == "library-search-songs"),
        "blank query must not match the whole library, got {:?}",
        page.shelves.iter().map(|s| &s.id).collect::<Vec<_>>()
    );
}

#[tokio::test]
async fn fetch_library_songs_follows_next_past_one_thousand_tracks() {
    const TOTAL: usize = 1200;
    const PAGE: usize = 100;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("");
                let offset = first
                    .split("offset=")
                    .nth(1)
                    .and_then(|s| s.split('&').next())
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(0);
                let end = (offset + PAGE).min(TOTAL);
                let mut data = Vec::new();
                let mut resources = serde_json::Map::new();
                for i in offset..end {
                    let id = format!("i.{i}");
                    data.push(serde_json::json!({ "id": id, "type": "library-songs" }));
                    resources.insert(
                        id.clone(),
                        serde_json::json!({
                            "id": id,
                            "type": "library-songs",
                            "attributes": { "name": format!("Track {i}"), "artistName": "Artist", "albumName": "Album" }
                        }),
                    );
                }
                let mut body = serde_json::json!({
                    "data": data,
                    "resources": { "library-songs": resources }
                });
                if end < TOTAL {
                    body["next"] = serde_json::json!(format!(
                        "/v1/me/library/songs?offset={end}&limit={PAGE}"
                    ));
                }
                let body_bytes = serde_json::to_vec(&body).unwrap();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body_bytes.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.write_all(&body_bytes).await;
            });
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    let page = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        fetch_library_songs(&client, "en-us", None),
    )
    .await
    .expect("fetch_library_songs timed out")
    .unwrap();

    assert_eq!(page.tracks.len(), TOTAL);
    assert_eq!(page.tracks[0].title, "Track 0");
    assert_eq!(page.tracks[TOTAL - 1].title, format!("Track {}", TOTAL - 1));
}

/// Apple's `next` cursor omits `limit`, and the server then falls back to 25
/// per page; following it verbatim turns a 4k-song library into 160 requests.
#[tokio::test]
async fn fetch_library_songs_requests_full_pages_when_cursor_omits_limit() {
    const TOTAL: usize = 250;
    const PAGE: usize = 100;
    const DEFAULT_PAGE: usize = 25;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let requests = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));

    let seen = requests.clone();
    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let seen = seen.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("").to_owned();
                seen.lock().unwrap().push(first.clone());
                let offset = first
                    .split("offset=")
                    .nth(1)
                    .and_then(|s| s.split('&').next())
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(0);
                let limit = if first.contains("limit=100") {
                    PAGE
                } else {
                    DEFAULT_PAGE
                };
                let end = (offset + limit).min(TOTAL);
                let mut data = Vec::new();
                let mut resources = serde_json::Map::new();
                for i in offset..end {
                    let id = format!("i.{i}");
                    data.push(serde_json::json!({ "id": id, "type": "library-songs" }));
                    resources.insert(
                        id.clone(),
                        serde_json::json!({
                            "id": id,
                            "type": "library-songs",
                            "attributes": { "name": format!("Track {i}"), "artistName": "Artist", "albumName": "Album" }
                        }),
                    );
                }
                let mut body = serde_json::json!({
                    "data": data,
                    "resources": { "library-songs": resources }
                });
                if end < TOTAL {
                    body["next"] =
                        serde_json::json!(format!("/v1/me/library/songs?l=en-us&offset={end}"));
                }
                let body_bytes = serde_json::to_vec(&body).unwrap();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body_bytes.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.write_all(&body_bytes).await;
            });
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    let page = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        fetch_library_songs(&client, "en-us", None),
    )
    .await
    .expect("fetch_library_songs timed out")
    .unwrap();

    assert_eq!(page.tracks.len(), TOTAL);
    let requests = requests.lock().unwrap();
    assert!(
        requests.len() >= TOTAL.div_ceil(PAGE) && requests.len() <= TOTAL.div_ceil(PAGE) + 7,
        "each page must be fetched at the full limit, got {:?}",
        *requests
    );
    for req in requests.iter() {
        assert!(
            req.contains("limit=100"),
            "page request dropped the limit: {req}"
        );
    }
}

/// The artists `next` cursor drops `limit`, `include` and `sort` like the songs
/// one; following it capped a 3k-artist library at 350 artists without artwork.
#[tokio::test]
async fn fetch_library_artists_fetches_every_page_with_the_original_query() {
    const TOTAL: usize = 1250;
    const DEFAULT_PAGE: usize = 25;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let requests = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));

    let seen = requests.clone();
    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let seen = seen.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("").to_owned();
                seen.lock().unwrap().push(first.clone());
                let offset = first
                    .split("offset=")
                    .nth(1)
                    .and_then(|s| s.split(['&', ' ']).next())
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(0);
                let limit = if first.contains("limit=100") {
                    100
                } else {
                    DEFAULT_PAGE
                };
                let end = (offset + limit).min(TOTAL);
                let mut data = Vec::new();
                let mut resources = serde_json::Map::new();
                for i in offset..end {
                    let id = format!("r.{i}");
                    data.push(serde_json::json!({ "id": id, "type": "library-artists" }));
                    resources.insert(
                        id.clone(),
                        serde_json::json!({
                            "id": id,
                            "type": "library-artists",
                            "attributes": { "name": format!("Artist {i}") }
                        }),
                    );
                }
                let mut body = serde_json::json!({
                    "data": data,
                    "resources": { "library-artists": resources },
                    "meta": { "total": TOTAL }
                });
                if end < TOTAL {
                    body["next"] =
                        serde_json::json!(format!("/v1/me/library/artists?l=en-us&offset={end}"));
                }
                let body_bytes = serde_json::to_vec(&body).unwrap();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body_bytes.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.write_all(&body_bytes).await;
            });
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    let page = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        fetch_library_artists(&client, "en-us", Some("name")),
    )
    .await
    .expect("fetch_library_artists timed out")
    .unwrap();

    assert_eq!(page.shelves[0].items.len(), TOTAL);
    assert_eq!(
        page.shelves[0].items[TOTAL - 1].title,
        format!("Artist {}", TOTAL - 1)
    );
    for req in requests.lock().unwrap().iter() {
        for kept in ["limit=100", "include=catalog", "sort=name"] {
            assert!(req.contains(kept), "page request dropped {kept}: {req}");
        }
    }
}

#[tokio::test]
async fn fetch_library_albums_fails_when_a_page_fails() {
    const TOTAL: usize = 250;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("");
                let offset = first
                    .split("offset=")
                    .nth(1)
                    .and_then(|s| s.split(['&', ' ']).next())
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(0);
                if offset > 0 {
                    let not_found =
                        "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                    let _ = sock.write_all(not_found.as_bytes()).await;
                    return;
                }
                let mut data = Vec::new();
                let mut resources = serde_json::Map::new();
                for i in 0..100 {
                    let id = format!("r.{i}");
                    data.push(serde_json::json!({ "id": id, "type": "library-albums" }));
                    resources.insert(
                        id.clone(),
                        serde_json::json!({
                            "id": id,
                            "type": "library-albums",
                            "attributes": { "name": format!("Album {i}") }
                        }),
                    );
                }
                let body = serde_json::json!({
                    "data": data,
                    "resources": { "library-albums": resources },
                    "meta": { "total": TOTAL },
                    "next": "/v1/me/library/albums?l=en-us&offset=100"
                });
                let body_bytes = serde_json::to_vec(&body).unwrap();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body_bytes.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.write_all(&body_bytes).await;
            });
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    let result = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        fetch_library_albums(&client, "en-us", None),
    )
    .await
    .expect("fetch_library_albums timed out");
    assert!(result.is_err(), "a failed page must fail the list");
}

#[tokio::test]
async fn fetch_library_songs_propagates_next_page_failure() {
    let first_page = serde_json::json!({
        "data": [{ "id": "i.0", "type": "library-songs" }],
        "resources": {
            "library-songs": {
                "i.0": {
                    "id": "i.0",
                    "type": "library-songs",
                    "attributes": { "name": "Track 0", "artistName": "Artist", "albumName": "Album" }
                }
            }
        },
        "next": "/v1/me/library/songs?offset=1&limit=100"
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let first_bytes = serde_json::to_vec(&first_page).unwrap();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let first_bytes = first_bytes.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("");
                let offset = first
                    .split("offset=")
                    .nth(1)
                    .and_then(|s| s.split('&').next())
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(0);
                if offset == 0 {
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        first_bytes.len()
                    );
                    let _ = sock.write_all(resp.as_bytes()).await;
                    let _ = sock.write_all(&first_bytes).await;
                } else {
                    let _ = sock
                        .write_all(b"HTTP/1.1 500 Internal Server Error\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}")
                        .await;
                }
            });
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    let result = tokio::time::timeout(
        std::time::Duration::from_secs(15),
        fetch_library_songs(&client, "en-us", None),
    )
    .await
    .expect("fetch_library_songs timed out");

    assert!(
        result.is_err(),
        "expected next-page failure to propagate, got {:?}",
        result.map(|p| p.tracks.len())
    );
}

#[tokio::test]
async fn fetch_library_songs_window_requests_its_offset_and_rates_only_that_window() {
    use std::sync::Arc;
    use std::sync::Mutex;

    const WINDOW: usize = 100;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let songs_requests = Arc::new(Mutex::new(Vec::<String>::new()));
    let seen = songs_requests.clone();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let seen = seen.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("").to_owned();
                let body = if first.contains("/v1/me/library/songs?") {
                    seen.lock().unwrap().push(first.clone());
                    let offset = first
                        .split("offset=")
                        .nth(1)
                        .and_then(|s| s.split('&').next())
                        .and_then(|s| s.parse::<usize>().ok())
                        .unwrap_or(0);
                    let mut data = Vec::new();
                    let mut resources = serde_json::Map::new();
                    for k in 0..WINDOW {
                        let num = offset + k;
                        let id = format!("i.{num}");
                        data.push(serde_json::json!({ "id": id, "type": "library-songs" }));
                        resources.insert(
                            id.clone(),
                            serde_json::json!({
                                "id": id,
                                "type": "library-songs",
                                "attributes": {
                                    "name": format!("Track {num}"),
                                    "artistName": "Artist",
                                    "albumName": "Album"
                                }
                            }),
                        );
                    }
                    serde_json::to_vec(&serde_json::json!({
                        "data": data,
                        "resources": { "library-songs": resources }
                    }))
                    .unwrap()
                } else if first.contains("/v1/me/library?") {
                    // AmpQuery percent-encodes the bracket key and the comma
                    // between ids: ids%5Blibrary-songs%5D=i.100%2Ci.101,…
                    let ids = first
                        .split("ids%5Blibrary-songs%5D=")
                        .nth(1)
                        .and_then(|s| s.split('&').next())
                        .unwrap_or("");
                    let mut resources = serde_json::Map::new();
                    for id in ids.split("%2C").filter(|s| !s.is_empty()) {
                        let rating = if id == "i.150" { 1 } else { 0 };
                        resources.insert(
                            id.to_owned(),
                            serde_json::json!({
                                "id": id,
                                "type": "library-songs",
                                "attributes": { "personalRating": rating }
                            }),
                        );
                    }
                    serde_json::to_vec(&serde_json::json!({
                        "resources": { "library-songs": resources }
                    }))
                    .unwrap()
                } else {
                    b"{\"data\":[]}".to_vec()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.write_all(&body).await;
            });
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    client.set_user_token(Some("user-tok".into())).await;

    let (first, first_count) = fetch_library_songs_window(&client, "en-us", None, 0, WINDOW)
        .await
        .unwrap();
    assert_eq!(first.len(), WINDOW);
    assert_eq!(first_count, WINDOW);

    let (window, window_count) = fetch_library_songs_window(&client, "en-us", None, WINDOW, WINDOW)
        .await
        .unwrap();
    assert_eq!(window_count, WINDOW);

    let ids: Vec<&str> = window.iter().map(|t| t.id.as_str()).collect();
    let expected_ids: Vec<String> = (WINDOW..WINDOW * 2).map(|n| format!("i.{n}")).collect();
    assert_eq!(
        ids,
        expected_ids.iter().map(String::as_str).collect::<Vec<_>>()
    );
    let numbers: Vec<u32> = window.iter().map(|t| t.track_number).collect();
    let expected_numbers: Vec<u32> = ((WINDOW + 1)..=(WINDOW * 2)).map(|n| n as u32).collect();
    assert_eq!(numbers, expected_numbers);

    let favorited: Vec<&str> = window
        .iter()
        .filter(|t| t.is_favorited)
        .map(|t| t.id.as_str())
        .collect();
    assert_eq!(
        favorited,
        vec!["i.150"],
        "only the rated id inside the window must be favorited"
    );

    let requests = songs_requests.lock().unwrap();
    assert_eq!(
        requests.len(),
        2,
        "expected exactly two songs window requests, got {requests:?}"
    );
    assert!(
        requests[1].contains("offset=100") && requests[1].contains("limit=100"),
        "second window must request its own offset: {}",
        requests[1]
    );
}

#[tokio::test]
async fn fetch_library_songs_window_clamps_limit_to_one_hundred() {
    use std::sync::Arc;
    use std::sync::Mutex;

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let songs_requests = Arc::new(Mutex::new(Vec::<String>::new()));
    let seen = songs_requests.clone();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let seen = seen.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("").to_owned();
                if first.contains("/v1/me/library/songs?") {
                    seen.lock().unwrap().push(first);
                }
                let body = b"{\"data\":[]}";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.write_all(body).await;
            });
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;

    let (tracks, raw_count) = fetch_library_songs_window(&client, "en-us", None, 0, 500)
        .await
        .unwrap();
    assert!(tracks.is_empty());
    assert_eq!(raw_count, 0);

    let requests = songs_requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert!(
        requests[0].contains("limit=100"),
        "limit must be clamped to 100: {}",
        requests[0]
    );
}

#[tokio::test]
async fn fetch_library_songs_window_reports_raw_identifier_count_when_a_resource_is_missing() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("").to_owned();
                let body = if first.contains("/v1/me/library/songs?") {
                    serde_json::to_vec(&serde_json::json!({
                        "data": [
                            { "id": "i.1", "type": "library-songs" },
                            { "id": "i.2", "type": "library-songs" },
                            { "id": "i.3", "type": "library-songs" }
                        ],
                        "resources": {
                            "library-songs": {
                                "i.1": {
                                    "id": "i.1",
                                    "type": "library-songs",
                                    "attributes": {
                                        "name": "Track 1",
                                        "artistName": "Artist",
                                        "albumName": "Album"
                                    }
                                },
                                "i.3": {
                                    "id": "i.3",
                                    "type": "library-songs",
                                    "attributes": {
                                        "name": "Track 3",
                                        "artistName": "Artist",
                                        "albumName": "Album"
                                    }
                                }
                            }
                        }
                    }))
                    .unwrap()
                } else {
                    b"{\"resources\":{\"library-songs\":{}}}".to_vec()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.write_all(&body).await;
            });
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    client.set_user_token(Some("user-tok".into())).await;

    let (tracks, raw_count) = fetch_library_songs_window(&client, "en-us", None, 0, 100)
        .await
        .unwrap();

    assert_eq!(
        raw_count, 3,
        "raw count must include the identifier with no resource"
    );
    assert_eq!(tracks.len(), 2);
}

#[tokio::test]
async fn fetch_library_search_reuses_cached_paginated_song_pages() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let search_body = serde_json::json!({ "results": {} });
    let first_page = serde_json::json!({
        "data": [
            { "id": "i.1", "type": "library-songs" },
            { "id": "i.2", "type": "library-songs" }
        ],
        "resources": {
            "library-songs": {
                "i.1": {
                    "id": "i.1",
                    "type": "library-songs",
                    "attributes": {
                        "name": "Something in the Way",
                        "artistName": "Nirvana",
                        "albumName": "Nevermind"
                    }
                },
                "i.2": {
                    "id": "i.2",
                    "type": "library-songs",
                    "attributes": {
                        "name": "Yellow",
                        "artistName": "Coldplay",
                        "albumName": "Parachutes"
                    }
                }
            }
        },
        "next": "/v1/me/library/songs?offset=2&limit=2"
    });
    let second_page = serde_json::json!({
        "data": [{ "id": "i.3", "type": "library-songs" }],
        "resources": {
            "library-songs": {
                "i.3": {
                    "id": "i.3",
                    "type": "library-songs",
                    "attributes": {
                        "name": "Viva la Vida",
                        "artistName": "Coldplay",
                        "albumName": "Viva la Vida or Death and All His Friends"
                    }
                }
            }
        }
    });

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let songs_gets = std::sync::Arc::new(AtomicUsize::new(0));
    let songs_gets_c = songs_gets.clone();
    let search_bytes = serde_json::to_vec(&search_body).unwrap();
    let first_bytes = serde_json::to_vec(&first_page).unwrap();
    let second_bytes = serde_json::to_vec(&second_page).unwrap();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let songs_gets_c = songs_gets_c.clone();
            let search_bytes = search_bytes.clone();
            let first_bytes = first_bytes.clone();
            let second_bytes = second_bytes.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("");
                let body = if first.contains("/v1/me/library/search") {
                    search_bytes
                } else {
                    songs_gets_c.fetch_add(1, Ordering::SeqCst);
                    if first.contains("offset=2") {
                        second_bytes
                    } else {
                        first_bytes
                    }
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.write_all(&body).await;
            });
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;

    let preloaded = fetch_library_songs(&client, "en-us", None).await.unwrap();
    assert_eq!(preloaded.tracks.len(), 3);
    let after_preload = songs_gets.load(Ordering::SeqCst);
    assert_eq!(after_preload, 2, "expected one fetch per song page");

    let first = fetch_library_search(&client, "en-us", "something nirvana")
        .await
        .unwrap();
    let first_titles: Vec<&str> = first
        .shelves
        .iter()
        .find(|s| s.id == "library-search-songs")
        .expect("expected library-search-songs shelf")
        .tracks
        .iter()
        .map(|t| t.title.as_str())
        .collect();
    assert_eq!(first_titles, vec!["Something in the Way"]);

    let second = fetch_library_search(&client, "en-us", "viva")
        .await
        .unwrap();
    let second_titles: Vec<&str> = second
        .shelves
        .iter()
        .find(|s| s.id == "library-search-songs")
        .expect("expected library-search-songs shelf")
        .tracks
        .iter()
        .map(|t| t.title.as_str())
        .collect();
    assert_eq!(second_titles, vec!["Viva la Vida"]);

    assert_eq!(
        songs_gets.load(Ordering::SeqCst),
        after_preload,
        "both searches must reuse the cached song pages"
    );
}

#[tokio::test]
async fn fetch_library_search_without_matches_skips_ratings_hydration() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let search_body = serde_json::json!({ "results": {} });
    let songs_body = serde_json::json!({
        "data": [{ "id": "i.1", "type": "library-songs" }],
        "resources": {
            "library-songs": {
                "i.1": {
                    "id": "i.1",
                    "type": "library-songs",
                    "attributes": {
                        "name": "Yellow",
                        "artistName": "Coldplay",
                        "albumName": "Parachutes"
                    }
                }
            }
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let rating_gets = Arc::new(AtomicUsize::new(0));
    let rating_gets_c = rating_gets.clone();
    let search_bytes = serde_json::to_vec(&search_body).unwrap();
    let songs_bytes = serde_json::to_vec(&songs_body).unwrap();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let rating_gets_c = rating_gets_c.clone();
            let search_bytes = search_bytes.clone();
            let songs_bytes = songs_bytes.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("");
                let body = if first.contains("/v1/me/library?") {
                    rating_gets_c.fetch_add(1, Ordering::SeqCst);
                    b"{}".to_vec()
                } else if first.contains("/v1/me/library/search") {
                    search_bytes
                } else {
                    songs_bytes
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.write_all(&body).await;
            });
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    client.set_user_token(Some("user-tok".into())).await;

    let page = fetch_library_search(&client, "en-us", "zzz").await.unwrap();

    assert!(!page.shelves.iter().any(|s| s.id == "library-search-songs"));
    assert_eq!(
        rating_gets.load(Ordering::SeqCst),
        0,
        "library search must not hydrate ratings for the whole library"
    );
}

#[tokio::test]
async fn fetch_library_search_reuses_snapshot_beyond_page_cache_limit() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const PAGES: usize = 130;
    let search_body = serde_json::json!({ "results": {} });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let songs_gets = Arc::new(AtomicUsize::new(0));
    let songs_gets_c = songs_gets.clone();
    let search_bytes = serde_json::to_vec(&search_body).unwrap();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let songs_gets_c = songs_gets_c.clone();
            let search_bytes = search_bytes.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("");
                let body = if first.contains("/v1/me/library/search") {
                    search_bytes
                } else {
                    songs_gets_c.fetch_add(1, Ordering::SeqCst);
                    let offset = first
                        .split("offset=")
                        .nth(1)
                        .and_then(|s| s.split('&').next())
                        .and_then(|s| s.parse::<usize>().ok())
                        .unwrap_or(0);
                    let id = format!("i.{offset}");
                    let title = format!("Song {offset}");
                    let mut resources = serde_json::Map::new();
                    resources.insert(
                        id.clone(),
                        serde_json::json!({
                            "id": id,
                            "type": "library-songs",
                            "attributes": {
                                "name": title,
                                "artistName": "Artist",
                                "albumName": "Album"
                            }
                        }),
                    );
                    let mut page = serde_json::json!({
                        "data": [{ "id": id, "type": "library-songs" }],
                        "resources": { "library-songs": resources }
                    });
                    if offset + 1 < PAGES {
                        page["next"] = serde_json::json!(format!(
                            "/v1/me/library/songs?offset={}&limit=1",
                            offset + 1
                        ));
                    }
                    serde_json::to_vec(&page).unwrap()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.write_all(&body).await;
            });
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;

    let preloaded = fetch_library_songs(&client, "en-us", None).await.unwrap();
    assert_eq!(preloaded.tracks.len(), PAGES);
    let after_preload = songs_gets.load(Ordering::SeqCst);
    assert_eq!(after_preload, PAGES, "expected one fetch per song page");

    let first = fetch_library_search(&client, "en-us", "song 42")
        .await
        .unwrap();
    let first_titles: Vec<&str> = first
        .shelves
        .iter()
        .find(|s| s.id == "library-search-songs")
        .expect("expected library-search-songs shelf")
        .tracks
        .iter()
        .map(|t| t.title.as_str())
        .collect();
    assert_eq!(first_titles, vec!["Song 42"]);

    let last = fetch_library_search(&client, "en-us", "song 129")
        .await
        .unwrap();
    let last_titles: Vec<&str> = last
        .shelves
        .iter()
        .find(|s| s.id == "library-search-songs")
        .expect("expected library-search-songs shelf")
        .tracks
        .iter()
        .map(|t| t.title.as_str())
        .collect();
    assert_eq!(last_titles, vec!["Song 129"]);

    assert_eq!(
        songs_gets.load(Ordering::SeqCst),
        after_preload,
        "searches must reuse the complete snapshot after page-cache eviction"
    );
}

#[tokio::test]
async fn library_song_snapshot_reloads_after_token_and_mutation() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let search_body = serde_json::json!({ "results": {} });
    let first_page = serde_json::json!({
        "data": [{ "id": "i.0", "type": "library-songs" }],
        "resources": {
            "library-songs": {
                "i.0": {
                    "id": "i.0",
                    "type": "library-songs",
                    "attributes": {
                        "name": "Alpha",
                        "artistName": "Artist",
                        "albumName": "Album"
                    }
                }
            }
        },
        "next": "/v1/me/library/songs?offset=1&limit=100"
    });
    let second_page = serde_json::json!({
        "data": [{ "id": "i.1", "type": "library-songs" }],
        "resources": {
            "library-songs": {
                "i.1": {
                    "id": "i.1",
                    "type": "library-songs",
                    "attributes": {
                        "name": "Beta",
                        "artistName": "Artist",
                        "albumName": "Album"
                    }
                }
            }
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let songs_gets = Arc::new(AtomicUsize::new(0));
    let songs_gets_c = songs_gets.clone();
    let search_bytes = serde_json::to_vec(&search_body).unwrap();
    let first_bytes = serde_json::to_vec(&first_page).unwrap();
    let second_bytes = serde_json::to_vec(&second_page).unwrap();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let songs_gets_c = songs_gets_c.clone();
            let search_bytes = search_bytes.clone();
            let first_bytes = first_bytes.clone();
            let second_bytes = second_bytes.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("");
                let body = if first.contains("/v1/me/library/search") {
                    search_bytes
                } else if first.contains("/v1/me/library?") {
                    b"{}".to_vec()
                } else {
                    songs_gets_c.fetch_add(1, Ordering::SeqCst);
                    if first.contains("offset=1") {
                        second_bytes
                    } else {
                        first_bytes
                    }
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.write_all(&body).await;
            });
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    client.set_user_token(Some("user-a".into())).await;

    fetch_library_songs(&client, "en-us", None).await.unwrap();
    assert_eq!(songs_gets.load(Ordering::SeqCst), 2);
    fetch_library_search(&client, "en-us", "alpha")
        .await
        .unwrap();
    assert_eq!(
        songs_gets.load(Ordering::SeqCst),
        2,
        "search must reuse the library page snapshot"
    );

    client.set_user_token(Some("user-b".into())).await;
    fetch_library_search(&client, "en-us", "alpha")
        .await
        .unwrap();
    assert_eq!(
        songs_gets.load(Ordering::SeqCst),
        4,
        "token change must reload the full snapshot"
    );

    client
        .post_json(
            "/v1/me/library",
            &crate::query::AmpQuery::new("en-us"),
            None,
        )
        .await
        .unwrap();
    fetch_library_search(&client, "en-us", "alpha")
        .await
        .unwrap();
    assert_eq!(
        songs_gets.load(Ordering::SeqCst),
        6,
        "library mutation must reload the full snapshot"
    );
}

#[tokio::test]
async fn library_song_snapshot_skips_no_store_pages() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let search_body = serde_json::json!({ "results": {} });
    let first_page = serde_json::json!({
        "data": [{ "id": "i.0", "type": "library-songs" }],
        "resources": {
            "library-songs": {
                "i.0": {
                    "id": "i.0",
                    "type": "library-songs",
                    "attributes": {
                        "name": "Alpha",
                        "artistName": "Artist",
                        "albumName": "Album"
                    }
                }
            }
        },
        "next": "/v1/me/library/songs?offset=1&limit=100"
    });
    let second_page = serde_json::json!({
        "data": [{ "id": "i.1", "type": "library-songs" }],
        "resources": {
            "library-songs": {
                "i.1": {
                    "id": "i.1",
                    "type": "library-songs",
                    "attributes": {
                        "name": "Beta",
                        "artistName": "Artist",
                        "albumName": "Album"
                    }
                }
            }
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let songs_gets = Arc::new(AtomicUsize::new(0));
    let songs_gets_c = songs_gets.clone();
    let search_bytes = serde_json::to_vec(&search_body).unwrap();
    let first_bytes = serde_json::to_vec(&first_page).unwrap();
    let second_bytes = serde_json::to_vec(&second_page).unwrap();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let songs_gets_c = songs_gets_c.clone();
            let search_bytes = search_bytes.clone();
            let first_bytes = first_bytes.clone();
            let second_bytes = second_bytes.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("");
                if first.contains("/v1/me/library/search") {
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        search_bytes.len()
                    );
                    let _ = sock.write_all(resp.as_bytes()).await;
                    let _ = sock.write_all(&search_bytes).await;
                    return;
                }
                songs_gets_c.fetch_add(1, Ordering::SeqCst);
                let body = if first.contains("offset=1") {
                    second_bytes
                } else {
                    first_bytes
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nCache-Control: no-store\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.write_all(&body).await;
            });
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;

    fetch_library_songs(&client, "en-us", None).await.unwrap();
    assert_eq!(songs_gets.load(Ordering::SeqCst), 2);

    fetch_library_search(&client, "en-us", "alpha")
        .await
        .unwrap();
    assert_eq!(
        songs_gets.load(Ordering::SeqCst),
        4,
        "no-store pages must not populate a reusable snapshot"
    );
    fetch_library_search(&client, "en-us", "beta")
        .await
        .unwrap();
    assert_eq!(songs_gets.load(Ordering::SeqCst), 6);
}

#[tokio::test]
async fn fetch_library_search_rejects_pending_old_account_and_reloads_new_account() {
    use tokio::sync::{Mutex, oneshot};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (started_tx, started_rx) = oneshot::channel();
    let (release_tx, release_rx) = oneshot::channel();
    let gate = std::sync::Arc::new(Mutex::new(Some((started_tx, release_rx))));
    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let gate = gate.clone();
            tokio::spawn(async move {
                let mut buf = [0; 8192];
                let n = sock.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..n]).to_ascii_lowercase();
                let old = req.contains("media-user-token: old");
                let body = if req
                    .lines()
                    .next()
                    .unwrap()
                    .contains("/v1/me/library/search")
                {
                    serde_json::json!({ "results": {} })
                } else {
                    if old {
                        let channels = gate.lock().await.take();
                        if let Some((started, release)) = channels {
                            started.send(()).unwrap();
                            release.await.unwrap();
                        }
                    }
                    let id = if old { "i.old" } else { "i.new" };
                    serde_json::json!({
                        "data": [{ "id": id, "type": "library-songs" }],
                        "resources": { "library-songs": { id: {
                            "id": id,
                            "type": "library-songs",
                            "attributes": { "name": "Shared Song", "artistName": "Artist" }
                        } } }
                    })
                };
                let bytes = serde_json::to_vec(&body).unwrap();
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    bytes.len()
                );
                sock.write_all(head.as_bytes()).await.unwrap();
                sock.write_all(&bytes).await.unwrap();
            });
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("test-dev".into())).await;
    client.set_user_token(Some("old".into())).await;
    let old_client = client.clone();
    let old_request =
        tokio::spawn(
            async move { fetch_library_search(&old_client, "en-us", "shared artist").await },
        );
    tokio::time::timeout(std::time::Duration::from_secs(5), started_rx)
        .await
        .unwrap()
        .unwrap();
    client.set_user_token(Some("new".into())).await;
    release_tx.send(()).unwrap();
    assert!(
        old_request.await.unwrap().is_err(),
        "superseded load must fail"
    );
    let page = fetch_library_search(&client, "en-us", "shared artist")
        .await
        .unwrap();
    let songs = page
        .shelves
        .iter()
        .find(|s| s.id == "library-search-songs")
        .unwrap();
    assert_eq!(
        songs.tracks[0].id, "i.new",
        "new account must never receive the old account's cached song"
    );
}

#[tokio::test]
async fn fetch_song_credits_requests_credits_and_hydrates_relationship() {
    let credits_body = serde_json::json!({
        "data": [{ "id": "1001", "type": "songs" }],
        "resources": {
            "songs": {
                "1001": {
                    "id": "1001",
                    "type": "songs",
                    "attributes": { "name": "Blinding Lights", "artistName": "The Weeknd" },
                    "relationships": {
                        "credits": { "data": [{ "id": "cr-1", "type": "credits" }] }
                    }
                }
            },
            "credits": {
                "cr-1": {
                    "id": "cr-1",
                    "type": "credits",
                    "attributes": {
                        "name": "Max Martin",
                        "roleNames": ["Producer"]
                    }
                }
            }
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let req_line = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let req_c = req_line.clone();
    let body_bytes = serde_json::to_vec(&credits_body).unwrap();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        if let Ok((mut sock, _)) = listener.accept().await {
            let mut buf = [0u8; 4096];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            *req_c.lock().unwrap() = req.lines().next().unwrap_or("").to_owned();
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body_bytes.len()
            );
            let _ = sock.write_all(resp.as_bytes()).await;
            let _ = sock.write_all(&body_bytes).await;
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    let page = fetch_song_credits(&client, "us", "en-us", "1001")
        .await
        .unwrap();

    let line = req_line.lock().unwrap().clone();
    assert!(
        line.contains("credits"),
        "expected credits in include=: {line}"
    );
    assert!(
        line.contains("lyrics"),
        "expected lyrics in include=: {line}"
    );
    assert!(
        line.contains("music-videos"),
        "expected music-videos in include=: {line}"
    );
    assert!(
        page.editorial_notes.contains("Max Martin") && page.editorial_notes.contains("Producer"),
        "expected hydrated credits in editorial_notes, got {:?}",
        page.editorial_notes
    );
}

#[tokio::test]
async fn fetch_song_credits_hydrates_credit_artists_categories() {
    let credits_body = serde_json::json!({
        "data": [{ "id": "1001", "type": "songs" }],
        "resources": {
            "songs": {
                "1001": {
                    "id": "1001",
                    "type": "songs",
                    "attributes": { "name": "Blinding Lights", "artistName": "The Weeknd" },
                    "relationships": {
                        "credits": { "data": [{ "id": "cat-prod", "type": "credits" }] }
                    }
                }
            },
            "credits": {
                "cat-prod": {
                    "id": "cat-prod",
                    "type": "credits",
                    "attributes": { "kind": "production", "title": "PRODUCTION & ENGINEERING" },
                    "relationships": {
                        "credit-artists": { "data": [{ "id": "ca-1", "type": "credit-artists" }] }
                    }
                }
            },
            "credit-artists": {
                "ca-1": {
                    "id": "ca-1",
                    "type": "credit-artists",
                    "attributes": {
                        "name": "Max Martin",
                        "roleNames": ["Producer", "Programming"]
                    },
                    "relationships": {
                        "artists": { "data": [{ "id": "art-42", "type": "artists" }] }
                    }
                }
            }
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let body_bytes = serde_json::to_vec(&credits_body).unwrap();
    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        if let Ok((mut sock, _)) = listener.accept().await {
            let mut buf = [0u8; 4096];
            let _ = sock.read(&mut buf).await;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body_bytes.len()
            );
            let _ = sock.write_all(resp.as_bytes()).await;
            let _ = sock.write_all(&body_bytes).await;
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    let page = fetch_song_credits(&client, "us", "en-us", "1001")
        .await
        .unwrap();
    let cat = page
        .shelves
        .iter()
        .find(|s| s.kind == "credit_category")
        .expect("expected credit_category shelf");
    assert_eq!(cat.title, "Production & Engineering");
    assert_eq!(cat.items[0].title, "Max Martin");
    assert_eq!(cat.items[0].subtitle, "Producer, Programming");
    assert_eq!(cat.items[0].route_path, "/artist/art-42");
}

#[tokio::test]
async fn fetch_song_songwriters_extracts_credits_and_falls_back_to_composer_name() {
    let credits_body = serde_json::json!({
        "data": [{ "id": "1001", "type": "songs" }],
        "resources": {
            "songs": {
                "1001": {
                    "id": "1001",
                    "type": "songs",
                    "attributes": { "name": "Blinding Lights", "composerName": "Fallback Writer" },
                    "relationships": {
                        "credits": { "data": [{ "id": "cat-comp", "type": "credits" }, { "id": "cat-prod", "type": "credits" }] }
                    }
                }
            },
            "credits": {
                "cat-comp": {
                    "id": "cat-comp",
                    "type": "credits",
                    "attributes": { "kind": "composition-and-lyrics", "title": "COMPOSITION & LYRICS" },
                    "relationships": {
                        "credit-artists": { "data": [{ "id": "ca-1", "type": "credit-artists" }, { "id": "ca-2", "type": "credit-artists" }] }
                    }
                },
                "cat-prod": {
                    "id": "cat-prod",
                    "type": "credits",
                    "attributes": { "kind": "production", "title": "PRODUCTION & ENGINEERING" },
                    "relationships": {
                        "credit-artists": { "data": [{ "id": "ca-3", "type": "credit-artists" }] }
                    }
                }
            },
            "credit-artists": {
                "ca-1": { "id": "ca-1", "type": "credit-artists", "attributes": { "name": "Abel Tesfaye", "roleNames": ["Composer", "Lyricist"] } },
                "ca-2": { "id": "ca-2", "type": "credit-artists", "attributes": { "name": "Max Martin", "roleNames": ["Songwriter"] } },
                "ca-3": { "id": "ca-3", "type": "credit-artists", "attributes": { "name": "Oscar Holter", "roleNames": ["Producer"] } }
            }
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let body_bytes = serde_json::to_vec(&credits_body).unwrap();
    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        if let Ok((mut sock, _)) = listener.accept().await {
            let mut buf = [0u8; 4096];
            let _ = sock.read(&mut buf).await;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body_bytes.len()
            );
            let _ = sock.write_all(resp.as_bytes()).await;
            let _ = sock.write_all(&body_bytes).await;
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    let writers = fetch_song_songwriters(&client, "us", "en-us", "1001")
        .await
        .unwrap();
    assert_eq!(writers, vec!["Abel Tesfaye", "Max Martin"]);
}

#[test]
fn parse_artist_prefers_video_preview_over_identity_hero_and_parses_key_color() {
    let sal_json = serde_json::json!({
        "data": [{
            "id": "1323414491",
            "type": "artists",
            "attributes": {
                "name": "Sal Priadi",
                "keyColor": "f4d8c5",
                "artwork": { "url": "https://example.com/avatar/{w}x{h}bb.jpg", "bgColor": "111c20" },
                "hero": [{ "content": [{ "artwork": {
                    "recommendedCropCodes": ["va", "vb", "vn"],
                    "url": "https://example.com/identity/{w}x{h}bb.jpg"
                }}]}],
                "editorialArtwork": {
                    "musicContentColorLogoTrimmed": {
                        "url": "https://example.com/logo/{w}x{h}bb.jpg",
                        "width": 3307,
                        "height": 696
                    }
                },
                "editorialVideo": {
                    "motionArtistFullscreen16x9": {
                        "previewFrame": { "url": "https://example.com/preview/{w}x{h}bb.jpg" },
                        "video": "https://mvod.itunes.apple.com/test.m3u8"
                    }
                }
            }
        }]
    });
    let sal = parse_artist_response(&sal_json, "1323414491").unwrap();
    assert!(sal.hero_artwork_url.contains("preview/"));
    assert!(sal.hero_artwork_url.contains("sr.webp"));
    assert_eq!(sal.key_color, "#f4d8c5");
    assert!(sal.logo_artwork_url.ends_with("bb.webp"));

    let feast_json = serde_json::json!({
        "data": [{
            "id": "1241185143",
            "type": "artists",
            "attributes": {
                "name": ".Feast",
                "keyColor": "f02626",
                "artwork": { "url": "https://example.com/avatar/{w}x{h}bb.jpg", "bgColor": "001e34" },
                "hero": [{ "content": [{ "artwork": {
                    "recommendedCropCodes": ["va", "vb", "vf"],
                    "url": "https://example.com/feast-identity/{w}x{h}bb.jpg"
                }}]}]
            }
        }]
    });
    let feast = parse_artist_response(&feast_json, "1241185143").unwrap();
    assert!(feast.hero_artwork_url.contains("feast-identity/"));
    assert!(feast.hero_artwork_url.contains("vf.webp"));
    assert_eq!(feast.key_color, "#f02626");
}

#[tokio::test]
async fn fetch_curator_matches_rfe_params_and_kind_subtitle() {
    let curator_body = serde_json::json!({
        "data": [{ "id": "cur-1", "type": "apple-curators" }],
        "resources": {
            "apple-curators": {
                "cur-1": {
                    "id": "cur-1",
                    "type": "apple-curators",
                    "attributes": {
                        "name": "The Zane Lowe Show",
                        "kind": "Show",
                        "url": "https://music.apple.com/us/curator/the-zane-lowe-show/cur-1"
                    }
                }
            }
        }
    });
    let body_bytes = serde_json::to_vec(&curator_body).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let req_line = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let req_c = req_line.clone();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        if let Ok((mut sock, _)) = listener.accept().await {
            let mut buf = [0u8; 4096];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            *req_c.lock().unwrap() = req.lines().next().unwrap_or("").to_owned();
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body_bytes.len()
            );
            let _ = sock.write_all(resp.as_bytes()).await;
            let _ = sock.write_all(&body_bytes).await;
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    let page = fetch_curator(&client, "us", "en-us", "cur-1")
        .await
        .unwrap();

    let line = req_line.lock().unwrap().clone();
    assert!(
        line.contains("fields%5Balbums%5D=artistName%2CartistUrl%2Cartwork%2CcontentRating%2CeditorialArtwork%2Cname%2CplayParams%2CreleaseDate%2Curl"),
        "expected fields[albums] in request: {line}"
    );
    assert!(
        !line.contains("include%5Beditorial-elements%5D")
            && !line.contains("include%5Bsongs%5D")
            && !line.contains("omit%5Bresource%5D")
            && !line.contains("plainEditorialNotes"),
        "unexpected extra params in fetch_curator request: {line}"
    );
    assert!(
        line.contains("extend%5Bapple-curators%5D=playlistCount")
            && line.contains("extend%5Bcurators%5D=playlistCount"),
        "expected extend[*]=playlistCount in request: {line}"
    );
    assert_eq!(
        page.subtitle, "Show",
        "subtitle should reflect curator kind"
    );
}

#[tokio::test]
async fn fetch_playlist_requests_and_hydrates_more_by_curator_and_featured_artists() {
    let playlist_body = serde_json::json!({
        "data": [{ "id": "pl.1", "type": "playlists" }],
        "resources": {
            "playlists": {
                "pl.1": {
                    "id": "pl.1",
                    "type": "playlists",
                    "attributes": { "name": "Today's Hits", "curatorName": "Apple Music" },
                    "views": {
                        "featured-artists": {
                            "data": [{ "id": "art.1", "type": "artists" }]
                        },
                        "more-by-curator": {
                            "data": [{ "id": "pl.2", "type": "playlists" }]
                        }
                    }
                },
                "pl.2": {
                    "id": "pl.2",
                    "type": "playlists",
                    "attributes": { "name": "A-List Pop", "curatorName": "Apple Music" }
                }
            },
            "artists": {
                "art.1": {
                    "id": "art.1",
                    "type": "artists",
                    "attributes": { "name": "Artist One" }
                }
            }
        }
    });
    let body_bytes = serde_json::to_vec(&playlist_body).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let req_line = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let req_c = req_line.clone();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        if let Ok((mut sock, _)) = listener.accept().await {
            let mut buf = [0u8; 4096];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            *req_c.lock().unwrap() = req.lines().next().unwrap_or("").to_owned();
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body_bytes.len()
            );
            let _ = sock.write_all(resp.as_bytes()).await;
            let _ = sock.write_all(&body_bytes).await;
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    let page = fetch_playlist(&client, "us", "en-us", "pl.1")
        .await
        .unwrap();

    let line = req_line.lock().unwrap().clone();
    assert!(
        line.contains("views=featured-artists%2Cmore-by-curator"),
        "expected views=featured-artists,more-by-curator in request: {line}"
    );
    assert!(
        line.contains("limit%5Bview.more-by-curator%5D=15")
            && line.contains("limit%5Bview.featured-artists%5D=15"),
        "expected limit[view.*]=15 in request: {line}"
    );
    assert!(
        page.shelves
            .iter()
            .any(|s| s.id == "playlist-more-by-curator" && s.items.len() == 1),
        "expected hydrated more-by-curator shelf, got {:?}",
        page.shelves.iter().map(|s| &s.id).collect::<Vec<_>>()
    );
}

#[tokio::test]
async fn fetch_grouping_and_by_id_send_fields_and_extend_without_editorial_video() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let reqs = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let reqs_c = reqs.clone();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let reqs_c = reqs_c.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                reqs_c
                    .lock()
                    .unwrap()
                    .push(req.lines().next().unwrap_or("").to_owned());
                let _ = sock
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}")
                    .await;
            });
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    let _ = fetch_grouping_by_id(&client, "us", "en-us", "123")
        .await
        .unwrap();
    let _ = fetch_grouping(&client, "us", "en-us", "music")
        .await
        .unwrap();

    let captured = reqs.lock().unwrap().clone();
    assert_eq!(captured.len(), 2);
    let by_id = &captured[0];
    assert!(
        by_id.contains("fields%5Bartists%5D=name%2Curl%2Cartwork%2CeditorialArtwork%2CgenreNames%2CplainEditorialNotes"),
        "expected fields[artists] in fetch_grouping_by_id: {by_id}"
    );
    assert!(
        by_id.contains("fields%5Balbums%5D=name%2Curl%2Cartwork%2CeditorialArtwork%2CgenreNames%2CartistName%2CtrackCount%2CcontentRating%2CplainEditorialNotes"),
        "expected fields[albums] in fetch_grouping_by_id: {by_id}"
    );
    assert!(
        by_id.contains("extend=artistUrl%2CeditorialArtwork%2CplainEditorialNotes")
            && !by_id.contains("editorialVideo"),
        "expected extend=artistUrl,editorialArtwork,plainEditorialNotes without editorialVideo in fetch_grouping_by_id: {by_id}"
    );

    let by_name = &captured[1];
    assert!(
        by_name.contains("extend=artistUrl%2CeditorialArtwork%2CplainEditorialNotes&")
            && by_name.contains("extend%5Bstation-events%5D=editorialVideo"),
        "expected extend=artistUrl,editorialArtwork,plainEditorialNotes (and extend[station-events]=editorialVideo) in fetch_grouping: {by_name}"
    );
}

#[tokio::test]
async fn fetch_station_next_tracks_omits_include_songs_and_body() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let captured = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let captured_c = captured.clone();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        if let Ok((mut sock, _)) = listener.accept().await {
            let mut buf = [0u8; 4096];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            *captured_c.lock().unwrap() = String::from_utf8_lossy(&buf[..n]).into_owned();
            let _ = sock
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}")
                .await;
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    client.set_user_token(Some("user-tok".into())).await;
    let _ = fetch_station_next_tracks(&client, "en-us", "ra.1")
        .await
        .unwrap();

    let raw = captured.lock().unwrap().clone();
    let first_line = raw.lines().next().unwrap_or("");
    assert!(
        !first_line.contains("include%5Bsongs%5D"),
        "unexpected include[songs] in request: {first_line}"
    );
    let body = raw.split("\r\n\r\n").nth(1).unwrap_or("");
    assert!(body.is_empty(), "expected empty POST body, got {body:?}");
}

#[tokio::test]
async fn fetch_container_tracks_non_live_station_uses_next_tracks_without_live_fallback() {
    let station_meta = serde_json::json!({
        "data": [{
            "id": "ra.q-MNDEBw",
            "type": "stations",
            "attributes": { "name": "Heartbreak", "isLive": false }
        }]
    });
    let next_tracks_body = serde_json::json!({
        "data": [{ "id": "1001", "type": "songs" }],
        "resources": {
            "songs": {
                "1001": {
                    "id": "1001",
                    "type": "songs",
                    "attributes": { "name": "Song 1", "artistName": "Artist 1", "albumName": "Album 1" }
                }
            }
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let next_req = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let next_req_c = next_req.clone();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let next_req_c = next_req_c.clone();
            let sm = serde_json::to_vec(&station_meta).unwrap();
            let nt = serde_json::to_vec(&next_tracks_body).unwrap();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("");
                let body = if first.contains("/v1/me/stations/next-tracks/") {
                    *next_req_c.lock().unwrap() = req.into_owned();
                    nt
                } else {
                    sm
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.write_all(&body).await;
            });
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    client.set_user_token(Some("user-tok".into())).await;
    let tracks = fetch_container_tracks(&client, "id", "en-gb", "stations", "ra.q-MNDEBw")
        .await
        .unwrap();
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].kind, "songs");
    assert_ne!(tracks[0].album_name, "Live Radio");
    let req_str = next_req.lock().unwrap().clone();
    assert!(!req_str.contains("include%5Bsongs%5D"));
}

/// Library songs page body carrying one track, with an optional `next` cursor.
fn library_songs_page_body(index: usize, next: Option<String>) -> Vec<u8> {
    let id = format!("i.{index}");
    let mut resources = serde_json::Map::new();
    resources.insert(
        id.clone(),
        serde_json::json!({
            "id": id,
            "type": "library-songs",
            "attributes": {
                "name": format!("Track {index}"),
                "artistName": "Artist",
                "albumName": "Album"
            }
        }),
    );
    let mut body = serde_json::json!({
        "data": [{ "id": id, "type": "library-songs" }],
        "resources": { "library-songs": resources }
    });
    if let Some(next) = next {
        body["next"] = serde_json::json!(next);
    }
    serde_json::to_vec(&body).unwrap()
}

#[tokio::test]
async fn library_songs_page_retries_transient_500() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    const OFFSET: usize = 100;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let attempts = std::sync::Arc::new(AtomicUsize::new(0));
    let attempts_c = attempts.clone();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let attempts_c = attempts_c.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("");
                let offset = first
                    .split("offset=")
                    .nth(1)
                    .and_then(|s| s.split('&').next())
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(0);

                if offset == OFFSET && attempts_c.fetch_add(1, Ordering::SeqCst) == 0 {
                    let body = br#"{"errors":[{"code":"50001"}]}"#;
                    let resp = format!(
                        "HTTP/1.1 500 Internal Server Error\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = sock.write_all(resp.as_bytes()).await;
                    let _ = sock.write_all(body).await;
                    return;
                }

                let body = if offset == 0 {
                    library_songs_page_body(
                        0,
                        Some(format!("/v1/me/library/songs?offset={OFFSET}&limit=100")),
                    )
                } else if offset == OFFSET {
                    library_songs_page_body(OFFSET, None)
                } else {
                    serde_json::to_vec(&serde_json::json!({ "data": [] })).unwrap()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.write_all(&body).await;
            });
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    let tracks = tokio::time::timeout(
        std::time::Duration::from_secs(15),
        warm_library_song_snapshot(&client, "en-us", None),
    )
    .await
    .expect("warm_library_song_snapshot timed out")
    .unwrap();

    assert_eq!(tracks.len(), 2);
    assert!(
        tracks.iter().any(|t| t.title == format!("Track {OFFSET}")),
        "retried page must be included, got {:?}",
        tracks.iter().map(|t| &t.title).collect::<Vec<_>>()
    );
    assert_eq!(
        attempts.load(Ordering::SeqCst),
        2,
        "the 500 page must be requested once and retried once"
    );
}

async fn spawn_songs_total_mock(track_count: usize, reported_total: u64) -> std::net::SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let _ = sock.read(&mut buf).await;
                let mut data = Vec::new();
                let mut resources = serde_json::Map::new();
                for i in 0..track_count {
                    let id = format!("i.{i}");
                    data.push(serde_json::json!({ "id": id, "type": "library-songs" }));
                    resources.insert(
                        id.clone(),
                        serde_json::json!({
                            "id": id,
                            "type": "library-songs",
                            "attributes": {
                                "name": format!("Track {i}"),
                                "artistName": "Artist",
                                "albumName": "Album"
                            }
                        }),
                    );
                }
                let body = serde_json::to_vec(&serde_json::json!({
                    "data": data,
                    "resources": { "library-songs": resources },
                    "meta": { "total": reported_total }
                }))
                .unwrap();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.write_all(&body).await;
            });
        }
    });
    addr
}

#[tokio::test]
async fn library_song_snapshot_total_matches_short_circuits_when_total_is_unchanged() {
    let addr = spawn_songs_total_mock(2, 2).await;
    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    let tracks = warm_library_song_snapshot(&client, "en-us", None)
        .await
        .unwrap();
    assert_eq!(tracks.len(), 2);
    assert!(
        library_song_snapshot_total_matches(&client, "en-us", None)
            .await
            .unwrap(),
        "equal meta.total must short-circuit the warm"
    );

    let addr = spawn_songs_total_mock(2, 5).await;
    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    let tracks = warm_library_song_snapshot(&client, "en-us", None)
        .await
        .unwrap();
    assert_eq!(tracks.len(), 2);
    assert!(
        !library_song_snapshot_total_matches(&client, "en-us", None)
            .await
            .unwrap(),
        "differing meta.total must not short-circuit the warm"
    );
}

#[tokio::test]
async fn fetch_album_resolves_multi_artist_credits_for_album_and_tracks() {
    let album_body = serde_json::json!({
        "data": [{ "id": "1443880398", "type": "albums" }],
        "resources": {
            "albums": {
                "1443880398": {
                    "id": "1443880398",
                    "type": "albums",
                    "attributes": {
                        "name": "Austin & Ally: Take It from the Top (Music from the TV Series) - EP",
                        "artistName": "Austin Moon & Ally Dawson"
                    },
                    "relationships": {
                        "artists": {
                            "data": [
                                { "id": "294164040", "type": "artists" },
                                { "id": "1696222572", "type": "artists" }
                            ]
                        },
                        "tracks": {
                            "data": [{ "id": "1443880415", "type": "songs" }]
                        }
                    }
                }
            },
            "artists": {
                "294164040": {
                    "id": "294164040",
                    "type": "artists",
                    "attributes": {
                        "name": "Austin Moon",
                        "url": "https://music.apple.com/id/artist/austin-moon/294164040"
                    }
                },
                "1696222572": {
                    "id": "1696222572",
                    "type": "artists",
                    "attributes": {
                        "name": "Ally Dawson",
                        "url": "https://music.apple.com/id/artist/ally-dawson/1696222572"
                    }
                }
            },
            "songs": {
                "1443880415": {
                    "id": "1443880415",
                    "type": "songs",
                    "attributes": {
                        "name": "Can't Do It Without You (Duet)",
                        "artistName": "Austin Moon & Ally Dawson",
                        "albumName": "Austin & Ally: Take It from the Top (Music from the TV Series) - EP",
                        "trackNumber": 1,
                        "durationInMillis": 53000
                    },
                    "relationships": {
                        "artists": {
                            "data": [
                                { "id": "294164040", "type": "artists" },
                                { "id": "1696222572", "type": "artists" }
                            ]
                        }
                    }
                }
            }
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let req_line = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let req_c = req_line.clone();
    let body_bytes = serde_json::to_vec(&album_body).unwrap();

    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        if let Ok((mut sock, _)) = listener.accept().await {
            let mut buf = [0u8; 4096];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            *req_c.lock().unwrap() = req.lines().next().unwrap_or("").to_owned();
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body_bytes.len()
            );
            let _ = sock.write_all(resp.as_bytes()).await;
            let _ = sock.write_all(&body_bytes).await;
        }
    });

    let client = crate::client::AmpClient::with_base_url(format!("http://{addr}")).unwrap();
    client.set_developer_token(Some("dev-tok".into())).await;
    let page = fetch_album(&client, "id", "en-gb", "1443880398")
        .await
        .unwrap();

    let line = req_line.lock().unwrap().clone();
    assert!(
        line.contains("include=record-labels%2Cartists&"),
        "expected include=record-labels,artists without tracks: {line}"
    );
    assert!(
        line.contains("include%5Bsongs%5D=artists%2Ccomposers%2Calbums"),
        "expected include[songs]=artists,composers,albums: {line}"
    );

    let expected = vec![
        amuseic_core::models::ArtistCredit {
            id: "294164040".into(),
            name: "Austin Moon".into(),
        },
        amuseic_core::models::ArtistCredit {
            id: "1696222572".into(),
            name: "Ally Dawson".into(),
        },
    ];
    assert_eq!(page.artists, expected);
    assert_eq!(page.tracks.len(), 1);
    assert_eq!(page.tracks[0].artists, expected);
}
