//! Wire models for Point. Sensitive fields are redacted in Debug.

crate::model! {
    CreatePaymentIntent {
        additional_info: AdditionalInfo,
        /// Integer minor units. For example ARS 15.00 is 1500.
        amount: u64,
        description: String,
        payment: Payment,
    }
}

crate::model! {
    PaymentIntentResponse {
        required id: crate::Id;
        additional_info: AdditionalInfo,
        /// Integer minor units. For example ARS 15.00 is 1500.
        amount: u64,
        description: String,
        device_id: String,
        payment: Payment,
        payment_mode: String,
        state: String,
    }
}

crate::model! {
    CancelPaymentIntentResponse {
        required id: crate::Id;
    }
}

crate::model! {
    IntentSearch {
        #[serde(rename = "startDate")]
        start_date: String,
        #[serde(rename = "endDate")]
        end_date: String,
        limit: u64,
        offset: u64,
    }
}

crate::model! {
    GetPaymentIntentListResponse {
        events: Vec<Event>,
    }
}

crate::model! {
    PaymentIntentStatusResponse {
        status: String,
        created_on: String,
    }
}

crate::model! {
    DeviceSearch {
        limit: u64,
        offset: u64,
        store_id: String,
        pos_id: String,
    }
}

crate::model! {
    GetDevicesResponse {
        devices: Vec<Device>,
        paging: Paging,
    }
}

crate::model! {
    ChangeDeviceOperatingMode {
        operating_mode: String,
    }
}

crate::model! {
    ChangeDeviceOperatingModeResponse {
        required operating_mode: String;
    }
}

crate::model! {
    AdditionalInfo {
        external_reference: String,
        print_on_terminal: bool,
        ticket_number: String,
    }
}

crate::model! {
    Payment {
        installments: u64,
        installments_cost: String,
        #[serde(rename = "type")]
        kind: String,
        voucher_type: String,
        id: u64,
    }
}

crate::model! {
    Event {
        payment_intent_id: String,
        status: String,
        created_on: String,
    }
}

crate::model! {
    Device {
        payment_intent_id: String,
        status: String,
        created_on: String,
        id: crate::Id,
        pos_id: u64,
        store_id: crate::Id,
        operating_mode: String,
        external_pos_id: String,
    }
}

crate::model! {
    Paging {
        total: u64,
        offset: u64,
        limit: u64,
    }
}
