//! What the TV can show: a `YouTube` link, a Twitch or Kick channel, or
//! any other website. Also the list of channels its dial goes through,
//! and what it was last tuned to.

use std::fmt::{self, Write};
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::logo::{Card, Logo};
use crate::player::{self, VOLUME_MAX, is_address};
use crate::youtube::Link;

/// The volume until the dial is first turned.
const DEFAULT_VOLUME: u8 = 50;
/// The page Twitch's embedded player is told it's on: the player's own.
const TWITCH_PARENT: &str = "player.wallflex";
/// Longest Twitch or Kick channel name, or video number.
const MAX_NAME: usize = 40;
/// First parts of Twitch addresses that aren't channels.
const TWITCH_PAGES: [&str; 10] = [
    "directory",
    "downloads",
    "drops",
    "jobs",
    "login",
    "p",
    "search",
    "settings",
    "subscriptions",
    "wallet",
];
/// First parts of Kick addresses that aren't channels.
const KICK_PAGES: [&str; 8] = [
    "auth",
    "browse",
    "categories",
    "category",
    "dashboard",
    "following",
    "search",
    "settings",
];

/// The music services' websites: host, logo and name.
const MUSIC: [(&str, Logo, &str); 3] = [
    ("spotify.com", Logo::Spotify, "Spotify"),
    ("music.apple.com", Logo::AppleMusic, "Apple Music"),
    ("soundcloud.com", Logo::Soundcloud, "SoundCloud"),
];

/// Where `YouTube` sends links to other websites through.
const REDIRECT: &str = "https://www.youtube.com/redirect?";

/// How [`Source::Mirror`], [`Source::Camera`] and [`Source::Weather`] are
/// written.
const OWN: (&str, &str, &str) =
    ("wallflex:mirror", "wallflex:camera", "wallflex:weather");

/// `YouTube`'s own website, whose front page the browse button opens.
pub const YOUTUBE: &str = "https://www.youtube.com/";

/// The page of `YouTube`'s results for `text`.
pub fn search_url(text: &str) -> String {
    let mut url = format!("{YOUTUBE}results?search_query=");
    for byte in text.trim().bytes() {
        if byte.is_ascii_alphanumeric() {
            url.push(char::from(byte));
        } else {
            // Writing to a string can't fail.
            let _ = write!(url, "%{byte:02X}");
        }
    }
    url
}

/// `YouTube` TV, the live television service.
const YOUTUBE_TV: &str = "https://tv.youtube.com/";
/// How the path of one of its streams starts.
const STREAM: &str = "watch/";

/// Where a page of `YouTube`'s own websites is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// On the page of this video.
    Video(Source),
    /// Among videos to choose from.
    Shelf,
    /// Among `YouTube` TV's streams to choose from.
    Streams,
    /// Watching the stream at this address there.
    Stream(String),
}

impl Place {
    /// What's at `url`; `None` if it isn't on `YouTube`'s websites.
    pub fn of(url: &str) -> Option<Self> {
        if let Some(path) = url.strip_prefix(YOUTUBE_TV) {
            return Some(if path.starts_with(STREAM) {
                Self::Stream(url.to_owned())
            } else {
                Self::Streams
            });
        }
        let path = url.strip_prefix(YOUTUBE)?;
        let video = ["watch", "shorts/", "live/"]
            .iter()
            .any(|start| path.starts_with(start));
        let video = video.then(|| Link::parse(url)).flatten();
        Some(
            video
                .map_or(Self::Shelf, |link| Self::Video(Source::Youtube(link))),
        )
    }
}

/// What to do with a link that was clicked on the TV.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Follow {
    /// Show this instead.
    Watch(Source),
    /// Show the page of what's on, at this address: the video on its own
    /// website, say, if its owner doesn't let it play elsewhere.
    Page(String),
    /// Leave it to the browser: it's another website's.
    Browser,
}

