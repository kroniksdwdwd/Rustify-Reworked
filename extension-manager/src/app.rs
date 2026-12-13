use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{self, TryRecvError};
use std::time::Duration;

use eframe::egui;
use egui::{CollapsingHeader, Label, RichText, TextEdit};
use rfd::FileDialog;

use crate::extension::{scan_extensions, ExtensionInfo};
use crate::store::{self, DownloadMsg};

pub struct ExtensionManagerApp {
    extensions_dir: PathBuf,
    extensions: Vec<ExtensionInfo>,
    selected_extension: Option<usize>,
    show_add_dialog: bool,
    new_extension_path: String,
    show_store_dialog: bool,
    store_input: String,
    download_rx: Option<mpsc::Receiver<DownloadMsg>>,
    download_status: Option<String>,
    pending_remove: Option<usize>,
    message: Option<String>,
    message_type: MessageType,
}

#[derive(PartialEq)]
pub enum MessageType {
    Info,
    Warning,
    Error,
}

enum UiAction {
    OpenSettings(usize),
    ConfirmRemove(usize),
}

impl ExtensionManagerApp {
    pub fn new() -> Self {
        let extensions_dir = crate::extension::get_extensions_dir();
        let extensions = scan_extensions(&extensions_dir);

        Self {
            extensions_dir,
            extensions,
            selected_extension: None,
            show_add_dialog: false,
            new_extension_path: String::new(),
            show_store_dialog: false,
            store_input: String::new(),
            download_rx: None,
            download_status: None,
            pending_remove: None,
            message: None,
            message_type: MessageType::Info,
        }
    }

    fn show_message(&mut self, text: String, msg_type: MessageType) {
        self.message = Some(text);
        self.message_type = msg_type;
    }

