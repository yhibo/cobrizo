//! PreApprovalPlan API. See the operation matrix for product and country restrictions.
mod models;
use crate::{Client, Error};
pub use models::{
    AutoRecurring, Create, FreeTrial, PaymentMethod, PaymentMethodsAllowed, PaymentType,
    PreApprovalPlanResponse, PreApprovalPlanSearchPaging, PreApprovalPlanSearchResponse, Search,
    Update,
};
use reqwest::Method;

/// PreApprovalPlan operations sharing a connection pool.
#[derive(Debug, Clone, Copy)]
pub struct Api<'a>(&'a Client);

impl Client {
    /// Access PreApprovalPlan operations.
    pub fn pre_approval_plan(&self) -> Api<'_> {
        Api(self)
    }
}
impl<'a> Api<'a> {
    /// `POST /preapproval_plan`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn create(
        &self,
        input: &Create,
        key: &crate::IdempotencyKey,
    ) -> Result<PreApprovalPlanResponse, Error> {
        self.0
            .send(
                Method::POST,
                &["preapproval_plan"],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }

    /// `GET /preapproval_plan/{preApprovalPlanId}`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn get(
        &self,
        pre_approval_plan_id: &crate::Id,
    ) -> Result<PreApprovalPlanResponse, Error> {
        self.0
            .send(
                Method::GET,
                &["preapproval_plan", pre_approval_plan_id.as_str()],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }

    /// `PUT /preapproval_plan/{id}`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn update(
        &self,
        id: &crate::Id,
        input: &Update,
        key: &crate::IdempotencyKey,
    ) -> Result<PreApprovalPlanResponse, Error> {
        self.0
            .send(
                Method::PUT,
                &["preapproval_plan", id.as_str()],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }

    /// `GET /preapproval_plan/search`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn search(&self, input: &Search) -> Result<PreApprovalPlanSearchResponse, Error> {
        self.0
            .send(
                Method::GET,
                &["preapproval_plan", "search"],
                Some(&input.query()?),
                None::<&()>,
                None,
            )
            .await
    }
}

crate::pagination::cursor!(PreApprovalPlanResponse);
