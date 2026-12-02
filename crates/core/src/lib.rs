//! `largsform-core`: the Tauri-independent conversion engine (Constitution III).
//!
//! Pipeline: [`decode`] → [`normalize`] → [`encode`], composed per format pair by
//! [`converter::PipelineConverter`] and discovered through [`registry::Registry`].
#![forbid(unsafe_code)]

pub mod converter;
pub mod decode;
pub mod encode;
pub mod error;
pub mod format;
pub mod job;
pub mod metadata;
pub mod normalize;
pub mod output;
pub mod registry;