/// Something to watch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// A `YouTube` video or playlist.
    Youtube(Link),
    /// A Twitch channel, by name.
    Twitch(String),
    /// A recorded Twitch video, by number.
    TwitchVideo(String),
    /// A Kick channel, by name.
    Kick(String),
    /// Any other page, shown as the website itself.
    Site(String),
    /// Whatever another TV shows.
    Mirror,
    /// The PC's camera, while the camera widget is on.
    Camera,
    /// The forecast, which Wallflex draws itself: it needs no player.
    Weather,
}

impl Source {
    /// Reads a link as copied from a browser. `None` if it isn't one
    /// that can be shown.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        if text == OWN.0 {
            return Some(Self::Mirror);
        }
        if text == OWN.1 {
            return Some(Self::Camera);
        }
        if text == OWN.2 {
            return Some(Self::Weather);
        }
        if let Some(link) = Link::parse(text) {
            return Some(Self::Youtube(link));
        }
        let (scheme, rest) = match text.split_once("://") {
            Some((scheme, rest)) => (Some(scheme), rest),
            None => (None, text),
        };
        let web = |scheme: &str| {
            scheme.eq_ignore_ascii_case("https")
                || scheme.eq_ignore_ascii_case("http")
        };
        if scheme.is_some_and(|scheme| !web(scheme)) {
            return None;
        }
        if is_youtube_home(rest) {
            return Some(Self::Site(YOUTUBE.to_owned()));
        }
        if let Some(known) = known_site(rest) {
            return Some(known);
        }
        // A bare word could be anything, so other sites need the scheme.
        scheme?;
        let address = format!("https://{rest}");
        // The camera has a switch, which a link mustn't get round.
        (is_address(&address) && address != player::CAMERA)
            .then_some(Self::Site(address))
    }

    /// Whether it's `YouTube` itself: its front page, to choose a video.
    pub fn is_youtube(&self) -> bool {
        matches!(self, Self::Site(url) if url == YOUTUBE)
    }

    /// Whether it's a music service's website, which plays nothing until
    /// something is picked there.
    pub fn is_music(&self) -> bool {
        matches!(self, Self::Site(url) if music_site(url).is_some())
    }

    /// Whose logo stands for it, on a channel called `name`.
    pub fn logo(&self, name: &str) -> Logo {
        match self {
            Self::Youtube(_) => Logo::Youtube,
            Self::Twitch(_) | Self::TwitchVideo(_) => Logo::Twitch,
            Self::Kick(_) => Logo::Kick,
            Self::Mirror => Logo::Mirror,
            Self::Camera => Logo::Camera,
            Self::Weather => Logo::Weather,
            Self::Site(url) => {
                let is = |site| is_on(url, site);
                if let Some((_, logo, _)) = music_site(url) {
                    *logo
                } else if is("youtube.com") {
                    Logo::Youtube
                } else if is("twitch.tv") {
                    Logo::Twitch
                } else if is("kick.com") {
                    Logo::Kick
                } else {
                    Logo::Letter(initial(name))
                }
            }
        }
    }

    /// Whether it's the same as `other`, wherever a video starts.
    pub fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Youtube(a), Self::Youtube(b)) if a.is_same_video(b) => true,
            _ => self == other,
        }
    }

    /// What to do with the link to `url`, clicked while this is on.
    pub fn follow(&self, url: &str) -> Follow {
        let Some(next) = Self::parse(url) else {
            return Follow::Browser;
        };
        // `YouTube`'s pages for choosing a video are shown, not kept.
        if Place::of(url) == Some(Place::Shelf) {
            let leaves = url.starts_with(REDIRECT) || !is_address(url);
            return if leaves {
                Follow::Browser
            } else {
                Follow::Page(url.to_owned())
            };
        }
        // Sites open adverts this way.
        if matches!(next, Self::Site(_)) && self.label() != next.label() {
            return Follow::Browser;
        }
        let same = self.is_same(&next);
        if same && is_address(url) {
            Follow::Page(url.to_owned())
        } else {
            Follow::Watch(next)
        }
    }

    /// The address the player opens. A mirror has none of its own, only the
    /// other TV's, and the weather needs none.
    pub fn play_url(&self) -> String {
        match self {
            Self::Youtube(link) => link.embed_url(),
            Self::Twitch(name) => twitch_url("channel", name),
            Self::TwitchVideo(id) => twitch_url("video", id),
            Self::Kick(name) => {
                format!("https://player.kick.com/{name}?autoplay=true")
            }
            Self::Site(url) => url.clone(),
            Self::Camera => player::CAMERA.to_owned(),
            Self::Mirror | Self::Weather => String::new(),
        }
    }

    /// The still picture to show before it plays, if it has one.
    pub fn thumbnail_url(&self) -> Option<String> {
        match self {
            Self::Youtube(link) => link.thumbnail_url(),
            _ => None,
        }
    }

    /// Whether signing in could matter. `YouTube`'s embedded player
    /// ignores it.
    pub fn has_sign_in(&self) -> bool {
        !matches!(
            self,
            Self::Youtube(_) | Self::Mirror | Self::Camera | Self::Weather
        )
    }

    /// What to call it when it has no name of its own.
    pub fn label(&self) -> String {
        match self {
            Self::Youtube(_) => "YouTube".to_owned(),
            Self::Twitch(name) | Self::Kick(name) => name.clone(),
            Self::TwitchVideo(_) => "Twitch video".to_owned(),
            Self::Mirror => "Mirror".to_owned(),
            Self::Camera => "Security camera".to_owned(),
            Self::Weather => "Weather".to_owned(),
            Self::Site(_) if self.is_youtube() => "YouTube".to_owned(),
            Self::Site(url) => {
                if let Some((.., name)) = music_site(url) {
                    return (*name).to_owned();
                }
                let host = host(url);
                host.strip_prefix("www.").unwrap_or(host).to_owned()
            }
        }
    }
}

