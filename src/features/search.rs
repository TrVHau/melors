use std::collections::HashMap;

use fuzzy_matcher::FuzzyMatcher;
use fuzzy_matcher::skim::SkimMatcherV2;

use crate::core::model::Track;

fn fuzzy_track_score(matcher: &SkimMatcherV2, track: &Track, keyword: &str) -> Option<i64> {
    let title_score = matcher.fuzzy_match(&track.title, keyword);
    let artist_score = track
        .artist
        .as_deref()
        .and_then(|artist| matcher.fuzzy_match(artist, keyword));
    let album_score = track
        .album
        .as_deref()
        .and_then(|album| matcher.fuzzy_match(album, keyword));

    title_score
        .into_iter()
        .chain(artist_score)
        .chain(album_score)
        .max()
}

pub fn search_tracks<'a>(
    matcher: &SkimMatcherV2,
    tracks: &'a [Track],
    keyword: &str,
) -> Vec<&'a Track> {
    if keyword.trim().is_empty() {
        return tracks.iter().collect();
    }

    let mut scored: Vec<(&Track, i64)> = tracks
        .iter()
        .filter_map(|track| fuzzy_track_score(matcher, track, keyword).map(|score| (track, score)))
        .collect();

    scored.sort_by_key(|item| std::cmp::Reverse(item.1));
    scored.into_iter().map(|(track, _)| track).collect()
}

pub fn rank_track_ids_by_fuzzy(
    matcher: &SkimMatcherV2,
    tracks: &[Track],
    track_index_by_id: &HashMap<i64, usize>,
    candidate_ids: &[i64],
    keyword: &str,
) -> Vec<i64> {
    if keyword.trim().is_empty() {
        return candidate_ids.to_vec();
    }

    let mut scored: Vec<(i64, i64)> = candidate_ids
        .iter()
        .filter_map(|track_id| {
            let track = track_index_by_id
                .get(track_id)
                .and_then(|idx| tracks.get(*idx))?;
            fuzzy_track_score(matcher, track, keyword).map(|score| (*track_id, score))
        })
        .collect();

    scored.sort_by(|(id_a, score_a), (id_b, score_b)| score_b.cmp(score_a).then(id_a.cmp(id_b)));
    scored.into_iter().map(|(track_id, _)| track_id).collect()
}
