//! Customer API. See the operation matrix for product and country restrictions.
mod models;
use crate::{Client, Error};
pub use models::{
    Create, CreateCard, CustomerAddressCity, CustomerAddressRequest, CustomerCardCardholder,
    CustomerCardIssuer, CustomerCardPaymentMethod, CustomerCardResponse, CustomerCardSecurityCode,
    CustomerDefaultAddress, CustomerResponse, CustomerSearchResultsPage, Identification, Paging,
    Phone, Search, Update,
};
use reqwest::Method;

/// Customer operations sharing a connection pool.
#[derive(Debug, Clone, Copy)]
pub struct Api<'a>(&'a Client);

impl Client {
    /// Access Customer operations.
    pub fn customer(&self) -> Api<'_> {
        Api(self)
    }
}
impl<'a> Api<'a> {
    /// `POST /v1/customers`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn create(
        &self,
        input: &Create,
        key: &crate::IdempotencyKey,
    ) -> Result<CustomerResponse, Error> {
        self.0
            .send(
                Method::POST,
                &["v1", "customers"],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }

    /// `GET /v1/customers/{customerId}`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn get(&self, customer_id: &crate::Id) -> Result<CustomerResponse, Error> {
        self.0
            .send(
                Method::GET,
                &["v1", "customers", customer_id.as_str()],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }

    /// `DELETE /v1/customers/{customerId}`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn remove(
        &self,
        customer_id: &crate::Id,
        key: &crate::IdempotencyKey,
    ) -> Result<CustomerResponse, Error> {
        self.0
            .send(
                Method::DELETE,
                &["v1", "customers", customer_id.as_str()],
                None::<&()>,
                None::<&()>,
                Some(key),
            )
            .await
    }

    /// `PUT /v1/customers/{customerId}`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn update(
        &self,
        customer_id: &crate::Id,
        input: &Update,
        key: &crate::IdempotencyKey,
    ) -> Result<CustomerResponse, Error> {
        self.0
            .send(
                Method::PUT,
                &["v1", "customers", customer_id.as_str()],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }

    /// `GET /v1/customers/search`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn search(&self, input: &Search) -> Result<CustomerSearchResultsPage, Error> {
        self.0
            .send(
                Method::GET,
                &["v1", "customers", "search"],
                Some(input),
                None::<&()>,
                None,
            )
            .await
    }

    /// `POST /v1/customers/{customerId}/cards`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn create_card(
        &self,
        customer_id: &crate::Id,
        input: &CreateCard,
        key: &crate::IdempotencyKey,
    ) -> Result<CustomerCardResponse, Error> {
        self.0
            .send(
                Method::POST,
                &["v1", "customers", customer_id.as_str(), "cards"],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }

    /// `GET /v1/customers/{customerId}/cards/{cardId}`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn get_card(
        &self,
        customer_id: &crate::Id,
        card_id: &crate::Id,
    ) -> Result<CustomerCardResponse, Error> {
        self.0
            .send(
                Method::GET,
                &[
                    "v1",
                    "customers",
                    customer_id.as_str(),
                    "cards",
                    card_id.as_str(),
                ],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }

    /// `DELETE /v1/customers/{customerId}/cards/{cardId}`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn remove_card(
        &self,
        customer_id: &crate::Id,
        card_id: &crate::Id,
        key: &crate::IdempotencyKey,
    ) -> Result<CustomerCardResponse, Error> {
        self.0
            .send(
                Method::DELETE,
                &[
                    "v1",
                    "customers",
                    customer_id.as_str(),
                    "cards",
                    card_id.as_str(),
                ],
                None::<&()>,
                None::<&()>,
                Some(key),
            )
            .await
    }

    /// `GET /v1/customers/{customerId}/cards`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn list_cards(
        &self,
        customer_id: &crate::Id,
    ) -> Result<Vec<CustomerCardResponse>, Error> {
        self.0
            .send(
                Method::GET,
                &["v1", "customers", customer_id.as_str(), "cards"],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }

    /// Load matching results lazily. Stops on an empty page or when the total is reached.
    pub fn search_all(&self, query: &Search) -> Results<'a> {
        Results {
            api: *self,
            query: query.clone(),
            items: Vec::new().into_iter(),
            done: false,
        }
    }
}

/// A lazy cursor with an independent offset. Dropping the cursor stops further reads.
#[derive(Debug)]
pub struct Results<'a> {
    api: Api<'a>,
    query: Search,
    items: std::vec::IntoIter<CustomerResponse>,
    done: bool,
}
impl Results<'_> {
    /// Return the next item, fetching one page if needed.
    /// # Errors
    /// Propagates retrieval errors without advancing the offset.
    pub async fn next(&mut self) -> Result<Option<CustomerResponse>, Error> {
        if let Some(item) = self.items.next() {
            return Ok(Some(item));
        }
        if self.done {
            return Ok(None);
        }
        let offset = self.query.offset.unwrap_or_default();
        self.query.offset = Some(offset);
        self.query.limit.get_or_insert(100);
        let page = self.api.search(&self.query).await?;
        let items = page.results.unwrap_or_default();
        let next = offset
            .checked_add(items.len() as u64)
            .ok_or(Error::InvalidInput("pagination overflow"))?;
        self.done = items.is_empty()
            || page
                .paging
                .and_then(|p| p.total)
                .is_some_and(|total| next >= total);
        self.query.offset = Some(next);
        self.items = items.into_iter();
        Ok(self.items.next())
    }
}