impl fmt::Display for Source {
    /// Its page's address; [`Source::parse`] reads it back.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Youtube(link) => link.fmt(f),
            Self::Twitch(name) => write!(f, "https://www.twitch.tv/{name}"),
            Self::TwitchVideo(id) => {
                write!(f, "https://www.twitch.tv/videos/{id}")
            }
            Self::Kick(name) => write!(f, "https://kick.com/{name}"),
            Self::Site(url) => f.write_str(url),
            Self::Mirror => f.write_str(OWN.0),
            Self::Camera => f.write_str(OWN.1),
            Self::Weather => f.write_str(OWN.2),
        }
    }
}

/// The first letter of `name`, as a capital.
fn initial(name: &str) -> char {
    let letter = name.chars().find(|c| c.is_alphanumeric());
    let upper = letter.and_then(|c| c.to_uppercase().next());
    upper.unwrap_or('?')
}

/// The host in a website's address.
fn host(url: &str) -> &str {
    let rest = url.strip_prefix("https://").unwrap_or(url);
    rest.split(['/', '?', '#']).next().unwrap_or_default()
}

/// Whether the address `url` is on `site` or a part of it.
fn is_on(url: &str, site: &str) -> bool {
    host(url)
        .strip_suffix(site)
        .is_some_and(|sub| sub.is_empty() || sub.ends_with('.'))
}

/// The music service whose website `url` is on.
fn music_site(
    url: &str,
) -> Option<&'static (&'static str, Logo, &'static str)> {
    MUSIC.iter().find(|(site, ..)| is_on(url, site))
}

/// Whether an address without its scheme is `YouTube`'s front page.
fn is_youtube_home(address: &str) -> bool {
    let (address, _) = address.split_once(['?', '#']).unwrap_or((address, ""));
    let host = address.strip_suffix('/').unwrap_or(address);
    ["www.youtube.com", "youtube.com", "m.youtube.com"]
        .iter()
        .any(|home| host.eq_ignore_ascii_case(home))
}

