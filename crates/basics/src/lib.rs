//! Small things that everybody knows how to do, so that no library is needed for them: sound files,
//! zip files, base64 and SHA-256. Only what the studio uses of them.
pub mod base64;
pub mod sha256;
pub mod wav;
pub mod zip;

/// What is wrong with a file.
fn bad(what: impl Into<String>) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, what.into())
}
