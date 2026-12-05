//! GUI-neutral session layer between a freeRGB frontend and `freergbd`.
//!
//! All device, protocol and hardware logic lives in the daemon (reached via
//! `freergb-client`). This crate holds the remaining frontend-side logic that
//! every GUI needs, independent of the toolkit (Tauri, egui, ...):
//!
//! - [`queue`]: allowlisted, strictly ordered daemon command queue with setter
//!   coalescing.
//! - [`poller`]: state poller that reports only slices that changed.
//!
//! A frontend plugs in its own transport (`call`), event sink (`emit`) and
//! visibility check (`hidden`); nothing here depends on a UI framework.

pub mod poller;
pub mod queue;
