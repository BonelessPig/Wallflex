//! The weather as a newspaper's front page, on a few more pages. All
//! drawn: its text is set in Georgia, which is built into Windows.

use super::super::{Align, Face, Pen, count_to_f64};
use super::icons::{self, Colors};
use crate::canvas::{Area, Paint, mix};
use crate::color::Rgb;
use crate::weather::{Forecast, Units, Weather, degrees, whole};

/// The widget's size: the pages, and room for their shadow.
pub const SIZE: (f64, f64) = (290.0, 376.0);
/// The front page.
const PAGE: Area = Area {
    x0: 10.0,
    y0: 8.0,
    x1: 278.0,
    y1: 362.0,
};
/// The pages under it: how far each corner is off the front page's, from
/// the top left clockwise, the last page first, with its shade.
const UNDER: [([(f64, f64); 4], u8); 2] = [
    ([(-4.0, 5.0), (5.0, 0.0), (8.0, 4.0), (-2.0, 9.0)], 0xB9),
    ([(3.0, -4.0), (5.0, 3.0), (2.0, 6.0), (-3.0, 2.0)], 0xCD),
];
/// The shadow's steps: how far out, and its opacity.
const SHADOW: [(f64, f64); 4] =
    [(1.0, 0.16), (3.0, 0.12), (5.0, 0.08), (7.0, 0.05)];
/// The paper, at its top and bottom.
const PAPER: (Rgb, Rgb) = (rgb(0xF1, 0xEA, 0xD6), rgb(0xE4, 0xDB, 0xC2));
/// Its ink, and the lighter ink of lesser text.
const INK: Rgb = rgb(0x2A, 0x26, 0x20);
/// See [`INK`].
const GREY: Rgb = rgb(0x62, 0x5A, 0x4C);
/// Where it was folded, and how far the crease's shade reaches.
const FOLD: (f64, f64) = (185.0, 7.0);
/// The crease's shade.
const FOLD_ALPHA: f64 = 0.07;
/// The icons, as engraved.
const ENGRAVED: Colors = Colors {
    sun: rgb(0xEA, 0xDF, 0xC3),
    moon: rgb(0xEA, 0xDF, 0xC3),
    cloud: rgb(0xF6, 0xF1, 0xE2),
    drops: INK,
    outline: Some(INK),
};

/// The left and right edges of the text, its middle.
const EDGES: (f64, f64, f64) = (22.0, 266.0, 144.0);
/// The paper's name, its baseline and size.
const NAME: (&str, f64, f64) = ("The Daily Forecast", 37.0, 24.0);
/// The rules round the line with the date, and that line's baseline and
/// size.
const DATELINE: (f64, f64, f64, f64) = (44.0, 58.5, 54.5, 7.5);
/// The headline: its baseline, and its biggest size.
const HEADLINE: (f64, f64) = (83.0, 23.0);
/// The line under it: its baseline and size.
const DECK: (f64, f64) = (97.0, 10.0);
/// The picture's frame.
const PICTURE: Area = Area {
    x0: 22.0,
    y0: 106.0,
    x1: 128.0,
    y1: 188.0,
};
/// The icon's radius in it.
const PICTURE_ICON: f64 = 36.0;
/// The temperature under it: baseline and size.
const TEMP: (f64, f64) = (221.0, 36.0);
/// The sky in words under that.
const WORDS: (f64, f64) = (235.0, 10.0);
/// The story: its left edge, first baseline, leading and size.
const STORY: (f64, f64, f64, f64) = (138.0, 115.0, 12.4, 9.6);
/// Most lines of the story.
const STORY_LINES: usize = 11;
/// The rules round the week's title, and its baseline and size.
const WEEK: (f64, f64, f64, f64) = (247.0, 263.0, 258.5, 9.5);
/// A day: the baselines of its name, high and low, and its icon's middle.
const DAY: (f64, f64, f64, f64) = (277.0, 324.0, 337.0, 298.0);
/// The sizes of its name, high and low.
const DAY_SIZES: (f64, f64, f64) = (9.0, 14.0, 10.0);
/// The radius of its icon.
const DAY_ICON: f64 = 14.0;
/// The end of the lines between the days.
const DAY_END: f64 = 342.0;
/// The bottom line's baseline and size.
const FOOT: (f64, f64) = (354.0, 7.0);

/// Shorthand for a colour.
const fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    Rgb { r, g, b }
}

