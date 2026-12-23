//! L'application Project-On (egui) : la régie de la bêta 3.0.

pub mod app;
pub mod bible_manager;
pub mod data;
pub mod designs;
pub mod gallery;
pub mod global_search;
pub mod gpu;
pub mod history;
pub mod hymn_editor;
pub use po_ui::icons;
pub mod library;
pub mod maintenance;
pub mod media;
pub mod notice;
pub mod obs;
pub mod office;
pub mod outputs;
pub mod overlay;
pub mod pdf_import;
pub mod playlist;
pub mod programme;
pub mod projector;
pub mod quote;
pub mod recent;
pub mod recovery;
pub mod restore;
pub mod rows;
pub mod screens;
/// La recherche, partagée avec MEDITATION.
pub use po_search as search;
pub mod service;
pub mod settings_page;
pub mod shortcuts;
pub mod stage;
pub mod theme;
pub mod transfer;
pub mod updater;
pub mod video;
pub mod web;
pub use po_ui::widgets;
pub mod worker;

pub use app::{App, Boot, Config};
