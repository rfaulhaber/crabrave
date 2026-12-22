//! Building request paths from caller-supplied values

use crate::{CrabError, CrabResult};

/// Joins path segments, percent-encoding each one
///
/// `:` is left as is. It is legal in a segment, and every blog UUID contains
/// one.
///
/// # Errors
///
/// Returns [`CrabError::InvalidParameter`] for an empty, `.` or `..` segment.
/// Each would send the request to a different route, and URL parsers resolve
/// dot segments even when they are percent-encoded.
pub(crate) fn api_path(segments: &[&str]) -> CrabResult<String> {
    let mut path = String::new();
    for segment in segments {
        if matches!(*segment, "" | "." | "..") {
            return Err(CrabError::InvalidParameter(format!(
                "{segment:?} cannot be used in a request path"
            )));
        }
        if !path.is_empty() {
            path.push('/');
        }
        path.push_str(&urlencoding::encode(segment).replace("%3A", ":"));
    }
    Ok(path)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_segments_are_unchanged() {
        assert_eq!(
            api_path(&["blog", "t:abc_-123", "posts", "456"]).unwrap(),
            "blog/t:abc_-123/posts/456"
        );
        assert_eq!(
            api_path(&["blog", "staff.tumblr.com", "info"]).unwrap(),
            "blog/staff.tumblr.com/info"
        );
    }

    #[test]
    fn delimiters_are_encoded() {
        assert_eq!(
            api_path(&["a/b", "c?d", "e#f"]).unwrap(),
            "a%2Fb/c%3Fd/e%23f"
        );
        assert_eq!(api_path(&["%3A"]).unwrap(), "%253A");
    }

    #[test]
    fn segments_that_would_change_the_route_are_rejected() {
        for segment in ["", ".", ".."] {
            assert!(matches!(
                api_path(&["communities", segment]),
                Err(CrabError::InvalidParameter(_))
            ));
        }
    }
}