/// Draws the paper.
pub fn draw(pen: &mut Pen<'_, '_>, weather: &Weather, twelve: bool) {
    draw_pages(pen);
    let (left, right, middle) = EDGES;
    let bold = Face::SerifBold;
    let (name, y, size) = NAME;
    pen.text_face((bold, INK), (middle, y), size, Align::Center, name);
    let Some(forecast) = weather.forecast() else {
        draw_excuse(pen, weather.excuse());
        return;
    };
    let (top, bottom, y, size) = DATELINE;
    rule(pen, top, 1.6);
    rule(pen, bottom, 0.8);
    let plain = (Face::Serif, GREY);
    let date = forecast.today.date.words();
    pen.text_face(plain, (left, y), size, Align::Left, &date);
    let edition = format!("{} EDITION", forecast.as_of.words(twelve));
    pen.text_face(plain, (right, y), size, Align::Right, &edition);
    let headline = forecast.today.sky.headline();
    let (y, most) = HEADLINE;
    let size = most.min((right - left) / width(headline, 1.0, true));
    pen.text_face((bold, INK), (middle, y), size, Align::Center, headline);
    let deck = if weather.place.is_empty() {
        "The outlook for your area".to_owned()
    } else {
        format!("The outlook for {}", weather.place)
    };
    let (y, size) = DECK;
    let size = size.min((right - left) / width(&deck, 1.0, false));
    pen.text_face(plain, (middle, y), size, Align::Center, &deck);
    draw_now(pen, forecast);
    draw_story(pen, &story(forecast, weather.units, twelve));
    draw_week(pen, forecast);
    let (y, size) = FOOT;
    let credit = "Forecast by Open-Meteo.com";
    pen.text_face(plain, (middle, y), size, Align::Center, credit);
}

/// The pages, without anything on them.
fn draw_pages(pen: &mut Pen<'_, '_>) {
    for (out, alpha) in SHADOW {
        let area = Area {
            x0: PAGE.x0 - out / 2.0,
            y0: PAGE.y0 + out,
            x1: PAGE.x1 + out,
            y1: PAGE.y1 + out,
        };
        let color = Rgb::BLACK;
        pen.fill(area, Paint { color, alpha });
    }
    for (offs, shade) in UNDER {
        let corners = [
            (PAGE.x0, PAGE.y0),
            (PAGE.x1, PAGE.y0),
            (PAGE.x1, PAGE.y1),
            (PAGE.x0, PAGE.y1),
        ];
        let corners: Vec<_> = corners
            .into_iter()
            .zip(offs)
            .map(|((x, y), (dx, dy))| (x + dx, y + dy))
            .collect();
        let light = f64::from(shade) / f64::from(u8::MAX);
        let color = mix(PAPER.0, Rgb::BLACK, light);
        pen.polygon(&corners, Paint { color, alpha: 1.0 });
    }
    pen.shaded_box(PAGE, 0.0, |down| {
        let paper = mix(PAPER.1, PAPER.0, down);
        // Folded once, so it's a little darker there.
        let y = PAGE.y0 + down * (PAGE.y1 - PAGE.y0);
        let off = (y - FOLD.0).abs() / FOLD.1;
        mix(INK, paper, FOLD_ALPHA * (1.0 - off).max(0.0))
    });
    pen.background = PAPER.0;
}

/// A line across the page.
fn rule(pen: &mut Pen<'_, '_>, y: f64, width: f64) {
    let area = Area {
        x0: EDGES.0,
        y0: y,
        x1: EDGES.1,
        y1: y + width,
    };
    let paint = Paint {
        color: INK,
        alpha: 1.0,
    };
    pen.fill(area, paint);
}

/// The picture, and the weather now under it.
fn draw_now(pen: &mut Pen<'_, '_>, forecast: &Forecast) {
    let points = [
        (PICTURE.x0, PICTURE.y0),
        (PICTURE.x1, PICTURE.y0),
        (PICTURE.x1, PICTURE.y1),
        (PICTURE.x0, PICTURE.y1),
        (PICTURE.x0, PICTURE.y0),
    ];
    let paint = Paint {
        color: INK,
        alpha: 1.0,
    };
    pen.line_width(&points, 1.0, paint);
    let x = f64::midpoint(PICTURE.x0, PICTURE.x1);
    let y = f64::midpoint(PICTURE.y0, PICTURE.y1);
    let sky = (forecast.sky, forecast.night);
    icons::draw(pen, sky, ((x, y), PICTURE_ICON), ENGRAVED);
    let temp = degrees(forecast.temp);
    let style = (Face::SerifBold, INK);
    pen.text_face(style, (x, TEMP.0), TEMP.1, Align::Center, &temp);
    let style = (Face::Serif, INK);
    let words = forecast.words;
    pen.text_face(style, (x, WORDS.0), WORDS.1, Align::Center, words);
}

/// The front page's story.
fn story(forecast: &Forecast, units: Units, twelve: bool) -> String {
    let today = &forecast.today;
    let speed = match units {
        Units::Fahrenheit => "miles",
        Units::Celsius => "kilometres",
    };
    let mut parts = vec![format!(
        "It is {} and feels like {}. Look for a high of {} and a low of {}.",
        degrees(forecast.temp),
        degrees(forecast.feels),
        degrees(today.high),
        degrees(today.low),
    )];
    parts.extend(today.rain.map(|rain| match whole(rain).as_str() {
        "0" => "No rain is expected.".to_owned(),
        rain => format!("The chance of rain is {rain}%."),
    }));
    parts.push(format!(
        "Winds blow at {} {speed} an hour, with humidity at {}%.",
        whole(forecast.wind),
        whole(forecast.humidity),
    ));
    parts.extend(
        forecast
            .sunset
            .map(|sunset| format!("The sun sets at {}.", sunset.words(twelve))),
    );
    parts.join(" ")
}

