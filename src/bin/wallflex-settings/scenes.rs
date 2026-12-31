//! Saved scenes: named setups of the monitors to switch between, in
//! `scenes.json` next to the settings file.
//!
//! A scene is the part of the settings that says how the desktop looks,
//! as the text of a settings file of its own. The page puts that text
//! together, and leaves out what belongs to the PC or its owner: the
//! channels, the performance and above all the Discord sign-in, which
//! [`Scenes::parse`] refuses, so it's never copied into a second file.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{Value, json};

/// The file's name.
pub const FILE: &str = "scenes.json";
/// The most scenes there may be.
const MAX_SCENES: usize = 50;
/// The longest name, in characters.
const MAX_NAME_CHARS: usize = 60;

/// One scene.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Scene {
    /// What the user calls it.
    name: String,
    /// The settings that make it, as a settings file.
    toml: String,
}

/// All of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scenes {
    /// The one switched to last.
    current: Option<String>,
    /// Each one, in the order they're shown.
    scenes: Vec<Scene>,
}

impl Scenes {
    /// Reads them from `path`; none if there's no file.
    ///
    /// # Errors
    ///
    /// What's wrong with the file, ready to show.
    pub fn load(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            return Ok(Self::default());
        }
        std::fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|text| Self::parse(&text))
            .map_err(|e| format!("can't read {}: {e}", path.display()))
    }

    /// Reads and checks the file's text, or what the page sends to save.
    ///
    /// # Errors
    ///
    /// What's wrong with it, ready to show.
    pub fn parse(text: &str) -> Result<Self, String> {
        let raw: Value =
            serde_json::from_str(text).map_err(|e| e.to_string())?;
        let list = raw.get("scenes").and_then(Value::as_array);
        let list = list.ok_or("there's no list of scenes")?;
        if list.len() > MAX_SCENES {
            return Err(format!("there can be {MAX_SCENES} scenes at most"));
        }
        let scenes = list.iter().map(scene).collect::<Result<Vec<_>, _>>()?;
        let names: BTreeSet<String> =
            scenes.iter().map(|s| s.name.to_lowercase()).collect();
        if names.len() != scenes.len() {
            return Err("two scenes have the same name".to_owned());
        }
        let current = raw.get("current").and_then(Value::as_str);
        let current = current
            .filter(|name| scenes.iter().any(|s| s.name == *name))
            .map(str::to_owned);
        Ok(Self { current, scenes })
    }

    /// The file's text.
    pub fn text(&self) -> String {
        let scenes: Vec<Value> = self
            .scenes
            .iter()
            .map(|s| json!({ "name": s.name, "toml": s.toml }))
            .collect();
        let all = json!({ "current": self.current, "scenes": scenes });
        format!("{all:#}\n")
    }

    /// For the page: the same, with each scene's settings as JSON too.
    pub fn for_page(&self) -> Value {
        let scenes: Vec<Value> = self
            .scenes
            .iter()
            .map(|s| {
                let config = toml::from_str::<Value>(&s.toml).ok();
                json!({ "name": s.name, "toml": s.toml, "config": config })
            })
            .collect();
        json!({ "ok": true, "current": self.current, "scenes": scenes })
    }
}

/// Reads and checks one scene.
fn scene(raw: &Value) -> Result<Scene, String> {
    let text = |key: &str| raw.get(key).and_then(Value::as_str);
    let name = text("name").unwrap_or_default().trim().to_owned();
    if name.is_empty() {
        return Err("a scene needs a name".to_owned());
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(format!(
            "a scene's name can have {MAX_NAME_CHARS} characters at most"
        ));
    }
    let toml = text("toml").unwrap_or_default().to_owned();
    let config = toml::from_str::<Value>(&toml)
        .map_err(|e| format!("'{name}' isn't valid: {e}"))?;
    if config.get("discord").is_some() {
        return Err(format!("'{name}' has Discord's sign-in in it"));
    }
    Ok(Scene { name, toml })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::Scenes;

    /// The text of a file with scenes of these names.
    fn file(names: &[&str], current: &str) -> String {
        let scenes: Vec<_> = names
            .iter()
            .map(|n| json!({ "name": n, "toml": "background = \"#010203\"" }))
            .collect();
        json!({ "current": current, "scenes": scenes }).to_string()
    }

    #[test]
    fn reads_back_what_it_writes() {
        let scenes = Scenes::parse(&file(&["Neon", " Office "], "Neon"));
        let scenes = scenes.unwrap();
        assert_eq!(Scenes::parse(&scenes.text()), Ok(scenes.clone()));
        let page = scenes.for_page();
        assert_eq!(page["current"], "Neon");
        assert_eq!(page["scenes"][1]["name"], "Office");
        assert_eq!(page["scenes"][1]["config"]["background"], "#010203");
        let gone = Scenes::parse(&file(&["Neon"], "Office")).unwrap();
        assert!(gone.for_page()["current"].is_null());
    }

    #[test]
    fn refuses_bad_scenes() {
        let long = "x".repeat(61);
        for names in [&["Neon", "neon"][..], &[" "], &[long.as_str()]] {
            assert!(Scenes::parse(&file(names, "")).is_err(), "{names:?}");
        }
        assert!(Scenes::parse(&file(&["a"; 51], "")).is_err());
        assert!(Scenes::parse("{}").is_err());
        assert!(Scenes::parse("not json").is_err());
        let with = |toml: &str| {
            let one = json!({ "name": "a", "toml": toml });
            Scenes::parse(&json!({ "scenes": [one] }).to_string())
        };
        assert!(with("a = 1").is_ok());
        assert!(with("a = ").is_err());
        assert!(with("[discord]\nclient_id = \"1\"").is_err());
    }

    #[test]
    fn has_none_without_a_file() {
        let path = std::env::temp_dir().join("wallflex-no-such-scenes.json");
        assert_eq!(Scenes::load(&path), Ok(Scenes::default()));
    }
}
