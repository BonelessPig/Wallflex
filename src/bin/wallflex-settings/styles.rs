//! The styles people make, edited on the **Scenes** tab: each is a folder
//! in `Styles`, next to the settings file, with a `style.toml` and maybe
//! pictures. `docs/STYLES.md` says what can be in one. The page changes the
//! names, colours and sign; whatever else is in the file stays.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

/// The folder they're in, next to the settings file.
pub const FOLDER: &str = "Styles";
/// The file each is described in.
pub const FILE: &str = "style.toml";
/// What the wallpaper that goes with one is called, but for its extension.
const WALLPAPER: &str = "wallpaper";
/// The kinds of picture that can be.
const WALLPAPER_KINDS: [&str; 3] = ["jpg", "jpeg", "png"];
/// What goes after the name of a file that's been replaced.
const OLD: &str = ".bak";
/// The longest name of a folder.
const MAX_NAME: usize = 40;
/// What the page can change, and takes out by leaving it out.
const EDITED: [&str; 5] = ["name", "about", "like", "sign", "colors"];

/// Whether `name` is safe as a folder's name.
pub fn is_name(name: &str) -> bool {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
    !name.is_empty() && name.len() <= MAX_NAME && name.bytes().all(plain)
}

/// Whether any look in wallflex's `info` is called `name`.
pub fn is_taken(name: &str, info: &Value) -> bool {
    match info {
        Value::Array(list) => list.iter().any(|item| is_taken(name, item)),
        Value::Object(look) if look.contains_key("label") => {
            look.get("name").and_then(Value::as_str) == Some(name)
        }
        Value::Object(kinds) => kinds.values().any(|v| is_taken(name, v)),
        _ => false,
    }
}

/// The text of `style.toml` with the page's `changes` in it. `old` is its
/// text until now, if there is one.
///
/// # Errors
///
/// What's wrong, ready to show.
pub fn text(old: Option<&str>, changes: &Value) -> Result<String, String> {
    let old = old.map(toml::from_str::<Map<String, Value>>).transpose();
    // One that can't be read is started again; it's kept as a backup.
    let mut style = old.ok().flatten().unwrap_or_default();
    for key in EDITED {
        match changes.get(key) {
            Some(value) if !value.is_null() => {
                style.insert(key.to_owned(), value.clone());
            }
            _ => {
                style.remove(key);
            }
        }
    }
    let mut lines = Vec::new();
    let mut tables = Vec::new();
    for (key, value) in &style {
        match value {
            Value::Object(table) => {
                tables.push(format!("\n[{key}]"));
                for (key, value) in table {
                    tables.push(line(key, value)?);
                }
            }
            value => lines.push(line(key, value)?),
        }
    }
    lines.extend(tables);
    Ok(lines.join("\n") + "\n")
}

/// One line of the file. Everything in it is text, which TOML writes as
/// JSON does.
fn line(key: &str, value: &Value) -> Result<String, String> {
    let is_key = key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    if key.is_empty() || !is_key || !value.is_string() {
        return Err(format!("{key} isn't something a style has"));
    }
    Ok(format!("{key} = {value}"))
}

/// Copies the `picture` into the style's folder `dir` as the wallpaper
/// that goes with it. One it had is kept as a backup.
///
/// # Errors
///
/// What went wrong, ready to show.
pub fn copy_wallpaper(picture: &Path, dir: &Path) -> Result<(), String> {
    let kind = picture.extension().and_then(|kind| kind.to_str());
    let kind = kind.unwrap_or_default().to_ascii_lowercase();
    if !WALLPAPER_KINDS.contains(&kind.as_str()) {
        return Err("only a JPEG or PNG wallpaper can go with a style".into());
    }
    let new = dir.join(format!("{WALLPAPER}.{kind}"));
    if picture == new {
        return Ok(());
    }
    // Copied first, so nothing's lost if that fails.
    let partial = dir.join(format!("{WALLPAPER}.new"));
    std::fs::copy(picture, &partial)
        .map_err(|e| format!("can't copy {}: {e}", picture.display()))?;
    for kind in WALLPAPER_KINDS {
        let old = dir.join(format!("{WALLPAPER}.{kind}"));
        if old.is_file() {
            let backup = dir.join(format!("{WALLPAPER}.{kind}{OLD}"));
            std::fs::rename(&old, &backup)
                .map_err(|e| format!("can't keep {}: {e}", old.display()))?;
        }
    }
    std::fs::rename(&partial, &new)
        .map_err(|e| format!("can't write {}: {e}", new.display()))
}

/// The folder of the style called `name` for the settings in `config_dir`.
pub fn dir(config_dir: &Path, name: &str) -> PathBuf {
    config_dir.join(FOLDER).join(name)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{copy_wallpaper, is_name, is_taken, text};

    #[test]
    fn folder_names_are_plain() {
        for good in ["cabin", "My_style-2"] {
            assert!(is_name(good), "{good}");
        }
        for bad in ["", "..", "a/b", "a b", "c:", &"x".repeat(41)] {
            assert!(!is_name(bad), "{bad}");
        }
    }

    #[test]
    fn a_look_keeps_its_name() {
        let info = json!({
            "monitors": [{ "name": "DISPLAY1" }],
            "tvs": [{ "name": "vintage", "label": "Vintage" }],
            "looks": { "clock": [{ "name": "flip", "label": "Flip" }] },
        });
        assert!(is_taken("vintage", &info) && is_taken("flip", &info));
        assert!(!is_taken("DISPLAY1", &info) && !is_taken("Flip", &info));
    }

    #[test]
    fn what_the_page_does_not_know_stays() {
        let old = "name = \"A\"\nsign = \"star\"\n[colors]\nwood = \"#111111\"\n\
                   [looks]\nclock = \"flip\"";
        let changes = json!({
            "name": "Say \"hi\"\\", "like": "west", "about": null,
            "colors": { "metal": "#222222" },
        });
        let new = text(Some(old), &changes).unwrap();
        let read: serde_json::Value = toml::from_str(&new).unwrap();
        let wanted = json!({
            "name": "Say \"hi\"\\", "like": "west",
            "colors": { "metal": "#222222" }, "looks": { "clock": "flip" },
        });
        assert_eq!(read, wanted);
        assert!(text(None, &json!({ "name": 3 })).is_err());
        let sly = json!({ "colors": { "a = 1\nb": "x" } });
        assert!(text(None, &sly).is_err());
    }

    #[test]
    fn the_old_wallpaper_is_kept() {
        let dir = std::env::temp_dir()
            .join(format!("wallflex-style-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
        std::fs::write(dir.join("wallpaper.jpg"), "old").unwrap();
        std::fs::write(dir.join("new.PNG"), "new").unwrap();
        copy_wallpaper(&dir.join("new.PNG"), &dir).unwrap();
        assert_eq!(read("wallpaper.png").as_deref(), Some("new"));
        assert_eq!(read("wallpaper.jpg"), None);
        assert_eq!(read("wallpaper.jpg.bak").as_deref(), Some("old"));
        assert!(copy_wallpaper(&dir.join("gone.jpg"), &dir).is_err());
        assert!(copy_wallpaper(&dir.join("notes.txt"), &dir).is_err());
        assert_eq!(read("wallpaper.png").as_deref(), Some("new"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