    fn open_settings(&mut self, index: usize) {
        let Some(extension) = self.extensions.get(index).cloned() else {
            return;
        };

        let Some(settings_page) = extension.settings_page.clone() else {
            self.show_message(
                format!("No settings page found for {}", extension.name),
                MessageType::Warning,
            );
            return;
        };

        let app_exe = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| dir.join("rustify-reworked.exe")));

        let Some(app_exe) = app_exe.filter(|path| path.exists()) else {
            self.show_message(
                format!(
                    "Rustify Reworked was not found next to this manager, so {}:{} cannot be opened. \
                     Keep both executables in the same folder.",
                    extension.folder_name(),
                    settings_page
                ),
                MessageType::Warning,
            );
            return;
        };

        let folder = extension.folder_name();
        match Command::new(&app_exe)
            .arg("--extension-page")
            .arg(&folder)
            .spawn()
        {
            Ok(_) => self.show_message(
                format!("Opened {} settings in Rustify Reworked", extension.name),
                MessageType::Info,
            ),
            Err(error) => self.show_message(
                format!("Failed to launch Rustify Reworked: {error}"),
                MessageType::Error,
            ),
        }
    }

    fn remove_extension(&mut self, index: usize) {
        let Some(extension) = self.extensions.get(index) else {
            return;
        };
        let folder_name = extension.folder_name();
        let path = extension.path.clone();

        match fs::remove_dir_all(&path) {
            Ok(()) => {
                self.extensions.remove(index);
                self.selected_extension = None;
                self.show_message(
                    format!("Removed extension: {folder_name}"),
                    MessageType::Info,
                );
            }
            Err(error) => self.show_message(
                format!("Failed to remove {folder_name}: {error}"),
                MessageType::Error,
            ),
        }
    }

    fn add_extension(&mut self) {
        if self.new_extension_path.is_empty() {
            self.show_message(
                "Please select a directory".to_string(),
                MessageType::Warning,
            );
            return;
        }

        let path = PathBuf::from(&self.new_extension_path);
        if !path.is_dir() {
            self.show_message("Directory does not exist".to_string(), MessageType::Error);
            return;
        }

        if !path.join("manifest.json").is_file() {
            self.show_message(
                "No manifest.json found in the selected directory".to_string(),
                MessageType::Error,
            );
            return;
        }

        let Some(folder_name) = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
        else {
            self.show_message(
                "The selected directory has no name".to_string(),
                MessageType::Error,
            );
            return;
        };

        let dest_root = self.extensions_dir.join("extensions");
        if let Err(error) = fs::create_dir_all(&dest_root) {
            self.show_message(
                format!("Failed to create {}: {error}", dest_root.display()),
                MessageType::Error,
            );
            return;
        }

        let dest_path = dest_root.join(&folder_name);
        if dest_path.exists() {
            self.show_message(
                format!("An extension named {folder_name} is already installed"),
                MessageType::Warning,
            );
            return;
        }

        match crate::utils::copy_dir(&path, &dest_path) {
            Ok(()) => {
                self.extensions = scan_extensions(&self.extensions_dir);
                self.show_add_dialog = false;
                self.new_extension_path.clear();
                self.show_message(format!("Added extension: {folder_name}"), MessageType::Info);
            }
            Err(error) => {
                // Do not leave a half-copied folder behind.
                let _ = fs::remove_dir_all(&dest_path);
                self.show_message(
                    format!("Failed to add {folder_name}: {error}"),
                    MessageType::Error,
                );
            }
        }
    }

    fn message_color(msg_type: &MessageType) -> egui::Color32 {
        match msg_type {
            MessageType::Info => egui::Color32::from_rgb(0, 150, 136),
            MessageType::Warning => egui::Color32::from_rgb(255, 152, 0),
            MessageType::Error => egui::Color32::from_rgb(244, 67, 54),
        }
    }

    fn show_list(&mut self, ui: &mut egui::Ui) {
        if self.extensions.is_empty() {
            ui.label(
                RichText::new("No extensions found. Use “Add Extension” to install one.")
                    .color(egui::Color32::GRAY),
            );
            return;
        }

        let mut action = None;

        egui::ScrollArea::vertical().show(ui, |ui| {
            for (index, extension) in self.extensions.iter().enumerate() {
                let is_selected = self.selected_extension == Some(index);

                CollapsingHeader::new(format!("{} v{}", extension.name, extension.version))
                    .id_source(index)
                    .default_open(is_selected)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui.button("Settings").clicked() {
                                action = Some(UiAction::OpenSettings(index));
                            }
                            if ui.button("Remove").clicked() {
                                action = Some(UiAction::ConfirmRemove(index));
                            }
                            ui.add_space(10.0);

                            if extension.has_settings {
                                ui.label(
                                    RichText::new("⚙ Has settings")
                                        .color(egui::Color32::from_rgb(0, 150, 136)),
                                );
                            }
                            if let Some(ref description) = extension.description {
                                ui.label(RichText::new(description).color(egui::Color32::GRAY));
                            }
                        });

                        ui.label(format!("Path: {}", extension.path.display()));
                        ui.label(format!("Folder: {}", extension.folder_name()));

                        if let Some(ref page) = extension.settings_page {
                            ui.label(
                                RichText::new(format!("Settings page: {page}"))
                                    .color(egui::Color32::LIGHT_BLUE),
                            );
                        }
                    });
            }
        });

        match action {
            Some(UiAction::OpenSettings(index)) => {
                self.selected_extension = Some(index);
                self.open_settings(index);
            }
            Some(UiAction::ConfirmRemove(index)) => {
                self.pending_remove = Some(index);
            }
            None => {}
        }
    }

    fn show_add_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_add_dialog {
            return;
        }

        egui::Window::new("Add Extension")
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label("Select an unpacked extension directory (with manifest.json):");
                ui.add_space(5.0);

                ui.horizontal(|ui| {
                    ui.add(TextEdit::singleline(&mut self.new_extension_path).desired_width(300.0));
                    if ui.button("Browse…").clicked() {
                        if let Some(path) = FileDialog::new().pick_folder() {
                            self.new_extension_path = path.display().to_string();
                        }
                    }
                });

                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    if ui.button("Add").clicked() {
                        self.add_extension();
                    }
                    if ui.button("Cancel").clicked() {
                        self.show_add_dialog = false;
                        self.new_extension_path.clear();
                    }
                });
            });
    }

    fn start_store_download(&mut self) {
        let Some(id) = store::parse_extension_id(&self.store_input) else {
            self.show_message(
                "Enter a Chrome Web Store link or the 32-character extension ID".to_string(),
                MessageType::Warning,
            );
            return;
        };

        if self.download_rx.is_some() {
            return;
        }

        let root = store::extensions_root(&self.extensions_dir);
        if let Err(error) = fs::create_dir_all(&root) {
            self.show_message(
                format!("Could not create {}: {error}", root.display()),
                MessageType::Error,
            );
            return;
        }

        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || store::download_and_install(&id, &root, sender));

        self.download_rx = Some(receiver);
        self.download_status = Some("Contacting Chrome Web Store…".to_string());
    }

    fn poll_download(&mut self) {
        let mut status = None;
        let mut finished = None;

        if let Some(receiver) = self.download_rx.as_ref() {
            loop {
                match receiver.try_recv() {
                    Ok(DownloadMsg::Status(update)) => status = Some(update),
                    Ok(DownloadMsg::Done(result)) => {
                        finished = Some(result);
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        finished =
                            Some(Err("the download worker stopped unexpectedly".to_string()));
                        break;
                    }
                }
            }
        }

        if let Some(status) = status {
            self.download_status = Some(status);
        }

        let Some(result) = finished else {
            return;
        };

        self.download_rx = None;
        self.download_status = None;

        match result {
            Ok(folder) => {
                self.extensions = scan_extensions(&self.extensions_dir);
                self.show_store_dialog = false;
                self.store_input.clear();
                self.show_message(
                    format!("Installed “{folder}” from Chrome Web Store"),
                    MessageType::Info,
                );
            }
            Err(error) => {
                self.show_message(
                    format!("Chrome Web Store install failed: {error}"),
                    MessageType::Error,
                );
            }
        }
    }

    fn show_store_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_store_dialog {
            return;
        }

        let downloading = self.download_rx.is_some();

        egui::Window::new("Install from Chrome Web Store")
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label("Paste a Chrome Web Store link or the 32-character extension ID:");
                ui.add_space(4.0);
                ui.add(
                    TextEdit::singleline(&mut self.store_input)
                        .desired_width(430.0)
                        .hint_text("https://chromewebstore.google.com/detail/…/<id>"),
                );

                if let Some(status) = &self.download_status {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.add(Label::new(
                            RichText::new(status).color(egui::Color32::LIGHT_BLUE),
                        ));
                    });
                }

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!downloading, egui::Button::new("Install"))
                        .clicked()
                    {
                        self.start_store_download();
                    }
                    if ui
                        .add_enabled(!downloading, egui::Button::new("Cancel"))
                        .clicked()
                    {
                        self.show_store_dialog = false;
                        self.store_input.clear();
                    }
                });

                ui.add_space(6.0);
                ui.add(Label::new(
                    RichText::new(
                        "Downloads the public CRX through Google's update service using a \
                         Chrome user agent. Free public extensions work; paid, region-locked \
                         or MV2-only ones may fail.",
                    )
                    .weak()
                    .small(),
                ));
            });
    }

    fn show_remove_dialog(&mut self, ctx: &egui::Context) {
        let Some(index) = self.pending_remove else {
            return;
        };

        let Some((name, folder)) = self
            .extensions
            .get(index)
            .map(|extension| (extension.name.clone(), extension.folder_name()))
        else {
            self.pending_remove = None;
            return;
        };

        let mut confirmed = false;
        let mut cancelled = false;

        egui::Window::new("Remove extension")
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(format!("Delete “{name}” ({folder})?"));
                ui.label(
                    RichText::new("This permanently deletes the extension folder from disk.")
                        .color(egui::Color32::from_rgb(244, 67, 54)),
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("Remove").clicked() {
                        confirmed = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancelled = true;
                    }
                });
            });

        if confirmed {
            self.remove_extension(index);
            self.pending_remove = None;
        } else if cancelled {
            self.pending_remove = None;
        }
    }
}

