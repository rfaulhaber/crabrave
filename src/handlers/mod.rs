//! API modules for different endpoint categories

pub mod blog;
pub mod communities;
pub mod following;
pub mod likes;
pub mod posts;
pub mod tagged;
pub mod user;

pub use blog::Blogs;
pub use communities::Communities;
pub use tagged::Tagged;
pub use user::Users;

use crate::{CrabError, CrabResult};

/// Joins values for a field that Tumblr splits at commas
///
/// # Errors
///
/// Returns [`CrabError::InvalidParameter`] if a value contains a comma, because
/// Tumblr would read it as two values.
pub(crate) fn comma_list(kind: &str, values: &[String]) -> CrabResult<String> {
    match values.iter().find(|value| value.contains(',')) {
        Some(value) => Err(CrabError::InvalidParameter(format!(
            "{kind} {value:?} contains a comma, which Tumblr uses to separate them"
        ))),
        None => Ok(values.join(",")),
    }
}
