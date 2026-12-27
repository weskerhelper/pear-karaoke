use std::error::Error;
use std::time::Duration;
use windows::Media::Control::{GlobalSystemMediaTransportControlsSessionManager as Manager, GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus};
use windows::Data::Xml::Dom::{IXmlNode, XmlDocument, XmlElement};
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::core::{w, Interface, PCWSTR};

pub(crate) type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Song { pub(crate) title: String, pub(crate) artist: String,
    pub(crate) album: String, pub(crate) duration_ms: u64 }

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Word { pub(crate) start_ms: u64, pub(crate) end_ms: u64,
    pub(crate) start_byte: usize, pub(crate) end_byte: usize }

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Line { pub(crate) at_ms: u64, pub(crate) end_ms: Option<u64>,
    pub(crate) text: String, pub(crate) words: Vec<Word> }

fn pear_id(id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    id.contains("pear-desktop") || id.contains("peardesktop") || id.contains("youtube-music")
        || id.contains("youtubemusic") || id == "youtube music" || id == "pear"
}

fn percent_encode(input: &str) -> String {
    let mut out = String::new();
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

struct HttpHandle(*mut std::ffi::c_void);
impl Drop for HttpHandle {
    fn drop(&mut self) { if !self.0.is_null() { unsafe { let _ = WinHttpCloseHandle(self.0); } } }
}

fn http_get(host: &str, path: &str) -> Result<(u32, Vec<u8>)> {
    unsafe {
        let agent: Vec<u16> = "PearKaraokePrototype/0.1 (local timing test)\0".encode_utf16().collect();
        let session = HttpHandle(WinHttpOpen(PCWSTR(agent.as_ptr()), WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(), PCWSTR::null(), 0));
        if session.0.is_null() { return Err("WinHttpOpen failed".into()); }
        WinHttpSetTimeouts(session.0, 3000, 3000, 3000, 5000)?;
        let host_name: Vec<u16> = host.encode_utf16().chain(Some(0)).collect();
        let connection = HttpHandle(WinHttpConnect(session.0, PCWSTR(host_name.as_ptr()), 443, 0));
        if connection.0.is_null() { return Err("WinHttpConnect failed".into()); }
        let url: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
        let request = HttpHandle(WinHttpOpenRequest(connection.0, w!("GET"), PCWSTR(url.as_ptr()),
            PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE));
        if request.0.is_null() { return Err("WinHttpOpenRequest failed".into()); }
        WinHttpSendRequest(request.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;
        let mut code: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(), Some((&mut code as *mut u32).cast()), &mut size, std::ptr::null_mut())?;
        if code != 200 { return Ok((code, Vec::new())); }
        let mut body = Vec::new();
        loop {
            let mut buf = [0u8; 8192];
            let mut read = 0u32;
            WinHttpReadData(request.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut read)?;
            if read == 0 { break; }
            body.extend_from_slice(&buf[..read as usize]);
            if body.len() > 1024 * 1024 { return Err("lyrics response exceeded 1 MiB".into()); }
        }
        Ok((code, body))
    }
}

fn shifted_ms(time: u64, offset: i64) -> u64 {
    if offset >= 0 { time.saturating_add(offset as u64) }
    else { time.saturating_sub(offset.unsigned_abs()) }
}

fn parse_lrc(raw: &str) -> Vec<Line> {
    let offset = raw.lines().find_map(|row| row.trim().strip_prefix("[offset:")
        .and_then(|value| value.strip_suffix(']'))
        .and_then(|value| value.parse::<i64>().ok())).unwrap_or(0);
    let mut lines = Vec::new();
    for row in raw.lines() {
        if !row.starts_with('[') { continue; }
        let Some(end) = row.find(']') else { continue };
        let Some((min, sec)) = row[1..end].split_once(':') else { continue };
        let (Ok(min), Ok(sec)) = (min.parse::<u64>(), sec.parse::<f64>()) else { continue };
        if !sec.is_finite() || !(0.0..60.0).contains(&sec) { continue; }
        let text = row[end + 1..].trim();
        lines.push(Line { at_ms: shifted_ms(min * 60_000 + (sec * 1000.0).round() as u64, offset),
            end_ms: None, text: text.to_string(), words: Vec::new() });
    }
    lines.sort_by_key(|line| line.at_ms);
    lines
}

fn parse_lyricsfile(raw: &str) -> Vec<Line> {
    let Ok(doc) = serde_yaml::from_str::<serde_yaml::Value>(raw) else { return Vec::new() };
    let Some(rows) = doc.get("lines").and_then(|value| value.as_sequence()) else { return Vec::new() };
    let offset = doc.get("metadata").and_then(|value| value.get("offset_ms"))
        .and_then(|value| value.as_i64()).unwrap_or(0);
    let shift = |time: u64| shifted_ms(time, offset);
    let mut lines = Vec::new();
    for row in rows {
        let Some(start) = row.get("start_ms").and_then(|value| value.as_u64()) else { continue };
        let Some(text) = row.get("text").and_then(|value| value.as_str()) else { continue };
        let end_ms = row.get("end_ms").and_then(|value| value.as_u64()).filter(|end| *end > start);
        let mut words = Vec::new();
        let mut parts: Vec<(&str, u64, Option<u64>)> = Vec::new();
        if let Some(items) = row.get("words").and_then(|value| value.as_sequence()) {
            for item in items {
                let (Some(part), Some(word_start)) = (
                    item.get("text").and_then(|value| value.as_str()),
                    item.get("start_ms").and_then(|value| value.as_u64())) else { parts.clear(); break };
                if word_start < start || parts.last().is_some_and(|(_, prev, _)| word_start < *prev) {
                    parts.clear(); break;
                }
                parts.push((part, word_start, item.get("end_ms").and_then(|value| value.as_u64())));
            }
        }
        let mut joined = String::new();
        for (index, &(part, word_start, word_end)) in parts.iter().enumerate() {
            let inferred_end = parts.get(index + 1).map(|(_, next, _)| *next)
                .or(end_ms).unwrap_or_else(|| word_start.saturating_add(500));
            let finish = word_end.unwrap_or(inferred_end);
            if finish <= word_start { words.clear(); joined.clear(); break; }
            let start_byte = joined.len();
            joined.push_str(part);
            words.push(Word { start_ms: shift(word_start), end_ms: shift(finish),
                start_byte, end_byte: joined.len() });
        }
        // Lyricsfile specifies that word text is the display source when words
        // exist; line.text is allowed to differ slightly in whitespace.
        let display = if words.is_empty() { text.to_string() } else { joined };
        lines.push(Line { at_ms: shift(start), end_ms: end_ms.map(shift), text: display, words });
    }
    lines.sort_by_key(|line| line.at_ms);
    lines
}

fn ttml_time_ms(value: &str) -> Option<u64> {
    let parts: Vec<_> = value.split(':').collect();
    let seconds = match parts.as_slice() {
        [sec] => sec.parse::<f64>().ok()?,
        [min, sec] => min.parse::<u64>().ok()? as f64 * 60.0 + sec.parse::<f64>().ok()?,
        [hour, min, sec] => hour.parse::<u64>().ok()? as f64 * 3600.0 +
            min.parse::<u64>().ok()? as f64 * 60.0 + sec.parse::<f64>().ok()?,
        _ => return None,
    };
    (seconds.is_finite() && (0.0..=86_400.0).contains(&seconds))
        .then(|| (seconds * 1000.0).round() as u64)
}

fn collect_ttml(node: &IXmlNode, text: &mut String, words: &mut Vec<Word>, depth: usize) -> Result<()> {
    if depth > 16 { return Err("TTML nesting too deep".into()); }
    let name = node.NodeName()?.to_string();
    if name == "#text" {
        text.push_str(&node.InnerText()?.to_string());
        return Ok(());
    }
    if name.rsplit(':').next() == Some("span") {
        let element: XmlElement = node.cast()?;
        if let Some(start_ms) = ttml_time_ms(&element.GetAttribute(&"begin".into())?.to_string()) {
            let part = node.InnerText()?.to_string();
            let end_ms = ttml_time_ms(&element.GetAttribute(&"end".into())?.to_string());
            let start_byte = text.len();
            text.push_str(&part);
            if let Some(end_ms) = end_ms.filter(|end| *end > start_ms) {
                words.push(Word { start_ms, end_ms, start_byte, end_byte: text.len() });
            }
            return Ok(());
        }
    }
    let children = node.ChildNodes()?;
    for i in 0..children.Length()? {
        collect_ttml(&children.Item(i)?, text, words, depth + 1)?;
    }
    Ok(())
}

fn parse_ttml(raw: &str) -> Result<Vec<Line>> {
    let doc = XmlDocument::new()?;
    doc.LoadXml(&raw.into())?;
    let nodes = doc.GetElementsByTagName(&"p".into())?;
    let mut lines = Vec::new();
    for i in 0..nodes.Length()? {
        let node = nodes.Item(i)?;
        let element: XmlElement = node.cast()?;
        let Some(start) = ttml_time_ms(&element.GetAttribute(&"begin".into())?.to_string()) else { continue };
        let end_ms = ttml_time_ms(&element.GetAttribute(&"end".into())?.to_string())
            .filter(|end| *end > start);
        let mut text = String::new();
        let mut words = Vec::new();
        collect_ttml(&node, &mut text, &mut words, 0)?;
        if !text.trim().is_empty() {
            lines.push(Line { at_ms: start, end_ms, text, words });
        }
    }
    lines.sort_by_key(|line| line.at_ms);
    Ok(lines)
}

#[derive(Default)]
struct LyricCandidates { word: Option<Vec<Line>>, line: Option<Vec<Line>> }

fn find_lrclib(song: &Song) -> Result<LyricCandidates> {
    let mut path = format!("/api/search?track_name={}&artist_name={}",
        percent_encode(&song.title), percent_encode(&song.artist));
    if !song.album.is_empty() { path.push_str(&format!("&album_name={}", percent_encode(&song.album))); }
    let (status, body) = http_get("lrclib.net", &path)?;
    if status != 200 { return Err(format!("LRCLIB returned HTTP {status}").into()); }
    let data: serde_json::Value = serde_json::from_slice(&body)?;
    let matches = data.as_array().ok_or("unexpected LRCLIB response")?;
    let expected = song.duration_ms as f64 / 1000.0;
    let mut options: Vec<_> = matches.iter().filter_map(|item| {
        let duration = item.get("duration")?.as_f64()?;
        if item.get("instrumental")?.as_bool()? { return None; }
        let has_lrc = item.get("syncedLyrics").and_then(|value| value.as_str())
            .is_some_and(|raw| !raw.is_empty());
        let has_words = item.get("hasWordSync").and_then(|value| value.as_bool()).unwrap_or(false);
        if !has_lrc && !has_words { return None; }
        let difference = (duration - expected).abs();
        (difference <= 15.0).then_some((difference - if has_words { 2.0 } else { 0.0 }, item))
    }).collect();
    options.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut result = LyricCandidates::default();
    for (_, item) in options {
        if item.get("hasWordSync").and_then(|value| value.as_bool()) == Some(true) {
            if let Some(raw) = item.get("lyricsfile").and_then(|value| value.as_str()) {
                let parsed = parse_lyricsfile(raw);
                if parsed.iter().any(|line| !line.words.is_empty()) {
                    result.word = Some(parsed);
                    break;
                }
            }
        }
        if result.line.is_none() { if let Some(raw) = item.get("syncedLyrics").and_then(|value| value.as_str()) {
            let parsed = parse_lrc(raw);
            if !parsed.is_empty() { result.line = Some(parsed); }
        } }
    }
    Ok(result)
}

fn find_better_lyrics(song: &Song) -> Result<Vec<Line>> {
    let path = format!("/getLyrics?s={}&a={}&al={}&d={}",
        percent_encode(&song.title), percent_encode(&song.artist),
        percent_encode(&song.album), (song.duration_ms + 500) / 1000);
    let (status, body) = http_get("api.betterlyrics.org", &path)?;
    if status != 200 { return Ok(Vec::new()); }
    let data: serde_json::Value = serde_json::from_slice(&body)?;
    let Some(ttml) = data.get("ttml").and_then(|value| value.as_str()) else { return Ok(Vec::new()) };
    parse_ttml(ttml)
}

fn word_timing_coverage(lines: &[Line]) -> f64 {
    let mut tokens = 0usize;
    let mut timed = 0usize;
    for line in lines {
        let count = line.text.split_whitespace().count();
        tokens += count;
        timed += line.words.iter().filter(|word| word.end_ms > word.start_ms &&
            word.end_byte <= line.text.len() && word.start_byte < word.end_byte).count().min(count);
    }
    if tokens == 0 { 0.0 } else { timed as f64 / tokens as f64 }
}

fn nonempty_line_count(lines: &[Line]) -> usize {
    lines.iter().filter(|line| !line.text.trim().is_empty()).count()
}

fn timed_span_count(lines: &[Line]) -> usize {
    lines.iter().map(|line| line.words.iter().filter(|word| word.end_ms > word.start_ms &&
        word.end_byte <= line.text.len() && word.start_byte < word.end_byte).count()).sum()
}

fn text_token_count(lines: &[Line]) -> usize {
    lines.iter().map(|line| line.text.split_whitespace().count()).sum()
}

fn choose_lyrics(lrclib: LyricCandidates, better: Vec<Line>) -> Vec<Line> {
    if let Some(word) = lrclib.word {
        // Do not trade a nearly complete track for a short, well-timed excerpt.
        let enough_lines = nonempty_line_count(&better) * 5 >= nonempty_line_count(&word) * 4;
        let better_coverage = word_timing_coverage(&better);
        let word_coverage = word_timing_coverage(&word);
        let better_has_syllables = better_coverage >= 0.9 &&
            timed_span_count(&better) * 5 >= text_token_count(&better) * 6;
        let better_has_more_detail = timed_span_count(&better) * text_token_count(&word) >
            timed_span_count(&word) * text_token_count(&better);
        if enough_lines && (better_coverage > word_coverage + 0.1 ||
            (better_has_syllables && better_has_more_detail)) {
            return better;
        }
        return word;
    }
    if word_timing_coverage(&better) > 0.0 { return better; }
    if let Some(line) = lrclib.line { return line; }
    better
}

pub(crate) fn find_lyrics(song: &Song) -> Result<Vec<Line>> {
    let better = find_better_lyrics(song).unwrap_or_default();
    // Cached Better Lyrics timing is the first choice. A complete result
    // avoids a second network lookup before the first line can appear.
    if word_timing_coverage(&better) >= 0.9 { return Ok(better); }
    let lrclib = find_lrclib(song).unwrap_or_default();
    Ok(choose_lyrics(lrclib, better))
}

fn active_line(lines: &[Line], position_ms: u64) -> Option<&str> {
    let n = lines.partition_point(|line| line.at_ms <= position_ms);
    n.checked_sub(1).map(|i| lines[i].text.as_str())
}

pub(crate) fn active_line_window(lines: &[Line], position_ms: u64, song_duration_ms: u64)
    -> Option<(&Line, u64, u64)> {
    let n = lines.partition_point(|line| line.at_ms <= position_ms);
    let i = n.checked_sub(1)?;
    let start = lines[i].at_ms;
    let next = lines[n..].iter().find(|line| line.at_ms > start)
        .map(|line| line.at_ms).unwrap_or(song_duration_ms).max(start + 1);
    let explicit_end = lines[i].end_ms.filter(|end| *end > start);
    let end = explicit_end.map_or(next, |end| end.min(next));
    let hold = (1500 + lines[i].text.split_whitespace().count() as u64 * 550).clamp(5000, 9000);
    let visible_end = if explicit_end.is_some() || next - start <= 10_000 { end }
        else { end.min(start.saturating_add(hold)) };
    Some((&lines[i], start, visible_end))
}

// Windows reports Position as a snapshot taken at LastUpdatedTime. Advance that
// snapshot while playing; otherwise a lyric can remain on screen indefinitely.
fn current_position_ms(position_100ns: i64, start_100ns: i64, duration_ms: u64,
    updated_100ns: i64, now_100ns: i64, playing: bool) -> u64 {
    let base = (position_100ns - start_100ns).max(0) as u64 / 10_000;
    let age_ms = if playing && updated_100ns > 0 {
        (now_100ns - updated_100ns).clamp(0, 3_600_000_000) as u64 / 10_000
    } else { 0 };
    base.saturating_add(age_ms).min(duration_ms)
}

fn windows_now_100ns() -> i64 {
    const UNIX_TO_WINDOWS_100NS: i64 = 116_444_736_000_000_000;
    let Ok(now) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) else { return 0 };
    UNIX_TO_WINDOWS_100NS.saturating_add((now.as_secs() as i64).saturating_mul(10_000_000))
        .saturating_add(now.subsec_nanos() as i64 / 100)
}

