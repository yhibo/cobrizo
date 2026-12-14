//! Wire models for User. Sensitive fields are redacted in Debug.

crate::model! {
    object UserResponse {
        required id: crate::Id;
        nickname: String,
        registration_date: String,
        first_name: String,
        last_name: String,
        gender: String,
        contry_id: String,
        email: String,
        identification: Identification,
        address: Address,
        phone: Phone,
        alternative_phone: AlternativePhone,
        tags: Vec<String>,
        user_type: String,
        logo: String,
        points: u64,
        site_id: String,
        permalink: String,
        seller_experience: String,
        bill_data: BillData,
        seller_reputation: SellerReputation,
        buyer_reputation: BuyerReputation,
        status: Status,
        secure_email: String,
        company: Company,
        credit: Credit,
        context: Context,
        registration_identifiers: Vec<String>,
        country_id: String,
    }
}

crate::model! {
    Identification {
        number: String,
        #[serde(rename = "type")]
        kind: String,
    }
}

crate::model! {
    Address {
        address: String,
        city: String,
        state: String,
        zip_code: String,
    }
}

crate::model! {
    Phone {
        area_code: String,
        extension: String,
        number: String,
        verified: bool,
    }
}

crate::model! {
    AlternativePhone {
        area_code: String,
        extension: String,
        number: String,
    }
}

crate::model! {
    BillData {
        accept_credit_note: String,
    }
}

crate::model! {
    SellerReputation {
        level_id: String,
        power_seller_status: String,
        transactions: SellerReputationTransactions,
        metrics: SellerReputationMetrics,
    }
}

crate::model! {
    BuyerReputation {
        canceled_transactions: u64,
        tags: Vec<String>,
        transactions: BuyerReputationTransactions,
    }
}

crate::model! {
    Status {
        billing: StatusBilling,
        buy: StatusAllowImmediatePayment,
        confirmed_email: bool,
        shopping_cart: StatusShoppingCart,
        immediate_payment: bool,
        list: StatusAllowImmediatePayment,
        mercadoenvios: String,
        mercadopago_account_type: String,
        mercadopago_tc_accepted: bool,
        required_action: String,
        sell: StatusAllowImmediatePayment,
        site_status: String,
        user_type: String,
    }
}

crate::model! {
    Company {
        brand_name: String,
        city_tax_id: String,
        corporate_name: String,
        identification: String,
        state_tax_id: String,
        cust_type_id: String,
        soft_descriptor: String,
    }
}

crate::model! {
    Credit {
        consumed: u64,
        credit_level_id: String,
        rank: String,
    }
}

crate::model! {
    Context {
        ip_address: String,
    }
}

crate::model! {
    SellerReputationTransactions {
        canceled: u64,
        completed: u64,
        period: String,
        ratings: SellerReputationTransactionsRatings,
        total: u64,
    }
}

crate::model! {
    SellerReputationMetrics {
        sales: SellerReputationMetricsSales,
        claims: SellerReputationMetricsRating,
        delayed_handling_time: SellerReputationMetricsRating,
        cancellations: SellerReputationMetricsRating,
    }
}

crate::model! {
    BuyerReputationTransactions {
        canceled: BuyerReputationTransactionsWithoutUnits,
        completed: u64,
        not_yet_rated: BuyerReputationTransactionsWithUnits,
        period: String,
        total: u64,
        unrated: BuyerReputationTransactionsWithoutUnits,
    }
}

crate::model! {
    StatusBilling {
        allow: bool,
        codes: Vec<String>,
    }
}

crate::model! {
    StatusAllowImmediatePayment {
        allow: bool,
        codes: Vec<String>,
        immediate_payment: StatusImmediatePayment,
    }
}

crate::model! {
    StatusShoppingCart {
        buy: String,
        sell: String,
    }
}

crate::model! {
    SellerReputationTransactionsRatings {
        negative: u64,
        neutral: u64,
        positive: u64,
    }
}

crate::model! {
    SellerReputationMetricsSales {
        period: String,
        completed: u64,
    }
}

crate::model! {
    SellerReputationMetricsRating {
        period: String,
        rate: serde_json::Number,
        value: crate::NumberAmount,
    }
}

crate::model! {
    BuyerReputationTransactionsWithoutUnits {
        paid: crate::NumberAmount,
        total: u64,
    }
}

crate::model! {
    BuyerReputationTransactionsWithUnits {
        paid: crate::NumberAmount,
        total: u64,
        units: u64,
    }
}

crate::model! {
    StatusImmediatePayment {
        reasons: Vec<String>,
        required: bool,
    }
}
