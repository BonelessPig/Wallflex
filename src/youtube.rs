//! `YouTube` links: what was copied from a browser, as the video or
//! playlist it means, and the addresses the widget needs from it.

use std::fmt;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// Where videos are embedded from: `YouTube`'s own player, in the mode
/// that sets no tracking cookies until something plays.
const EMBED: &str = "https://www.youtube-nocookie.com/embed/";
/// Longest video or playlist id accepted (video ids have 11 characters,
/// playlist ids up to about 41).
const MAX_ID: usize = 64;
/// Seconds in a minute, and minutes in an hour.
const SIXTY: u32 = 60;

/// The last link pasted, kept in a file next to the config.
#[derive(Deserialize, Serialize)]
struct Remembered {
    /// The link.
    link: String,
    /// The config's link at the time (empty: none).
    config: String,
}

/// What the widget should play: the link last pasted, unless the
/// `config`'s link has changed since, which then wins.
pub fn recall(path: &Path, config: Option<&Link>) -> Option<Link> {
    let pasted = std::fs::read(path)
        .ok()
        .and_then(|text| serde_json::from_slice::<Remembered>(&text).ok())
        .filter(|saved| saved.config == written(config))
        .and_then(|saved| Link::parse(&saved.link));
    pasted.or_else(|| config.cloned())
}

/// Keeps a pasted `link` for [`recall`].
///
/// # Errors
///
/// When the file can't be written.
pub fn remember(
    path: &Path,
    link: &Link,
    config: Option<&Link>,
) -> io::Result<()> {
    let saved = Remembered {
        link: link.to_string(),
        config: written(config),
    };
    std::fs::write(path, serde_json::to_vec_pretty(&saved)?)
}

/// A link as text; empty for none.
fn written(link: Option<&Link>) -> String {
    link.map(Link::to_string).unwrap_or_default()
}

/// A video, a playlist, or a video in a playlist.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Link {
    /// The video's id. `None` starts a playlist at its first video.
    video: Option<String>,
    /// The playlist's id.
    list: Option<String>,
    /// Seconds into the video to start at.
    start: Option<u32>,
}

impl Link {
    /// Reads a link as `YouTube`'s address bar and Share button write
    /// it. `None` if it isn't a link to a video or playlist.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let rest = strip_prefix_ignore_case(text, "https://")
            .or_else(|| strip_prefix_ignore_case(text, "http://"))
            .unwrap_or(text);
        let rest = rest.split('#').next()?;
        let (address, query) = rest.split_once('?').unwrap_or((rest, ""));
        let (host, path) = address.split_once('/')?;
        let host = host.to_ascii_lowercase();
        let mut parts = path.split('/').filter(|part| !part.is_empty());
        let (first, second) = (parts.next(), parts.next());
        let video = match host.as_str() {
            "youtu.be" => first,
            "youtube.com"
            | "www.youtube.com"
            | "m.youtube.com"
            | "music.youtube.com"
            | "www.youtube-nocookie.com" => match first {
                Some("watch") => value_of(query, "v"),
                Some("shorts" | "live" | "embed" | "v") => second,
                Some("playlist") => None,
                _ => return None,
            },
            _ => return None,
        };
        // "videoseries" is how an embedded playlist fills the gap.
        let video = video.filter(|id| *id != "videoseries");
        if video.is_some_and(|id| !is_id(id)) {
            return None;
        }
        let list = value_of(query, "list").filter(|id| is_id(id));
        if video.is_none() && list.is_none() {
            return None;
        }
        Some(Self {
            video: video.map(str::to_owned),
            list: list.map(str::to_owned),
            start: value_of(query, "t")
                .or_else(|| value_of(query, "start"))
                .and_then(seconds)
                .filter(|&seconds| seconds > 0),
        })
    }

    /// The address of the embedded player, playing as soon as it loads.
    pub fn embed_url(&self) -> String {
        let video = self.video.as_deref().unwrap_or("videoseries");
        // No full-screen button: the widget can't fill the screen.
        let mut url =
            format!("{EMBED}{video}?autoplay=1&fs=0&playsinline=1&rel=0");
        if let Some(list) = &self.list {
            url.push_str("&list=");
            url.push_str(list);
        }
        if let Some(start) = self.start {
            url.push_str("&start=");
            url.push_str(&start.to_string());
        }
        url
    }

    /// The video's still picture; `None` for a whole playlist.
    pub fn thumbnail_url(&self) -> Option<String> {
        self.video
            .as_ref()
            .map(|id| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"))
    }
}

impl fmt::Display for Link {
    /// The link as `YouTube` writes it; [`Link::parse`] reads it back.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let list = self.list.as_deref();
        match (&self.video, list) {
            (Some(video), None) => {
                write!(f, "https://www.youtube.com/watch?v={video}")?;
            }
            (Some(video), Some(list)) => write!(
                f,
                "https://www.youtube.com/watch?v={video}&list={list}"
            )?,
            (None, list) => write!(
                f,
                "https://www.youtube.com/playlist?list={}",
                list.unwrap_or_default()
            )?,
        }
        match self.start {
            Some(start) => write!(f, "&t={start}"),
            None => Ok(()),
        }
    }
}

