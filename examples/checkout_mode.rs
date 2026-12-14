//! Replay synthetic observations for one test checkout at a time, entirely in memory.
//! No credentials, browser tokens, URLs, network requests or payment decisions.
//! Only feed this record after checking the source, application, seller and sale.
//! Persist it with that sale. An unrelated sale gets its own record.

use cobrizo::{
    order::OrderResponse,
    payment::PaymentSearch,
    preference::{PreferenceResponse, PreferenceSearchResponse},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Order,
    OrderPayment,
    PaymentCandidate,
    Preference,
    PreferenceSearch,
    Fields,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Observation {
    Unreported,
    ReportsTest,
    ReportsLive,
    // A required flag, key binding or unique candidate was not established.
    Inconclusive,
}

#[derive(Default)]
struct Review {
    // Keep only the origin and classification. Never store a raw Fields response.
    history: Vec<(Source, Observation)>,
}

impl Review {
    fn record(&mut self, source: Source, mode: Option<bool>) {
        let finding = match mode {
            Some(true) => Observation::ReportsLive,
            Some(false) => Observation::ReportsTest,
            None if matches!(
                source,
                Source::Order | Source::OrderPayment | Source::Preference
            ) =>
            {
                Observation::Unreported
            }
            None => Observation::Inconclusive,
        };
        self.history.push((source, finding));
    }

    fn order(&mut self, receipt: &OrderResponse) {
        self.record(Source::Order, receipt.live_mode);
        if let Some(payments) = receipt
            .transactions
            .as_ref()
            .and_then(|t| t.payments.as_ref())
        {
            for payment in payments {
                self.record(Source::OrderPayment, payment.live_mode);
            }
        }
    }

    // Only for reconciliation after a payment has been reported. An empty
    // pre-payment poll is expected and does not belong here. First check seller,
    // reference, amount, currency and time window. A match is still a candidate.
    // Do not equate a Payments ID with a transaction ID from Orders.
    fn payment_search_after_reported_payment(&mut self, page: &PaymentSearch) {
        let mode = match (page.paging.as_ref(), page.results.as_deref()) {
            (Some(paging), Some([hit]))
                if paging.total == Some(1)
                    && paging.offset.is_none_or(|n| n == 0)
                    && paging.limit != Some(0)
                    && hit.id.is_some() =>
            {
                hit.live_mode
            }
            _ => None,
        };
        self.record(Source::PaymentCandidate, mode);
    }

    // Check application, seller, reference and site independently. The GET may
    // omit the flag. Search must match the same preference and include a flag.
    fn preference(&mut self, receipt: &PreferenceResponse, page: &PreferenceSearchResponse) {
        self.record(Source::Preference, receipt.live_mode);
        let mode = page
            .single_result()
            .filter(|hit| hit.id.as_ref() == Some(&receipt.id))
            .and_then(|hit| hit.live_mode);
        self.record(Source::PreferenceSearch, mode);
    }

    // Compare the returned public key to the expected, nonempty test key in the
    // browser. A browser observation can stop a test but cannot authorize one.
    fn fields(&mut self, same_public_key: bool, mode: Option<bool>) {
        if !same_public_key {
            self.history
                .push((Source::Fields, Observation::Inconclusive));
            if mode != Some(true) {
                return;
            }
        }
        self.record(Source::Fields, mode);
    }

    // An absence of blockers here never proves the environment or a payment.
    fn first_blocker(&self) -> Option<Source> {
        self.history.iter().find_map(|&(source, finding)| {
            matches!(
                finding,
                Observation::ReportsLive | Observation::Inconclusive
            )
            .then_some(source)
        })
    }
}

fn main() -> Result<(), serde_json::Error> {
    // Replay already collected observations. Do not issue additional requests
    // just to reproduce a conflict or to try to clear a previous flag.
    let order: OrderResponse = serde_json::from_str(
        r#"{"id":"order-local","status":"processed","transactions":{
        "payments":[{"id":"transaction-local","status":"processed","status_detail":"accredited"}]}}"#,
    )?;
    let page = serde_json::from_str(
        r#"{"paging":{"total":1},"results":[{"id":701,"status":"approved","live_mode":true}]}"#,
    )?;
    let mut hosted = Review::default();
    hosted.order(&order);
    hosted.payment_search_after_reported_payment(&page);
    hosted.order(&order);
    assert_eq!(hosted.first_blocker(), Some(Source::PaymentCandidate));

    let mut preference = Review::default();
    preference.preference(
        &serde_json::from_str(r#"{"id":"pref-local"}"#)?,
        &serde_json::from_str(r#"{"total":1,"elements":[{"id":"pref-local","live_mode":true}]}"#)?,
    );
    assert_eq!(preference.first_blocker(), Some(Source::PreferenceSearch));

    let mut card = Review::default();
    card.fields(true, Some(true));
    assert_eq!(card.first_blocker(), Some(Source::Fields));
    println!("Three synthetic checkouts held for review. No payment attempted.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_three_separate_test_contexts() {
        main().unwrap();
    }

    #[test]
    fn later_reads_cannot_clear_a_candidate_conflict() {
        let mut review = Review::default();
        review.payment_search_after_reported_payment(
            &serde_json::from_str(
                r#"{"paging":{"total":1},"results":[{"id":701,"live_mode":true}]}"#,
            )
            .unwrap(),
        );
        for flag in ["", r#","live_mode":false"#] {
            review
                .order(&serde_json::from_str(&format!(r#"{{"id":"order-local"{flag}}}"#)).unwrap());
        }
        assert_eq!(review.first_blocker(), Some(Source::PaymentCandidate));
        assert_eq!(review.history.len(), 3);
        assert_eq!(Review::default().first_blocker(), None);
    }

    #[test]
    fn inspect_every_payment_and_keep_the_first_blocker() {
        let mut review = Review::default();
        review.order(
            &serde_json::from_str(
                r#"{"id":"order-local","live_mode":false,"transactions":{
            "payments":[{"live_mode":false},{"live_mode":true}]}}"#,
            )
            .unwrap(),
        );
        assert_eq!(review.first_blocker(), Some(Source::OrderPayment));
    }

    #[test]
    fn a_missing_flag_or_an_ambiguous_search_cannot_confirm_a_test() {
        for body in [
            r#"{"total":1,"elements":[{"id":"pref-local"}]}"#,
            r#"{"total":1,"paging":{"total":2},"elements":[{"id":"pref-local","live_mode":false}]}"#,
            r#"{"total":1,"elements":[{"live_mode":false}]}"#,
            r#"{"total":1,"elements":[{"id":"other","live_mode":false}]}"#,
            r#"{"total":2,"elements":[{"live_mode":false}]}"#,
            r#"{"total":1,"elements":[{"live_mode":false},{"live_mode":false}]}"#,
            r#"{}"#,
        ] {
            let mut review = Review::default();
            review.preference(
                &serde_json::from_str(r#"{"id":"pref-local"}"#).unwrap(),
                &serde_json::from_str(body).unwrap(),
            );
            assert_eq!(review.first_blocker(), Some(Source::PreferenceSearch));
        }
        for body in [
            r#"{"paging":{"total":0},"results":[]}"#,
            r#"{"paging":{"total":1},"results":[{"live_mode":false}]}"#,
            r#"{"paging":{"total":2},"results":[{"id":702,"live_mode":false}]}"#,
            r#"{"paging":{"total":1,"offset":1},"results":[{"id":702,"live_mode":false}]}"#,
            r#"{"paging":{"total":1,"limit":0},"results":[{"id":702,"live_mode":false}]}"#,
            r#"{"paging":{"total":1},"results":[{"id":702}]}"#,
        ] {
            let mut review = Review::default();
            review.payment_search_after_reported_payment(&serde_json::from_str(body).unwrap());
            assert_eq!(review.first_blocker(), Some(Source::PaymentCandidate));
        }
    }

    #[test]
    fn a_direct_preference_conflict_survives_a_matching_test_search() {
        let page = serde_json::from_str(
            r#"{"total":1,"elements":[{"id":"pref-local","live_mode":false}]}"#,
        )
        .unwrap();
        let mut review = Review::default();
        review.preference(
            &serde_json::from_str(r#"{"id":"pref-local","live_mode":true}"#).unwrap(),
            &page,
        );
        assert_eq!(review.first_blocker(), Some(Source::Preference));
    }

    #[test]
    fn independent_checkouts_with_test_results_have_no_mode_blocker() {
        let mut hosted = Review::default();
        hosted.payment_search_after_reported_payment(
            &serde_json::from_str(
                r#"{"paging":{"total":1},"results":[{"id":702,"live_mode":false}]}"#,
            )
            .unwrap(),
        );
        assert_eq!(hosted.first_blocker(), None);
        let mut preference = Review::default();
        preference.preference(
            &serde_json::from_str(r#"{"id":"other"}"#).unwrap(),
            &serde_json::from_str(r#"{"total":1,"elements":[{"id":"other","live_mode":false}]}"#)
                .unwrap(),
        );
        assert_eq!(preference.first_blocker(), None);
    }

    #[test]
    fn a_matching_fields_key_does_not_override_live_or_unknown_mode() {
        for same_key in [true, false] {
            for mode in [None, Some(true), Some(false)] {
                let mut review = Review::default();
                review.fields(same_key, mode);
                assert_eq!(
                    review.first_blocker().is_some(),
                    !same_key || mode != Some(false)
                );
            }
        }
    }
}