impl Default for ExtensionManagerApp {
    fn default() -> Self {
        Self::new()
    }
}

impl eframe::App for ExtensionManagerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_download();
        if self.download_rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Rustify Extension Manager");
            ui.add_space(10.0);

            let mut clear_message = false;
            if let Some(ref message) = self.message {
                let color = Self::message_color(&self.message_type);
                ui.horizontal(|ui| {
                    ui.add(Label::new(RichText::new(message).color(color)));
                    if ui.button("×").clicked() {
                        clear_message = true;
                    }
                });
                ui.add_space(10.0);
            }
            if clear_message {
                self.message = None;
            }

            ui.horizontal(|ui| {
                if ui.button("Add Extension").clicked() {
                    self.show_add_dialog = true;
                }
                if ui.button("Install from Store").clicked() {
                    self.show_store_dialog = true;
                }
                if ui.button("Refresh").clicked() {
                    self.extensions = scan_extensions(&self.extensions_dir);
                    self.show_message("Extensions refreshed".to_string(), MessageType::Info);
                }
                ui.add_space(10.0);
                ui.add(Label::new(
                    RichText::new(format!("Location: {}", self.extensions_dir.display())).weak(),
                ));
            });
            ui.add_space(10.0);

            ui.label(format!("Installed extensions: {}", self.extensions.len()));
            ui.add_space(5.0);

            self.show_list(ui);
        });

        self.show_add_dialog(ctx);
        self.show_store_dialog(ctx);
        self.show_remove_dialog(ctx);
    }
}
