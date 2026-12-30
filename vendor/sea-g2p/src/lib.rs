//! Rust core of sea-g2p: Vietnamese text normalization and grapheme-to-phoneme
//! conversion, exposed to Python through PyO3.
//!
//! Two independent stages, usable together or apart:
//!
//!   - [`vi_normalizer`] rewrites raw text into something pronounceable —
//!     numbers, dates, units, abbreviations, formulas, URLs. Its module docs
//!     describe the staged pipeline and the ordering contract between stages.
//!   - [`g2p`] maps normalized text to phonemes, resolving Vietnamese and
//!     English readings for the same token from surrounding context.
//!
//! [`punc`] holds the shared trailing-punctuation rule, applied at chunk
//! boundaries by both stages.
//!
//! # Layout
//!
//! - [`core`] — language-agnostic infrastructure: the memory-mapped phoneme
//!   dictionary and the generic abbreviation table.
//! - [`lang`] — one module per language (`vi`, `en`, `th`), each owning its
//!   own tables and rules.
//! - [`g2p`] — the shared engine that turns normalized Latin-script text into
//!   phonemes, resolving Vietnamese/English per token from context.
//!
//! Tests live in `tests/`, not beside the code: `tests/*.rs` for Rust,
//! `tests/python/` for the Python end-to-end suite.

pub mod core;
pub mod g2p;
pub mod lang;
pub mod punc;