/// The story, in a column of its own.
fn draw_story(pen: &mut Pen<'_, '_>, story: &str) {
    let (left, first, leading, size) = STORY;
    let lines = wrap(story, EDGES.1 - left, size);
    for (at, line) in (0_u8..).zip(lines.iter().take(STORY_LINES)) {
        let y = first + f64::from(at) * leading;
        let style = (Face::Serif, INK);
        pen.text_face(style, (left, y), size, Align::Left, line);
    }
}

/// The days to come.
fn draw_week(pen: &mut Pen<'_, '_>, forecast: &Forecast) {
    let (top, bottom, y, size) = WEEK;
    rule(pen, top, 1.2);
    rule(pen, bottom, 0.8);
    let (bold, plain) = ((Face::SerifBold, INK), (Face::Serif, GREY));
    let centre = Align::Center;
    pen.text_face(bold, (EDGES.2, y), size, centre, "THE DAYS AHEAD");
    let count = count_to_f64(forecast.ahead.len()).max(1.0);
    let wide = (EDGES.1 - EDGES.0) / count;
    let (name_y, high_y, low_y, icon_y) = DAY;
    let (name_size, high_size, low_size) = DAY_SIZES;
    for (at, day) in (0_u8..).zip(&forecast.ahead) {
        let left = EDGES.0 + f64::from(at) * wide;
        if at > 0 {
            let line = [(left, bottom + 5.0), (left, DAY_END)];
            let (color, alpha) = (GREY, 0.5);
            pen.line_width(&line, 0.6, Paint { color, alpha });
        }
        let x = left + wide / 2.0;
        let name = day.date.short_weekday();
        pen.text_face(bold, (x, name_y), name_size, centre, name);
        let place = ((x, icon_y), DAY_ICON);
        icons::draw(pen, (day.sky, false), place, ENGRAVED);
        let high = degrees(day.high);
        pen.text_face(bold, (x, high_y), high_size, centre, &high);
        let low = degrees(day.low);
        pen.text_face(plain, (x, low_y), low_size, centre, &low);
    }
}

/// Why there's nothing on the page.
fn draw_excuse(pen: &mut Pen<'_, '_>, (title, more): (&str, &str)) {
    rule(pen, DATELINE.0, 1.6);
    let y = FOLD.0;
    let (bold, plain) = ((Face::SerifBold, INK), (Face::Serif, GREY));
    let centre = Align::Center;
    pen.text_face(bold, (EDGES.2, y), HEADLINE.1, centre, title);
    let y = y + HEADLINE.1;
    pen.text_face(plain, (EDGES.2, y), DECK.1, centre, more);
}

/// About how wide `text` is in Georgia at `size`: only GDI knows for
/// sure, so it errs on the wide side.
fn width(text: &str, size: f64, bold: bool) -> f64 {
    let share = |letter: char| match letter {
        ' ' => 0.26,
        '.' | ',' | '\'' | 'i' | 'j' | 'l' => 0.3,
        'f' | 'r' | 't' | 's' | '-' | 'I' => 0.44,
        'm' | 'w' | 'M' | 'W' | '%' => 0.9,
        'A'..='Z' => 0.7,
        '0'..='9' => 0.62,
        _ => 0.56,
    };
    let more = if bold { 1.12 } else { 1.0 };
    text.chars().map(share).sum::<f64>() * size * more
}

/// `text` in lines at most `most` wide.
fn wrap(text: &str, most: f64, size: f64) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let longer = if line.is_empty() {
            word.to_owned()
        } else {
            format!("{line} {word}")
        };
        if line.is_empty() || width(&longer, size, false) <= most {
            line = longer;
        } else {
            lines.push(std::mem::replace(&mut line, word.to_owned()));
        }
    }
    lines.push(line);
    lines
}

#[cfg(test)]
mod tests {
    use super::{EDGES, STORY, STORY_LINES, story, wrap};
    use crate::weather::{Units, Weather};

    #[test]
    fn the_story_fits_its_column() {
        let weather = Weather::sample();
        let forecast = weather.forecast().unwrap();
        let mut long = forecast.clone();
        for value in [&mut long.temp, &mut long.feels, &mut long.wind] {
            *value = -100.0;
        }
        for forecast in [forecast, &long] {
            let story = story(forecast, Units::Celsius, true);
            let lines = wrap(&story, EDGES.1 - STORY.0, STORY.3);
            assert!(lines.len() <= STORY_LINES, "{lines:?}");
            assert_eq!(lines.join(" "), story);
        }
    }
}
