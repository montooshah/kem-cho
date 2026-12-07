//! Phones can't type into other apps, so dictations go to the clipboard
//! and are pasted by hand.

use anyhow::{Context, Result};
use tauri::AppHandle;
use tauri_plugin_clipboard_manager::ClipboardExt;

pub struct Paster {
    app: AppHandle,
}

impl Paster {
    pub fn new(app: &AppHandle) -> Self {
        Self { app: app.clone() }
    }

    pub fn copy(&mut self, text: &str) -> Result<()> {
        self.app
            .clipboard()
            .write_text(text)
            .context("copying to the clipboard")
    }

    pub fn paste(&mut self, text: &str, _restore: bool) -> Result<()> {
        self.copy(text)
    }

    /// Other apps' selections can't be read on a phone.
    pub fn selection(&mut self) -> Result<Option<String>> {
        Ok(None)
    }
}
