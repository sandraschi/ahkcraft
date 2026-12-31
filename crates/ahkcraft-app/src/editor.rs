//! The script in the editor. Its rule: text the user typed is replaced only when they say so.

use crate::{tr, trf};
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

pub struct Open {
    pub id: String,
    pub path: PathBuf,
    pub text: String,
    /// The file as it was when it was read or saved.
    saved: Vec<u8>,
    /// Counts replaced texts. The edit field is named after it, so that Ctrl+Z never brings back
    /// the text of another script.
    pub serial: u64,
}

impl Open {
    pub fn read(id: &str, path: PathBuf, serial: u64) -> Result<Self, String> {
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Self {
            id: id.to_string(),
            path,
            saved: text.clone().into_bytes(),
            text,
            serial,
        })
    }

    pub fn changed(&self) -> bool {
        self.text.as_bytes() != self.saved
    }

    /// Show what is on disk now, unless there are changes.
    pub fn refresh(&mut self) -> Result<(), String> {
        if self.changed() {
            return Ok(());
        }
        let now = Self::read(&self.id, self.path.clone(), self.serial + 1)?;
        if now.text != self.text {
            *self = now;
        }
        Ok(())
    }

    pub fn is(&self, script_id: &str) -> bool {
        script_id.trim().trim_end_matches(".ahk") == self.id
    }

    /// Whether `source` may replace the file. It may not when the editor holds other changes (the
    /// chat saves too), or when another program changed the file. Asked again, the second is
    /// allowed: by then the user was told.
    pub fn may_save(&mut self, source: &str) -> Result<(), String> {
        if self.changed() && source != self.text {
            let text = "{name} has changes in the editor that are not saved.";
            return Err(trf(text, &[("name", &self.id)]));
        }
        match fs::read(&self.path) {
            Ok(disk) if disk != self.saved => {
                if !self.changed() {
                    self.text = String::from_utf8_lossy(&disk).into_owned();
                    self.serial += 1;
                }
                self.saved = disk;
                Err(tr("Another program changed this file. Save again to replace it, or discard your changes to see it.").to_string())
            }
            Err(e) if e.kind() != ErrorKind::NotFound => {
                Err(format!("{}: {e}", self.path.display()))
            }
            _ => Ok(()),
        }
    }

    pub fn was_saved(&mut self, source: &str) {
        self.saved = source.as_bytes().to_vec();
        if self.text != source {
            self.text = source.to_string();
            self.serial += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Open;
    use std::fs;

    #[test]
    fn typed_text_is_not_lost() -> Result<(), Box<dyn std::error::Error>> {
        let path = std::env::temp_dir().join(format!("ahkcraft editor {}.ahk", std::process::id()));
        fs::write(&path, "one")?;
        let mut open = Open::read("demo", path.clone(), 0)?;
        open.text = "mine".into();

        open.refresh()?;
        assert_eq!(open.text, "mine");
        assert!(open.may_save("from the chat").is_err());
        assert_eq!(open.text, "mine");

        fs::write(&path, "from another program")?;
        assert!(open.may_save("mine").is_err());
        assert_eq!(open.text, "mine");
        assert!(open.may_save("mine").is_ok());

        // Without changes the editor follows the file, with a new undo history.
        open.was_saved("mine");
        let before = open.serial;
        open.refresh()?;
        assert_eq!(open.text, "from another program");
        assert_ne!(open.serial, before);
        fs::remove_file(path)?;
        Ok(())
    }
}