pub(crate) fn tick(manager: &Manager) -> Result<Option<(Song, u64, bool)>> {
    let sessions = manager.GetSessions()?;
    for i in 0..sessions.Size()? {
        let session = sessions.GetAt(i)?;
        if !session.SourceAppUserModelId().map(|id| pear_id(&id.to_string())).unwrap_or(false) { continue; }
        let props = session.TryGetMediaPropertiesAsync()?.join()?;
        let timeline = session.GetTimelineProperties()?;
        let start = timeline.StartTime()?.Duration;
        let end = timeline.EndTime()?.Duration;
        let pos = timeline.Position()?.Duration;
        let updated = timeline.LastUpdatedTime()?.UniversalTime;
        let duration_ms = ((end - start).max(0) / 10_000) as u64;
        let playing = session.GetPlaybackInfo()?.PlaybackStatus()? == PlaybackStatus::Playing;
        let position_ms = current_position_ms(pos, start, duration_ms, updated, windows_now_100ns(), playing);
        let song = Song { title: props.Title()?.to_string(), artist: props.Artist()?.to_string(),
            album: props.AlbumTitle().map(|x| x.to_string()).unwrap_or_default(), duration_ms };
        return Ok(Some((song, position_ms, playing)));
    }
    Ok(None)
}

pub(crate) fn run_console() -> Result<()> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()?; }
    println!("Watching Pear Desktop media session. Press Ctrl+C to stop.");
    let mut current: Option<Song> = None;
    let mut lyrics = Vec::new();
    let mut last_line = String::new();
    let mut last_error = String::new();
    let mut manager: Option<Manager> = None;
    loop {
        let mut wait = Duration::from_millis(250);
        let snapshot = (|| -> Result<_> {
            if manager.is_none() { manager = Some(Manager::RequestAsync()?.join()?); }
            tick(manager.as_ref().unwrap())
        })();
        match snapshot {
            Ok(Some((song, position, playing))) if !song.title.is_empty() => {
                last_error.clear();
                if current.as_ref() != Some(&song) {
                    println!("\n{} — {}", song.title, song.artist);
                    lyrics = match find_lyrics(&song) {
                        Ok(lines) => lines,
                        Err(error) => { eprintln!("Lyrics lookup: {error}"); Vec::new() }
                    };
                    if lyrics.is_empty() { println!("No synchronized lyrics found."); }
                    current = Some(song);
                    last_line.clear();
                }
                let line = if playing { active_line(&lyrics, position).unwrap_or("") } else { "" };
                if line != last_line {
                    if !line.is_empty() { println!("{:02}:{:02}  {}", position / 60_000, position / 1000 % 60, line); }
                    last_line = line.to_string();
                }
            }
            Ok(_) => { last_error.clear(); if current.take().is_some() { println!("Pear media session unavailable."); } }
            Err(error) => {
                manager = None;
                let message = error.to_string();
                if message != last_error { eprintln!("Media session: {message}"); last_error = message; }
                current = None;
                wait = Duration::from_secs(3);
            }
        }
        std::thread::sleep(wait);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timed_lines_handle_gaps_and_seeks() {
        let lines = parse_lrc("[00:01.50]first\n[00:03.00]second\n[bad]ignore\n");
        assert_eq!(active_line(&lines, 1000), None);
        assert_eq!(active_line(&lines, 1500), Some("first"));
        assert_eq!(active_line(&lines, 3100), Some("second"));
        assert_eq!(active_line(&lines, 1800), Some("first"));
    }

    #[test]
    fn advances_snapshot_only_while_playing() {
        let updated = 120_000_000;
        assert_eq!(current_position_ms(30_000_000, 0, 20_000, updated, updated + 20_000_000, true), 5_000);
        assert_eq!(current_position_ms(30_000_000, 0, 20_000, updated, updated + 20_000_000, false), 3_000);
        assert_eq!(current_position_ms(30_000_000, 0, 4_000, updated, updated + 20_000_000, true), 4_000);
    }

    #[test]
    fn line_window_survives_seeks_and_final_line() {
        let lines = parse_lrc("[00:01.50]first\n[00:03.00]second\n");
        assert_eq!(active_line_window(&lines, 1000, 5000), None);
        assert_eq!(active_line_window(&lines, 2500, 5000).map(|(line, a, b)| (line.text.as_str(), a, b)),
            Some(("first", 1500, 3000)));
        assert_eq!(active_line_window(&lines, 4000, 5000).map(|(line, a, b)| (line.text.as_str(), a, b)),
            Some(("second", 3000, 5000)));
        assert_eq!(active_line_window(&lines, 1700, 5000).map(|(line, a, b)| (line.text.as_str(), a, b)),
            Some(("first", 1500, 3000)));
    }

    #[test]
    fn empty_marker_and_long_outro_end_the_lyric() {
        let lines = parse_lrc("[00:01.00]first\n[00:04.00]\n[00:12.00]second\n");
        assert_eq!(active_line_window(&lines, 3000, 30_000).unwrap().2, 4000);
        assert!(active_line_window(&lines, 5000, 30_000).unwrap().0.text.is_empty());
        assert_eq!(active_line_window(&lines, 20_000, 30_000).unwrap().2, 17_000);
    }

    #[test]
    fn lyricsfile_word_times_and_offsets_are_preserved() {
        let raw = "lines:\n  - text: 'one two'\n    start_ms: 1000\n    end_ms: 3000\n    words:\n      - text: 'one '\n        start_ms: 1000\n        end_ms: 1800\n      - text: 'two'\n        start_ms: 2000\n        end_ms: 3000\n";
        let lines = parse_lyricsfile(raw);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].words[0].end_byte, 4);
        assert_eq!(lines[0].words[1].start_ms, 2000);
    }

    #[test]
    fn optional_word_ends_and_global_offsets_keep_word_sync() {
        let raw = "metadata:\n  offset_ms: 250\nlines:\n  - text: 'red blue'\n    start_ms: 1000\n    end_ms: 3000\n    words:\n      - text: 'red '\n        start_ms: 1000\n      - text: 'blue'\n        start_ms: 1900\n";
        let lines = parse_lyricsfile(raw);
        assert_eq!(lines[0].at_ms, 1250);
        assert_eq!(lines[0].words[0].end_ms, 2150);
        assert_eq!(lines[0].words[1].end_ms, 3250);
        assert_eq!(lines[0].text, "red blue");
    }

    #[test]
    fn word_text_is_display_source_and_lrc_offset_is_applied() {
        let raw = "lines:\n  - text: 'red  blue'\n    start_ms: 1000\n    words:\n      - text: 'red '\n        start_ms: 1000\n        end_ms: 1500\n      - text: 'blue'\n        start_ms: 1600\n        end_ms: 2200\n";
        let lines = parse_lyricsfile(raw);
        assert_eq!(lines[0].text, "red blue");
        assert_eq!(lines[0].words.len(), 2);
        assert_eq!(parse_lrc("[offset:250]\n[00:01.00]first\n")[0].at_ms, 1250);
    }

    #[test]
    fn better_ttml_preserves_inter_span_spaces_and_timing() {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap(); }
        let raw = "<tt xmlns='http://www.w3.org/ns/ttml'><body><div><p begin='00:00:01.000' end='00:00:03.000'><span begin='00:00:01.000' end='00:00:01.500'>red</span> <span begin='00:00:01.500' end='00:00:03.000'>blue</span></p></div></body></tt>";
        let lines = parse_ttml(raw).unwrap();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "red blue");
        assert_eq!(lines[0].words.len(), 2);
        assert_eq!(lines[0].words[1].start_byte, 4);
        assert_eq!(lines[0].words[1].end_ms, 3000);
        assert_eq!(ttml_time_ms("1:16.656"), Some(76_656));
    }

    #[test]
    fn word_timing_outranks_line_timing_across_providers() {
        let line = parse_lrc("[00:01.00]line");
        let better_word = vec![Line { at_ms: 1000, end_ms: Some(2000), text: "word".into(),
            words: vec![Word { start_ms: 1000, end_ms: 2000, start_byte: 0, end_byte: 4 }] }];
        assert_eq!(choose_lyrics(LyricCandidates { word: None, line: Some(line.clone()) },
            better_word.clone()), better_word);
        assert_eq!(choose_lyrics(LyricCandidates { word: None, line: Some(line.clone()) },
            Vec::new()), line);
    }

    #[test]
    fn better_word_coverage_can_replace_sparse_lrclib_timing() {
        let sparse = vec![Line { at_ms: 1000, end_ms: Some(3000), text: "one two three".into(),
            words: vec![Word { start_ms: 1000, end_ms: 3000, start_byte: 0, end_byte: 13 }] }];
        let precise = vec![Line { at_ms: 1000, end_ms: Some(3000), text: "one two three".into(),
            words: vec![Word { start_ms: 1000, end_ms: 1600, start_byte: 0, end_byte: 3 },
                Word { start_ms: 1600, end_ms: 2200, start_byte: 4, end_byte: 7 },
                Word { start_ms: 2200, end_ms: 3000, start_byte: 8, end_byte: 13 }] }];
        assert_eq!(word_timing_coverage(&sparse), 1.0 / 3.0);
        assert_eq!(choose_lyrics(LyricCandidates { word: Some(sparse.clone()), line: None },
            precise.clone()), precise);
        assert_eq!(choose_lyrics(LyricCandidates { word: Some(sparse.clone()), line: None },
            Vec::new()), sparse);
    }

    #[test]
    fn short_word_timed_excerpt_does_not_replace_full_track() {
        let full = (0..5).map(|i| Line { at_ms: i * 1000, end_ms: None,
            text: "one two three".into(),
            words: vec![Word { start_ms: i * 1000, end_ms: i * 1000 + 500,
                start_byte: 0, end_byte: 3 }] }).collect::<Vec<_>>();
        let excerpt = vec![Line { at_ms: 1000, end_ms: None, text: "one two three".into(),
            words: vec![Word { start_ms: 1000, end_ms: 1300, start_byte: 0, end_byte: 3 },
                Word { start_ms: 1300, end_ms: 1600, start_byte: 4, end_byte: 7 },
                Word { start_ms: 1600, end_ms: 1900, start_byte: 8, end_byte: 13 }] }];
        assert_eq!(choose_lyrics(LyricCandidates { word: Some(full.clone()), line: None },
            excerpt), full);
    }

    #[test]
    fn complete_syllable_timing_can_outrank_complete_word_timing() {
        let word = vec![Line { at_ms: 1000, end_ms: Some(3000), text: "hello there".into(),
            words: vec![Word { start_ms: 1000, end_ms: 2000, start_byte: 0, end_byte: 5 },
                Word { start_ms: 2000, end_ms: 3000, start_byte: 6, end_byte: 11 }] }];
        let syllable = vec![Line { at_ms: 1000, end_ms: Some(3000), text: "hello there".into(),
            words: vec![Word { start_ms: 1000, end_ms: 1500, start_byte: 0, end_byte: 3 },
                Word { start_ms: 1500, end_ms: 2000, start_byte: 3, end_byte: 5 },
                Word { start_ms: 2000, end_ms: 3000, start_byte: 6, end_byte: 11 }] }];
        assert_eq!(choose_lyrics(LyricCandidates { word: Some(word), line: None },
            syllable.clone()), syllable);
    }
}