/// Whether `text` could be a video or playlist id. This is all that ever
/// goes into an address, so nothing else can be smuggled in.
fn is_id(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= MAX_ID
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The value of `name` in a query string.
fn value_of<'a>(query: &'a str, name: &str) -> Option<&'a str> {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find_map(|(key, value)| (key == name).then_some(value))
}

/// A start time: `90`, `90s` or `1h2m3s`.
fn seconds(text: &str) -> Option<u32> {
    if let Ok(plain) = text.parse() {
        return Some(plain);
    }
    let mut total = 0_u32;
    let mut number = String::new();
    for c in text.chars() {
        let unit = match c {
            '0'..='9' => {
                number.push(c);
                continue;
            }
            'h' => SIXTY.checked_mul(SIXTY)?,
            'm' => SIXTY,
            's' => 1,
            _ => return None,
        };
        let value: u32 = number.parse().ok()?;
        total = total.checked_add(value.checked_mul(unit)?)?;
        number.clear();
    }
    number.is_empty().then_some(total)
}

/// `text` without `prefix`, whatever its case.
fn strip_prefix_ignore_case<'a>(
    text: &'a str,
    prefix: &str,
) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| text.get(prefix.len()..))
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::{Link, recall, remember, seconds};

    /// The link `text` is read as, written back out.
    fn read(text: &str) -> Option<String> {
        Link::parse(text).map(|link| link.to_string())
    }

    #[test]
    fn reads_every_kind_of_video_link() {
        let plain = "https://www.youtube.com/watch?v=aqz-KE-bpKQ";
        for text in [
            plain,
            "  https://youtu.be/aqz-KE-bpKQ?si=abc123 \r\n",
            "HTTPS://YouTu.be/aqz-KE-bpKQ",
            "youtube.com/watch?app=desktop&v=aqz-KE-bpKQ",
            "https://m.youtube.com/watch?v=aqz-KE-bpKQ#top",
            "https://music.youtube.com/watch?v=aqz-KE-bpKQ",
            "https://www.youtube.com/shorts/aqz-KE-bpKQ",
            "https://www.youtube.com/live/aqz-KE-bpKQ?feature=share",
            "https://www.youtube.com/embed/aqz-KE-bpKQ",
        ] {
            assert_eq!(read(text).as_deref(), Some(plain), "{text}");
        }
    }

    #[test]
    fn reads_playlists_and_start_times() {
        for text in [
            "https://www.youtube.com/playlist?list=PL123_a",
            "https://www.youtube.com/watch?v=aqz-KE-bpKQ&list=PL123_a",
            "https://www.youtube.com/watch?v=aqz-KE-bpKQ&t=90",
        ] {
            assert_eq!(read(text).as_deref(), Some(text));
        }
        assert_eq!(seconds("90s"), Some(90));
        assert_eq!(seconds("1h2m3s"), Some(3723));
        assert_eq!(seconds("5m"), Some(300));
        assert_eq!(seconds("5x"), None);
        assert_eq!(seconds("99999999h"), None);
    }

    #[test]
    fn refuses_anything_else() {
        for text in [
            "",
            "hello",
            "https://example.com/watch?v=aqz-KE-bpKQ",
            "https://youtube.com.example.com/watch?v=aqz-KE-bpKQ",
            "https://www.youtube.com/",
            "https://www.youtube.com/@someone",
            "https://www.youtube.com/watch",
            "https://www.youtube.com/watch?v=a\"><script>",
            "https://youtu.be/",
        ] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn remembers_the_last_link_until_the_config_changes() {
        let name = format!("wallflex-youtube-{}.json", std::process::id());
        let path = std::env::temp_dir().join(name);
        let [first, second, pasted] = ["a", "b", "c"]
            .map(|id| Link::parse(&format!("youtu.be/{id}")).unwrap());
        assert_eq!(recall(&path, Some(&first)), Some(first.clone()));
        assert_eq!(recall(&path, None), None);
        remember(&path, &pasted, Some(&first)).unwrap();
        assert_eq!(recall(&path, Some(&first)), Some(pasted));
        assert_eq!(recall(&path, Some(&second)), Some(second));
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn builds_addresses() {
        let link = Link::parse("https://youtu.be/abc?list=PL1&t=5").unwrap();
        assert_eq!(
            link.embed_url(),
            "https://www.youtube-nocookie.com/embed/abc?autoplay=1&fs=0\
             &playsinline=1&rel=0&list=PL1&start=5"
        );
        assert_eq!(
            link.thumbnail_url().as_deref(),
            Some("https://i.ytimg.com/vi/abc/hqdefault.jpg")
        );
        let list = Link::parse("youtube.com/playlist?list=PL1").unwrap();
        assert!(list.embed_url().contains("/embed/videoseries?"));
        assert_eq!(list.thumbnail_url(), None);
    }
}
