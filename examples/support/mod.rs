//! Shared setup for the offline QR reconciliation and webhook examples.
pub mod server;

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
        (!order.reports_live_mode()
            && &order.id == id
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

// The example sale uses ARS. Reject excess scale and overflow.
pub fn cents(amount: &Amount) -> Option<u64> {
    amount.to_minor_units(2)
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
        "id":"ORD1", "type":"qr", "external_reference":"sample_42", "live_mode":false,
        "user_id":"1001", "integration_data":{"application_id":"1002"},
        "country_code":"ARG", "currency":"ARS", "total_amount":"49.98",
        "config":{"qr":{"mode":"dynamic","external_pos_id":"POS01"}},
        "status":"created", "status_detail":"created",
        "transactions":{"payments":[{
            "id":"PAY1", "amount":"49.98", "status":"created", "status_detail":"ready_to_process",
            "live_mode":false
        }]}
    })
}

/// A synthetic payment that explicitly reports both paid amounts and zero refunded.
pub fn paid_fixture() -> Value {
    let mut receipt = order_fixture();
    receipt["status"] = json!("processed");
    receipt["status_detail"] = json!("processed");
    receipt["total_paid_amount"] = json!("49.98");
    let payment = &mut receipt["transactions"]["payments"][0];
    payment["status"] = json!("processed");
    payment["status_detail"] = json!("accredited");
    payment["paid_amount"] = json!("49.98");
    payment["refunded_amount"] = json!("0.00");
    receipt
}

/// Check the local sale and its single payment against an authenticated snapshot.
pub fn accredited(order: &Order, id: &Id, payment_id: &Id) -> bool {
    let Some(payment) = SALE.payment(order, id, payment_id) else {
        return false;
    };
    order.status == "processed"
        && matches!(
            order.status_detail.as_deref(),
            Some("processed" | "accredited")
        )
        && order.transactions.refunds.is_empty()
        && order.total_paid_amount.as_ref().and_then(cents) == Some(SALE.total_cents)
        && payment.status == "processed"
        && payment.status_detail.as_deref() == Some("accredited")
        && payment.paid_amount.as_ref().and_then(cents) == Some(SALE.total_cents)
        && payment.refunded_amount.as_ref().and_then(cents) == Some(0)
}
