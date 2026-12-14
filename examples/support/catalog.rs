//! A method-only credit quote uses no BIN, issuer or card-specific settings.
use cobrizo::{Id, payment_method::PaymentMethodResponse};

/// Repeated IDs are possible. Validate every matching record before using the
/// shared ID. Never select an issuer, card rule or limit from an arbitrary row.
pub fn active_credit_id(
    methods: &[PaymentMethodResponse],
    expected: &str,
) -> Result<Id, &'static str> {
    let mut candidates = methods
        .iter()
        .filter(|m| m.id.as_str() == expected)
        .peekable();
    let id = candidates
        .peek()
        .ok_or("missing payment method")?
        .id
        .clone();
    let mut active = true;
    let mut credit = true;
    for method in candidates {
        active &= method.status.as_deref() == Some("active");
        credit &= method.payment_type_id.as_deref() == Some("credit_card");
    }
    if !active {
        return Err("payment status absent or inactive");
    }
    if !credit {
        return Err("payment type absent or different from credit card");
    }
    Ok(id)
}
