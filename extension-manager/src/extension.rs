use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct ExtensionManifest {
    pub manifest_version: u32,
    pub name: String,
    pub version: String,
    pub description: Option<String>,
    pub author: Option<String>,
    pub permissions: Option<Vec<String>>,
    pub host_permissions: Option<Vec<String>>,
    #[serde(rename = "options_ui")]
    pub options_ui: Option<OptionsUi>,
    pub options_page: Option<String>,
    #[serde(rename = "default_popup")]
    pub default_popup: Option<String>,
    pub default_locale: Option<String>,
}

#[derive(Debug, Deserialize)]
struct LocaleMessage {
    message: String,
}

type LocaleMessages = HashMap<String, LocaleMessage>;

#[derive(Debug, Serialize, Deserialize)]
pub struct OptionsUi {
    pub page: String,
    pub open_in_tab: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct ExtensionInfo {
    pub path: PathBuf,
    pub name: String,
    pub version: String,
    pub description: Option<String>,
    pub has_settings: bool,
    pub settings_page: Option<String>,
}

impl ExtensionInfo {
    pub fn from_directory(path: &Path) -> Option<Self> {
        let manifest_path = path.join("manifest.json");
        let manifest_content = fs::read_to_string(&manifest_path).ok()?;

        let manifest: ExtensionManifest = serde_json::from_str(&manifest_content).ok()?;
        let messages = load_locale_messages(path, manifest.default_locale.as_deref());

        let settings_page = if let Some(options_ui) = &manifest.options_ui {
            Some(options_ui.page.clone())
        } else if let Some(page) = &manifest.options_page {
            Some(page.clone())
        } else {
            manifest.default_popup.clone()
        };

        let folder_name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());

        let name = localize(&manifest.name, &messages).trim().to_string();
        let name = if name.is_empty() || name.contains("__MSG_") {
            folder_name
        } else {
            name
        };

        Some(ExtensionInfo {
            path: path.to_path_buf(),
            name,
            version: manifest.version,
            description: manifest
                .description
                .as_deref()
                .map(|value| localize(value, &messages))
                .filter(|value| !value.trim().is_empty()),
            has_settings: settings_page.is_some(),
            settings_page,
        })
    }

    pub fn folder_name(&self) -> String {
        self.path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.path.display().to_string())
    }
}

fn load_locale_messages(path: &Path, default_locale: Option<&str>) -> LocaleMessages {
    let mut locales = Vec::new();
    if let Some(locale) = default_locale {
        locales.push(locale.to_string());
    }
    // `en` is the conventional fallback when the default locale is missing.
    if !locales.iter().any(|locale| locale == "en") {
        locales.push("en".to_string());
    }

    for locale in locales {
        let messages_path = path.join("_locales").join(&locale).join("messages.json");
        let Ok(content) = fs::read_to_string(messages_path) else {
            continue;
        };
        if let Ok(messages) = serde_json::from_str::<LocaleMessages>(&content) {
            return messages;
        }
    }

    LocaleMessages::new()
}

/// Replaces Chrome i18n placeholders such as `__MSG_extName__` with the text
/// from `_locales/<locale>/messages.json`.
fn localize(value: &str, messages: &LocaleMessages) -> String {
    if !value.contains("__MSG_") {
        return value.to_string();
    }

    let mut result = String::new();
    let mut rest = value;

    while let Some(start) = rest.find("__MSG_") {
        result.push_str(&rest[..start]);
        let after_prefix = &rest[start + 6..];
        let Some(end) = after_prefix.find("__") else {
            result.push_str(&rest[start..]);
            return result;
        };

        let key = &after_prefix[..end];
        let replacement = messages
            .iter()
            .find(|(message_key, _)| message_key.eq_ignore_ascii_case(key))
            .map(|(_, entry)| entry.message.as_str());
        if let Some(replacement) = replacement {
            result.push_str(replacement);
        }
        rest = &after_prefix[end + 2..];
    }

    result.push_str(rest);
    result
}

pub fn scan_extensions(base_dir: &Path) -> Vec<ExtensionInfo> {
    let mut extensions = Vec::new();

    // Scan extensions directory
    let extensions_dir = base_dir.join("extensions");
    if let Ok(entries) = fs::read_dir(&extensions_dir) {
        for entry in entries.flatten() {
            if let Ok(metadata) = entry.metadata() {
                if metadata.is_dir() {
                    if let Some(info) = ExtensionInfo::from_directory(&entry.path()) {
                        extensions.push(info);
                    }
                }
            }
        }
    }

    // Sort by name
    extensions.sort_by_key(|extension| extension.name.to_lowercase());
    extensions
}

pub fn get_extensions_dir() -> PathBuf {
    // Try to find Rustify Reworked installation
    if let Ok(current_exe) = std::env::current_exe() {
        if let Some(parent) = current_exe.parent() {
            // Check if this is the extensions directory
            let extensions_dir = parent.join("extensions");
            if extensions_dir.exists() {
                return parent.to_path_buf();
            }
        }
    }

    // Fall back to current directory
    PathBuf::from(".")
}
