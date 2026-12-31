//! The notes in the books on the shelf: plain text files in `Notes\` next
//! to the config, one for each book.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// The folder, next to the config.
const FOLDER: &str = "Notes";
/// The longest first line shown.
const TITLE_MAX: usize = 24;
/// The biggest file opened, in bytes. It's a note.
const SIZE_MAX: u64 = 256 * 1024;

/// The file for book number `book` (from 0) of the books at `place`, next
/// to the config in `dir`.
pub fn path(dir: &Path, place: &str, book: u8) -> PathBuf {
    let book = u16::from(book).saturating_add(1);
    dir.join(FOLDER).join(format!("{place} - {book}.txt"))
}

/// A note's first line that says something, shortened to fit.
pub fn title(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    if line.chars().count() <= TITLE_MAX {
        return Some(line.to_owned());
    }
    let short: String = line.chars().take(TITLE_MAX).collect();
    Some(format!("{}\u{2026}", short.trim_end()))
}

/// Reads the note at `path`: nothing if there isn't one.
///
/// # Errors
///
/// Why it can't be read. It mustn't be written over then.
pub fn read(path: &Path) -> Result<String, String> {
    let say = |error: String| format!("can't read {}: {error}", path.display());
    match std::fs::metadata(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Ok(String::new());
        }
        Err(error) => return Err(say(error.to_string())),
        Ok(file) if file.len() > SIZE_MAX => {
            return Err(say("it's too big for a note".to_owned()));
        }
        Ok(_) => {}
    }
    std::fs::read_to_string(path).map_err(|error| say(error.to_string()))
}

/// Writes the note at `path`, or takes the file away once it's empty.
///
/// # Errors
///
/// Why it can't be written. The old one is still there then.
pub fn write(path: &Path, text: &str) -> Result<(), String> {
    let result = if text.trim().is_empty() {
        match std::fs::remove_file(path) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    } else {
        let folder = path.parent().unwrap_or(path);
        let draft = path.with_extension("tmp");
        std::fs::create_dir_all(folder)
            .and_then(|()| std::fs::write(&draft, text))
            .and_then(|()| std::fs::rename(&draft, path))
    };
    result.map_err(|error| format!("can't write {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::{path, read, title, write};

    #[test]
    fn a_title_is_the_first_line_that_says_something() {
        assert_eq!(
            title("\r\n  Buy milk \r\nand eggs"),
            Some("Buy milk".into())
        );
        assert_eq!(title(" \r\n"), None);
        let long = title("A line that goes on and on and on").unwrap();
        assert_eq!(long, "A line that goes on and\u{2026}");
    }

    #[test]
    fn a_note_is_kept_until_it_is_emptied() {
        let name = format!("wallflex-notes-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        let file = path(&dir, "DISPLAY1 books", 2);
        assert!(file.ends_with("Notes/DISPLAY1 books - 3.txt"));
        assert_eq!(read(&file).unwrap(), "");
        write(&file, "").unwrap();
        write(&file, "Caf\u{e9}").unwrap();
        write(&file, "Tea").unwrap();
        assert_eq!(read(&file).unwrap(), "Tea");
        write(&file, "  ").unwrap();
        assert!(!file.exists());
        // One that isn't text is left alone.
        std::fs::write(&file, [0xFF, 0xFE, 0x00]).unwrap();
        assert!(read(&file).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
