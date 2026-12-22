//! Media source types for uploading images, videos, and other media to Tumblr
//!
//! This module provides types for specifying media to upload when creating or editing posts.

use crate::{CrabError, CrabResult};
use camino::Utf8Path;

/// A source of media data to upload to Tumblr
///
/// MediaSource can be created from file paths or byte data, with automatic
/// MIME type detection from file extensions.
///
/// # Examples
///
/// ```no_run
/// # use crabrave::media::MediaSource;
/// // From file path (auto-detects filename and MIME type)
/// let source = MediaSource::from_path("/path/to/image.jpg")?;
///
/// // From bytes with explicit filename
/// let bytes = vec![0u8; 1024];
/// let source = MediaSource::from_bytes("photo.jpg", bytes);
///
/// // Override MIME type
/// let source = MediaSource::from_bytes("image.data", vec![0u8; 1024])
///     .with_mime_type("image/jpeg");
/// # Ok::<(), crabrave::CrabError>(())
/// ```
#[derive(Debug, Clone)]
pub struct MediaSource {
    filename: String,
    mime_type: Option<String>,
    data: Vec<u8>,
}

impl MediaSource {
    /// Creates a MediaSource by reading a file
    ///
    /// Automatically extracts the filename and detects MIME type from the file extension.
    ///
    /// The file is read in full, synchronously, at construction time — never
    /// inside the async request path, which keeps the library free of
    /// blocking I/O inside futures regardless of async runtime. To avoid the
    /// synchronous read entirely, load the file with your runtime's async
    /// file API and use [`from_bytes`](Self::from_bytes) instead.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the media file
    ///
    /// # Errors
    ///
    /// Returns [`CrabError::Io`](crate::CrabError::Io) if the file cannot be read.
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use crabrave::media::MediaSource;
    /// let source = MediaSource::from_path("/path/to/video.mp4")?;
    /// # Ok::<(), crabrave::CrabError>(())
    /// ```
    // Standard paths don't convert to camino's, so requiring those would reject
    // the paths callers get from std and most other crates.
    #[allow(clippy::disallowed_types)]
    pub fn from_path(path: impl AsRef<std::path::Path>) -> CrabResult<Self> {
        let path = path.as_ref();
        let filename = path
            .file_name()
            .map_or_else(|| "file".into(), |name| name.to_string_lossy())
            .into_owned();
        let mime_type = detect_mime_type_from_filename(&filename);
        let data = fs_err::read(path)?;

        Ok(Self {
            filename,
            mime_type,
            data,
        })
    }

    /// Creates a MediaSource from bytes
    ///
    /// Automatically detects MIME type from the filename extension.
    ///
    /// # Arguments
    ///
    /// * `filename` - Name for the file (used for MIME type detection)
    /// * `data` - Binary data to upload
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use crabrave::media::MediaSource;
    /// let bytes = std::fs::read("/path/to/image.jpg").unwrap();
    /// let source = MediaSource::from_bytes("image.jpg", bytes);
    /// ```
    pub fn from_bytes(filename: impl Into<String>, data: impl Into<Vec<u8>>) -> Self {
        let filename = filename.into();
        let mime_type = detect_mime_type_from_filename(&filename);

        Self {
            filename,
            mime_type,
            data: data.into(),
        }
    }

    /// Overrides the MIME type
    ///
    /// By default, MIME type is auto-detected from the filename extension.
    /// Use this method to specify a different MIME type.
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use crabrave::media::MediaSource;
    /// let source = MediaSource::from_bytes("data.bin", vec![0u8; 100])
    ///     .with_mime_type("image/png");
    /// ```
    pub fn with_mime_type(mut self, mime_type: impl Into<String>) -> Self {
        self.mime_type = Some(mime_type.into());
        self
    }

    /// Gets the filename
    pub(crate) fn filename(&self) -> &str {
        &self.filename
    }

    /// Gets the MIME type, if set
    pub(crate) fn mime_type(&self) -> Option<&str> {
        self.mime_type.as_deref()
    }

    /// Consumes the source, returning its bytes
    pub(crate) fn into_bytes(self) -> Vec<u8> {
        self.data
    }
}

/// Media attached to a post builder, keyed by the identifier its block uses
#[derive(Debug, Default)]
pub(crate) struct MediaUploads {
    sources: Vec<(String, MediaSource)>,
    next_id: usize,
}

impl MediaUploads {
    /// Returns an identifier that no upload uses yet
    pub(crate) fn generate_identifier(&mut self) -> String {
        loop {
            let identifier = format!("media_{}", self.next_id);
            self.next_id += 1;
            if !self.contains(&identifier) {
                return identifier;
            }
        }
    }

    /// Attaches a source. Conflicts are reported by [`into_parts`](Self::into_parts).
    pub(crate) fn insert(&mut self, identifier: String, source: MediaSource) {
        self.sources.push((identifier, source));
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.sources.is_empty()
    }

    pub(crate) fn contains(&self, identifier: &str) -> bool {
        self.sources.iter().any(|(id, _)| id == identifier)
    }

