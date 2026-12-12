//! Shared setup for the two offline reconciliation examples.
mod server;

pub use server::{Step, simulate};

use cobrizo::{
    Amount, Id,
    qr::{Order, Payment},
};
use serde_json::{Value, json};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

// A narrow example contract: one dynamic ARS payment, no discounts.
pub struct Sale<'a> {
    pub seller: &'a str,
    pub application: &'a str,
    pub register: &'a str,
    pub reference: &'a str,
    pub total_cents: u64,
}

impl Sale<'_> {
    pub fn payment<'a>(&self, order: &'a Order, id: &Id, payment_id: &Id) -> Option<&'a Payment> {
        let [payment] = order.transactions.payments.as_slice() else {
            return None;
        };
        let qr = &order.config.as_ref()?.qr;
        let app = order.integration_data.as_ref()?.application_id.as_ref()?;
        (&order.id == id
            && &payment.id == payment_id
            && order.user_id.as_ref()?.as_str() == self.seller
            && app.as_str() == self.application
            && order.external_reference.as_deref()? == self.reference
            && order.kind.as_deref()? == "qr"
            && qr.external_pos_id == self.register
            && qr.mode.as_deref()? == "dynamic"
            && order.country_code.as_deref()? == "ARG"
            && order.currency.as_ref()?.as_str() == "ARS"
            && order.discounts.is_none()
            && payment.discounts.is_empty()
            && cents(order.total_amount.as_ref()?)? == self.total_cents
            && cents(&payment.amount)? == self.total_cents)
            .then_some(payment)
    }
}

// Amount has already validated the digits. Never round sub-cent amounts.
pub fn cents(amount: &Amount) -> Option<u64> {
    let (pesos, fraction) = amount
        .as_str()
        .split_once('.')
        .unwrap_or((amount.as_str(), ""));
    let minor = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<u64>().ok()? * 10,
        2 => fraction.parse().ok()?,
        _ => return None,
    };
    pesos
        .parse::<u64>()
        .ok()?
        .checked_mul(100)?
        .checked_add(minor)
}

pub const SALE: Sale<'static> = Sale {
    seller: "1001",
    application: "1002",
    register: "POS01",
    reference: "sample_42",
    total_cents: 4998,
};

// Independent wire fixture for the authenticated GET. Never log payloads.
pub fn order_fixture() -> Value {
    json!({
        "id":"ORD1", "type":"qr", "external_reference":"sample_42",
        "user_id":"1001", "integration_data":{"application_id":"1002"},
        "country_code":"ARG", "currency":"ARS", "total_amount":"49.98",
        "config":{"qr":{"mode":"dynamic","external_pos_id":"POS01"}},
        "status":"created", "status_detail":"created",
        "transactions":{"payments":[{
            "id":"PAY1", "amount":"49.98", "status":"created", "status_detail":"ready_to_process"
        }]}
    })
}
