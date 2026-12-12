//! IdentificationType API. See the operation matrix for product and country restrictions.
mod models;
use crate::{Client, Error};
pub use models::IdentificationTypeResponse;
use reqwest::Method;

/// IdentificationType operations sharing a connection pool.
#[derive(Debug, Clone, Copy)]
pub struct Api<'a>(&'a Client);

impl Client {
    /// Access IdentificationType operations.
    pub fn identification_type(&self) -> Api<'_> {
        Api(self)
    }
}
impl<'a> Api<'a> {
    /// `GET /v1/identification_types`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn list(&self) -> Result<Vec<IdentificationTypeResponse>, Error> {
        self.0
            .send(
                Method::GET,
                &["v1", "identification_types"],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }
}