    /// Returns the form parts to upload alongside `content`, in insertion order
    ///
    /// # Errors
    ///
    /// Returns [`CrabError::InvalidParameter`] if an identifier is reserved,
    /// malformed, used twice, or not referenced by any block in `content`.
    pub(crate) fn into_parts(
        self,
        content: &serde_json::Value,
    ) -> CrabResult<Vec<(String, MediaSource)>> {
        let invalid = |identifier: &str, problem: &str| {
            CrabError::InvalidParameter(format!("media identifier {identifier:?} {problem}"))
        };

        for (i, (identifier, _)) in self.sources.iter().enumerate() {
            if identifier == "json" {
                return Err(invalid(identifier, "is reserved for the request body"));
            }
            if !is_plain_form_name(identifier) {
                return Err(invalid(
                    identifier,
                    "contains characters that cannot be sent as a form field name",
                ));
            }
            if self.sources[..i].iter().any(|(id, _)| id == identifier) {
                return Err(invalid(identifier, "is used by more than one upload"));
            }
            if !references_identifier(content, identifier) {
                return Err(invalid(identifier, "is not used by any content block"));
            }
        }
        Ok(self.sources)
    }
}

/// Whether reqwest sends `name` as a plain `name="..."` form parameter
///
/// Any other name is sent as `name*=utf-8''...`, which RFC 7578 does not allow
/// for form data, so the server may not match it to its block.
fn is_plain_form_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_graphic() && !br##""#<>`?{}/%"##.contains(&b))
}

/// Whether any object nested in `value` has this `identifier`
fn references_identifier(value: &serde_json::Value, identifier: &str) -> bool {
    match value {
        serde_json::Value::Object(map) => {
            map.get("identifier").and_then(|v| v.as_str()) == Some(identifier)
                || map.values().any(|v| references_identifier(v, identifier))
        }
        serde_json::Value::Array(items) => {
            items.iter().any(|v| references_identifier(v, identifier))
        }
        _ => false,
    }
}

/// Detects MIME type from a filename extension
///
/// Returns `None` if the extension is not recognized.
fn detect_mime_type_from_filename(filename: &str) -> Option<String> {
    let extension = Utf8Path::new(filename)
        .extension()
        .map(|e| e.to_lowercase())?;

    let mime_type = match extension.as_str() {
        // Images
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",

        // Videos
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "ogv" => "video/ogg",
        "mov" => "video/quicktime",
        "avi" => "video/x-msvideo",
        "wmv" => "video/x-ms-wmv",
        "flv" => "video/x-flv",
        "mkv" => "video/x-matroska",
        "m4v" => "video/x-m4v",

        // Audio
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "aac" => "audio/aac",
        "m4a" => "audio/mp4",
        "wma" => "audio/x-ms-wma",

        _ => return None,
    };

    Some(mime_type.to_string())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn test_from_bytes() {
        let data = vec![1, 2, 3, 4];
        let source = MediaSource::from_bytes("image.jpg", data.clone());

        assert_eq!(source.filename(), "image.jpg");
        assert_eq!(source.mime_type(), Some("image/jpeg"));
        assert_eq!(source.into_bytes(), data);
    }

    #[test]
    fn test_from_path_reads_file() {
        let path = std::env::temp_dir().join("crabrave_media_from_path_test.jpg");
        fs_err::write(&path, b"fake image data").unwrap();

        let source = MediaSource::from_path(&path).unwrap();
        fs_err::remove_file(&path).ok();

        assert_eq!(source.filename(), "crabrave_media_from_path_test.jpg");
        assert_eq!(source.mime_type(), Some("image/jpeg"));
        assert_eq!(source.into_bytes(), b"fake image data");
    }

    #[test]
    fn test_from_path_accepts_camino_paths() {
        let missing = "/nonexistent/crabrave/file.jpg";
        for result in [
            MediaSource::from_path(Utf8Path::new(missing)),
            MediaSource::from_path(camino::Utf8PathBuf::from(missing)),
        ] {
            assert!(matches!(result, Err(crate::CrabError::Io(_))));
        }
    }

    #[test]
    fn test_from_path_missing_file() {
        let result = MediaSource::from_path("/nonexistent/crabrave/file.jpg");
        assert!(matches!(result, Err(crate::CrabError::Io(_))));
    }

    #[test]
    fn test_with_mime_type() {
        let source = MediaSource::from_bytes("file.bin", vec![1, 2, 3])
            .with_mime_type("application/octet-stream");

        assert_eq!(source.mime_type(), Some("application/octet-stream"));
    }

    #[test]
    fn test_detect_mime_type_images() {
        assert_eq!(
            detect_mime_type_from_filename("photo.jpg"),
            Some("image/jpeg".to_string())
        );
        assert_eq!(
            detect_mime_type_from_filename("image.PNG"),
            Some("image/png".to_string())
        );
        assert_eq!(
            detect_mime_type_from_filename("animation.gif"),
            Some("image/gif".to_string())
        );
    }

    #[test]
    fn test_detect_mime_type_videos() {
        assert_eq!(
            detect_mime_type_from_filename("video.mp4"),
            Some("video/mp4".to_string())
        );
        assert_eq!(
            detect_mime_type_from_filename("clip.WEBM"),
            Some("video/webm".to_string())
        );
    }

    #[test]
    fn test_detect_mime_type_audio() {
        assert_eq!(
            detect_mime_type_from_filename("song.mp3"),
            Some("audio/mpeg".to_string())
        );
        assert_eq!(
            detect_mime_type_from_filename("track.flac"),
            Some("audio/flac".to_string())
        );
    }

    #[test]
    fn test_detect_mime_type_unknown() {
        assert_eq!(detect_mime_type_from_filename("file.xyz"), None);
        assert_eq!(detect_mime_type_from_filename("noextension"), None);
    }
}