/// A Twitch or Kick channel or video that has a player of its own, from
/// an address without its scheme.
fn known_site(address: &str) -> Option<Source> {
    let path = address.split(['?', '#']).next()?;
    let mut parts = path.split('/').filter(|part| !part.is_empty());
    let host = parts.next()?.to_ascii_lowercase();
    let first = parts.next()?;
    let second = parts.next();
    if parts.next().is_some() {
        return None;
    }
    let channel = |pages: &[&str]| {
        let name = first.to_ascii_lowercase();
        let ok = second.is_none()
            && is_name(first)
            && !pages.contains(&name.as_str());
        ok.then(|| first.to_owned())
    };
    match host.as_str() {
        "twitch.tv" | "www.twitch.tv" | "m.twitch.tv" => {
            if first == "videos" {
                let id = second?;
                let digits = id.bytes().all(|b| b.is_ascii_digit());
                return (digits && is_name(id))
                    .then(|| Source::TwitchVideo(id.to_owned()));
            }
            channel(&TWITCH_PAGES).map(Source::Twitch)
        }
        "kick.com" | "www.kick.com" => channel(&KICK_PAGES).map(Source::Kick),
        _ => None,
    }
}

/// Whether `text` could be a channel's name: only this goes into the
/// embedded players' addresses.
fn is_name(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= MAX_NAME
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The address of Twitch's embedded player.
fn twitch_url(kind: &str, id: &str) -> String {
    format!(
        "https://player.twitch.tv/?{kind}={id}&parent={TWITCH_PARENT}\
         &autoplay=true&muted=false"
    )
}

/// One place on the channel dial.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Channel {
    /// What to call it.
    pub name: String,
    /// What's on it.
    pub source: Source,
}

impl Channel {
    /// What to show when changing to it, as channel `title`.
    pub fn card(&self, title: String) -> Card {
        Card {
            logo: self.source.logo(&self.name),
            title,
        }
    }
}

/// What a TV is set to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tuned {
    /// What the play button plays.
    pub source: Option<Source>,
    /// The volume, 0 to [`VOLUME_MAX`].
    pub volume: u8,
    /// It was turned off with its power button.
    pub off: bool,
}

/// What every TV is set to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tunings {
    /// A TV that hasn't been here before.
    pub usual: Tuned,
    /// The others, by place.
    pub places: Vec<(String, Tuned)>,
}

impl Default for Tunings {
    fn default() -> Self {
        Self {
            usual: Tuned {
                source: None,
                volume: DEFAULT_VOLUME,
                off: false,
            },
            places: Vec::new(),
        }
    }
}

impl Tunings {
    /// What the TV at `place` is set to.
    pub fn of(&self, place: &str) -> &Tuned {
        let known = self.places.iter().find(|(name, _)| name == place);
        known.map_or(&self.usual, |(_, tuned)| tuned)
    }

    /// Notes what the TV at `place` is set to.
    pub fn set(&mut self, place: &str, tuned: Tuned) {
        self.places.retain(|(name, _)| name != place);
        self.places.push((place.to_owned(), tuned));
    }
}

/// What the config says to show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lineup {
    /// The link to start with.
    pub link: Option<Source>,
    /// The channels, in the dial's order.
    pub channels: Vec<Channel>,
}

/// What the TVs were set to, as kept in a file next to the config.
#[derive(Deserialize, Serialize)]
struct Remembered {
    /// The config's link at the time (empty: none).
    config: String,
    /// A TV that hasn't been here before; all of them, in files written
    /// before each had its own.
    #[serde(flatten)]
    usual: RememberedTv,
    /// Each TV.
    #[serde(default)]
    tvs: Vec<RememberedTv>,
}

/// What one TV was set to.
#[derive(Deserialize, Serialize)]
struct RememberedTv {
    /// Where it is: its monitor's name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    place: String,
    /// The link (empty: none).
    link: String,
    /// It was one of the channels.
    #[serde(default)]
    channel: bool,
    /// The volume.
    #[serde(default = "default_volume")]
    volume: u8,
    /// It was turned off.
    #[serde(default)]
    off: bool,
}

