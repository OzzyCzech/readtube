//! ReadTube retrieves the existing captions of YouTube videos through YouTube's unofficial
//! InnerTube API and formats them as text, Markdown, JSON, SRT or WebVTT.
//!
//! The crate is the `readtube` command; the library exists for its tests and has no stable API.

pub mod cli;
pub mod error;
pub mod formatters;
pub mod http;
pub mod js;
pub mod transcript;
pub mod types;
pub mod youtube;
