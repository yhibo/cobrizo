# Implementation ledger

- The first Argentine QR slice was recorded at `a9f5c37`. Use the [current integration handoff](pos-integration.md) for the Cobrizo name, examples and recovery contract.
- The primary Go 1.17.0 implementation checkpoint is `b1bcad1`. Follow-up `6ebfe94` protects capture amounts, transaction receipts and order recovery. The [coverage index](coverage.md) records 81 methods, plus the supplemental Node compatibility cases and additional API families.
- [Local evidence](verification.md) includes package verification, synthetic HTTP and parser regressions, Go and Node request comparisons, webhook vectors and dependency checks. Consult the product notes for legacy limitations and deliberate differences.
- [Argentine sandbox checks](argentina-tests.md) confirmed test identity, stores, registers, three QR modes, dynamic replay, cancellation, order recovery, two catalogs and an installment quote. Buyer payments, signed notification delivery, refunds, other product paths and physical hardware remain open. See [notification conflicts](notifications.md) and [country limits](compatibility.md).
- The [workflow matrix](flows.md) links the hosted Checkout Pro, Checkout API, Payments, recurring billing, partner and Point scenarios to executable local tests. [Readback checks](verification.md#optional-checkout-readback) need separate test resources.
- [Cobrizo](https://github.com/yhibo/cobrizo) is public on GitHub. Cargo publishing remains disabled. Review [distribution rights and privacy](licenses.md) and [CI results](verification.md) per revision.