/// The volume for files written before it was kept.
fn default_volume() -> u8 {
    DEFAULT_VOLUME
}

impl Lineup {
    /// Whether `source` is on one of the channels.
    fn has(&self, source: &Source) -> bool {
        self.channels.iter().any(|c| c.source == *source)
    }

    /// What the TVs were last set to, from the file at `path`. The
    /// config's link wins if it has changed since, and a channel that's
    /// gone from the config is forgotten; then it's the config's link,
    /// else the first channel.
    pub fn recall(&self, path: Option<&Path>) -> Tunings {
        let saved = path
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|text| serde_json::from_slice::<Remembered>(&text).ok());
        let Some(saved) = saved else {
            let mut new = Tunings::default();
            new.usual.source = self.first();
            return new;
        };
        let same = saved.config == written(self.link.as_ref());
        let tuned = |tv: &RememberedTv| Tuned {
            source: Source::parse(&tv.link)
                .filter(|source| same && (!tv.channel || self.has(source)))
                .or_else(|| self.first()),
            volume: tv.volume.min(VOLUME_MAX),
            off: tv.off,
        };
        Tunings {
            usual: tuned(&saved.usual),
            places: saved
                .tvs
                .iter()
                .map(|tv| (tv.place.clone(), tuned(tv)))
                .collect(),
        }
    }

    /// What a new TV is set to: the config's link, else the first channel.
    fn first(&self) -> Option<Source> {
        let first = || self.channels.first().map(|c| c.source.clone());
        self.link.clone().or_else(first)
    }

    /// Keeps what the TVs are set to in the file at `path`.
    ///
    /// # Errors
    ///
    /// Why it couldn't be written.
    pub fn remember(&self, path: &Path, tunings: &Tunings) -> io::Result<()> {
        let tv = |place: &str, tuned: &Tuned| RememberedTv {
            place: place.to_owned(),
            link: written(tuned.source.as_ref()),
            channel: tuned.source.as_ref().is_some_and(|s| self.has(s)),
            volume: tuned.volume,
            off: tuned.off,
        };
        let saved = Remembered {
            config: written(self.link.as_ref()),
            usual: tv("", &tunings.usual),
            tvs: tunings.places.iter().map(|(p, t)| tv(p, t)).collect(),
        };
        std::fs::write(path, serde_json::to_vec_pretty(&saved)?)
    }
}

