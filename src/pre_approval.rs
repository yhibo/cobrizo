//! PreApproval API. See the operation matrix for product and country restrictions.
mod models;
use crate::{Client, Error};
pub use models::{
    AutoRecurringRequest, AutoRecurringResponse, AutoRecurringWithFreeTrial, Create, FreeTrial,
    Paging, PreApprovalResponse, PreApprovalResults, PreApprovalSearchResponse,
    PreApprovalUpdateResponse, Search, SummarizedResponse, Update, UpdateAutoRecurringRequest,
};
use reqwest::Method;

/// PreApproval operations sharing a connection pool.
#[derive(Debug, Clone, Copy)]
pub struct Api<'a>(&'a Client);

impl Client {
    /// Access PreApproval operations.
    pub fn pre_approval(&self) -> Api<'_> {
        Api(self)
    }
}
impl<'a> Api<'a> {
    /// `POST /preapproval`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn create(
        &self,
        input: &Create,
        key: &crate::IdempotencyKey,
    ) -> Result<PreApprovalResponse, Error> {
        self.0
            .send(
                Method::POST,
                &["preapproval"],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }

    /// `GET /preapproval/{id}`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn get(&self, id: &crate::Id) -> Result<PreApprovalResponse, Error> {
        self.0
            .send(
                Method::GET,
                &["preapproval", id.as_str()],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }

    /// `GET /preapproval/search`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn search(&self, input: &Search) -> Result<PreApprovalSearchResponse, Error> {
        self.0
            .send(
                Method::GET,
                &["preapproval", "search"],
                Some(&input.query()?),
                None::<&()>,
                None,
            )
            .await
    }

    /// `PUT /preapproval/{id}`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn update(
        &self,
        id: &crate::Id,
        input: &Update,
        key: &crate::IdempotencyKey,
    ) -> Result<PreApprovalUpdateResponse, Error> {
        self.0
            .send(
                Method::PUT,
                &["preapproval", id.as_str()],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }
}

crate::pagination::cursor!(PreApprovalResults);
