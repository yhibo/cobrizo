//! User API. See the operation matrix for product and country restrictions.
mod models;
use crate::{Client, Error};
pub use models::{
    Address, AlternativePhone, BillData, BuyerReputation, BuyerReputationTransactions,
    BuyerReputationTransactionsWithUnits, BuyerReputationTransactionsWithoutUnits, Company,
    Context, Credit, Identification, Phone, SellerReputation, SellerReputationMetrics,
    SellerReputationMetricsRating, SellerReputationMetricsSales, SellerReputationTransactions,
    SellerReputationTransactionsRatings, Status, StatusAllowImmediatePayment, StatusBilling,
    StatusImmediatePayment, StatusShoppingCart, UserResponse,
};
use reqwest::Method;

/// User operations sharing a connection pool.
#[derive(Debug, Clone, Copy)]
pub struct Api<'a>(&'a Client);

impl Client {
    /// Access User operations.
    pub fn user(&self) -> Api<'_> {
        Api(self)
    }
}
impl<'a> Api<'a> {
    /// `GET /users/me`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn get(&self) -> Result<UserResponse, Error> {
        self.0
            .send(
                Method::GET,
                &["users", "me"],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }
}