/// A source as text; empty for none.
fn written(source: Option<&Source>) -> String {
    source.map(Source::to_string).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{
        Channel, DEFAULT_VOLUME, Follow, Lineup, Place, Source, Tuned, Tunings,
    };
    use crate::logo::Logo;
    use crate::player::is_address;

    /// The source `text` is read as.
    fn read(text: &str) -> Source {
        Source::parse(text).unwrap()
    }

    #[test]
    fn no_link_shows_the_camera() {
        assert_eq!(Source::parse("https://player.wallflex/camera"), None);
        assert_eq!(read("wallflex:camera"), Source::Camera);
        assert_eq!(read("wallflex:mirror"), Source::Mirror);
    }

    #[test]
    fn searches_are_encoded() {
        assert_eq!(
            super::search_url(" a&b=\u{e9}? "),
            "https://www.youtube.com/results?search_query=a%26b%3D%C3%A9%3F"
        );
        let url = super::search_url("fish & chips");
        assert!(crate::player::is_address(&url));
        assert_eq!(Place::of(&url), Some(Place::Shelf));
    }

    #[test]
    fn knows_videos_from_shelves() {
        let at = |path| Place::of(&format!("{}{path}", super::YOUTUBE));
        let video = Source::parse("youtu.be/abc").unwrap();
        for path in ["watch?v=abc&pp=x", "shorts/abc", "live/abc"] {
            assert_eq!(at(path), Some(Place::Video(video.clone())));
        }
        for path in ["", "@someone/videos", "playlist?list=abc", "watch"] {
            assert_eq!(at(path), Some(Place::Shelf), "{path}");
        }
        assert_eq!(Place::of("https://vimeo.com/22439234"), None);
    }

    #[test]
    fn knows_youtube_tvs_streams() {
        let at = |path| Place::of(&format!("{}{path}", super::YOUTUBE_TV));
        for path in ["", "?onboard=2", "live", "library", "welcome/"] {
            assert_eq!(at(path), Some(Place::Streams), "{path}");
        }
        let stream = "https://tv.youtube.com/watch/abc?vp=x";
        let on = Some(Place::Stream(stream.to_owned()));
        assert_eq!(at("watch/abc?vp=x"), on);
    }

    #[test]
    fn links_stay_on_the_tv() {
        let on = read("https://youtu.be/abc?t=5");
        let other = "https://www.youtube.com/watch?v=def&feature=x";
        assert_eq!(on.follow(other), Follow::Watch(read(other)));
        let same = "https://www.youtube.com/watch?v=abc&t=9";
        assert_eq!(on.follow(same), Follow::Page(same.to_owned()));
        let channel = "https://www.youtube.com/@someone";
        assert_eq!(on.follow(channel), Follow::Page(channel.to_owned()));
        assert_eq!(on.follow("https://ads.example/"), Follow::Browser);
        let away = "https://www.youtube.com/redirect?q=https%3A%2F%2Fa.com";
        assert_eq!(on.follow(away), Follow::Browser);
        assert_eq!(on.follow("mailto:a@b.com"), Follow::Browser);

        let site = read("https://vimeo.com/1");
        let next = "https://vimeo.com/2";
        assert_eq!(site.follow(next), Follow::Watch(read(next)));
        assert_eq!(site.follow("https://ads.example/"), Follow::Browser);
        assert_eq!(site.follow(other), Follow::Watch(read(other)));
    }

    #[test]
    fn reads_each_kind_of_link() {
        let name = || "Some_one".to_owned();
        for text in [
            "https://www.twitch.tv/Some_one",
            "twitch.tv/Some_one/?referrer=raid",
            " http://m.twitch.tv/Some_one\r\n",
        ] {
            assert_eq!(read(text), Source::Twitch(name()), "{text}");
        }
        assert_eq!(read("https://kick.com/Some_one"), Source::Kick(name()));
        assert_eq!(
            read("https://www.twitch.tv/videos/123"),
            Source::TwitchVideo("123".to_owned())
        );
        assert!(matches!(read("https://youtu.be/abc"), Source::Youtube(_)));
        for site in [
            "https://tv.youtube.com/watch/abc",
            "https://www.twitch.tv/directory",
            "https://www.twitch.tv/some/clip/x",
            "https://kick.com/browse",
            "https://vimeo.com/1#t=2",
        ] {
            assert_eq!(read(site), Source::Site(site.to_owned()));
        }
        assert_eq!(
            read("http://vimeo.com/1").to_string(),
            "https://vimeo.com/1"
        );
    }

    #[test]
    fn youtube_itself_can_be_a_channel() {
        for text in [
            "https://www.youtube.com/",
            "https://youtube.com",
            "youtube.com/?gl=GB",
        ] {
            assert!(read(text).is_youtube(), "{text}");
        }
        assert_eq!(read("youtube.com").label(), "YouTube");
        assert!(!read("https://www.youtube.com/@someone").is_youtube());
    }

    #[test]
    fn knows_whose_logo_to_show() {
        let logo = |text| read(text).logo("some name");
        assert_eq!(logo("youtu.be/abc"), Logo::Youtube);
        assert_eq!(logo("https://tv.youtube.com/live"), Logo::Youtube);
        assert_eq!(logo("https://www.twitch.tv/directory"), Logo::Twitch);
        assert_eq!(logo("kick.com/a"), Logo::Kick);
        assert_eq!(logo("https://notkick.com/a"), Logo::Letter('S'));
        assert_eq!(logo("https://music.apple.com/us/new"), Logo::AppleMusic);
        assert_eq!(logo("https://soundcloud.com/a/b"), Logo::Soundcloud);
        assert_eq!(logo("https://notspotify.com/"), Logo::Letter('S'));
        assert_eq!(logo("https://www.apple.com/"), Logo::Letter('S'));
        let spotify = read("https://open.spotify.com/playlist/a");
        assert_eq!(spotify.logo(""), Logo::Spotify);
        assert_eq!(spotify.label(), "Spotify");
        assert!(spotify.is_music());
        assert!(!read("https://vimeo.com/1").is_music());
        assert_eq!(super::initial("--"), '?');
    }

    #[test]
    fn refuses_what_is_not_a_link() {
        for text in [
            "",
            "hello",
            "notes.txt",
            "vimeo.com/1",
            "file:///c:/x",
            "javascript://twitch.tv/x",
            "https://localhost/",
            "https://192.168.0.1/",
            "https://a.com/two words",
            "https://twitch.tv/a\"><script>",
        ] {
            assert_eq!(Source::parse(text), None, "{text}");
        }
    }

    #[test]
    fn everything_can_be_played_and_read_back() {
        for text in [
            "https://youtu.be/abc?t=5",
            "https://twitch.tv/a",
            "https://twitch.tv/videos/1",
            "https://kick.com/a",
            "https://a.com/b?c=d",
        ] {
            let source = read(text);
            assert!(is_address(&source.play_url()), "{text}");
            assert_eq!(read(&source.to_string()), source);
        }
        assert_eq!(read("https://www.a.com/b").label(), "a.com");
    }

    #[test]
    fn remembers_what_it_was_set_to() {
        let name = format!("wallflex-tuned-{}.json", std::process::id());
        let path = std::env::temp_dir().join(name);
        let [one, two, pasted] =
            ["one", "two", "pasted"].map(|n| read(&format!("kick.com/{n}")));
        let channel = |source: &Source| Channel {
            name: source.label(),
            source: source.clone(),
        };
        let mut lineup = Lineup {
            link: None,
            channels: vec![channel(&one), channel(&two)],
        };
        let tuned = |source: &Source, volume| {
            let tuned = Tuned {
                source: Some(source.clone()),
                volume,
                off: false,
            };
            let mut all = Tunings {
                usual: tuned.clone(),
                places: Vec::new(),
            };
            if volume == 5 {
                let source = Some(Source::Mirror);
                let off = true;
                let own = Tuned {
                    source,
                    off,
                    ..tuned
                };
                all.set("DISPLAY1", own);
            }
            all
        };
        let new = tuned(&one, DEFAULT_VOLUME);
        assert_eq!(lineup.recall(Some(&path)), new, "the first channel");
        for source in [&two, &pasted] {
            lineup.remember(&path, &tuned(source, 5)).unwrap();
            assert_eq!(lineup.recall(Some(&path)), tuned(source, 5));
        }
        lineup.remember(&path, &tuned(&two, 5)).unwrap();
        lineup.channels.truncate(1);
        assert_eq!(lineup.recall(Some(&path)), tuned(&one, 5), "it's gone");
        lineup.link = Some(pasted.clone());
        let new = lineup.recall(Some(&path));
        assert_eq!(new.usual, tuned(&pasted, 5).usual, "new link");
        assert_eq!(new.of("DISPLAY1").source, Some(pasted));
        // As written before there were channels.
        std::fs::write(&path, r#"{"link":"kick.com/x","config":""}"#).unwrap();
        lineup.link = None;
        let old = lineup.recall(Some(&path));
        assert_eq!(old, tuned(&read("kick.com/x"), DEFAULT_VOLUME));
        std::fs::remove_file(&path).unwrap();
    }
}
