[English](README.md) · **Español** · [Português](docs/pt-BR.md) &nbsp; | &nbsp; [API](docs/coverage.md) · [Ejemplos](#ejemplos) · [Preguntas frecuentes](docs/faq.es.md)

<img src="docs/assets/cobrizo.png" width="100%" alt="">

# Cobrizo · SDK de Mercado Pago para Rust

**Cobrizo es un SDK no oficial de Rust para las API de servidor de Mercado Pago.** Creá preferencias de Checkout Pro y órdenes QR argentinas, gestioná pagos y devoluciones y verificá firmas de webhooks. El cliente asíncrono usa Tokio, reutiliza conexiones y conserva los importes decimales sin convertirlos a punto flotante.

**Versión preliminar 0.1.0** · [Instalación desde Git](#instalación-con-cargo) · [Productos y países](docs/compatibility.md) · [Resultados de pruebas](docs/verification.md) · [Seguridad](SECURITY.md)

## Primeros pasos

Probá tu primera orden QR de Mercado Pago con un simulador HTTP local. Necesitás **Rust 1.90 o posterior**, Cargo, un compilador de C y CMake. Podés empezar sin cuenta ni credenciales.

```sh
git clone https://github.com/yhibo/cobrizo.git
cd cobrizo
cargo run --locked --example qr
```

Si ves `Local QR order is still awaiting payment.`, la orden está pendiente de pago. El [ejemplo](examples/qr.rs) crea una orden híbrida por dos unidades de ARS 24,99 cada una y vuelve a consultarla. El simulador nunca mueve dinero. Consultá la [guía de integración QR](docs/pos-integration.md) para saber qué identificadores e importes guardar antes del envío.

## Ejemplos

Los 25 ejemplos funcionan sin credenciales. Usan datos ficticios en memoria o en `127.0.0.1`. Ejecutalos desde la raíz del repositorio.

```sh
cargo run --locked --example qr_cart
cargo run --locked --example checkout_api
cargo run --locked --example webhook_axum
```

Reemplazá `qr_cart` por cualquier nombre de la tabla. El ticket lo muestra el comercio. [La app del comprador](docs/argentina-tests.md#qr-preview-checks) controla qué renglones se ven al escanear.

| Ejemplo | Qué podés probar |
|---|---|
| [`qr`](examples/qr.rs) | Creá una orden QR argentina y verificá que siga impaga. |
| [`qr_cart`](examples/qr_cart.rs) | Mostrá un ticket de tres renglones y cuatro ofertas. Cancelá en modo fijo, dinámico e híbrido. |
| [`qr_stores`](examples/qr_stores.rs) | Creá, buscá, editá y eliminá una sucursal y una caja atendida. |
| [`qr_recovery`](examples/qr_recovery.rs) | Recuperá una respuesta perdida sin duplicar la orden. |
| [`qr_refund`](examples/qr_refund.rs) | Distinguí dos devoluciones parciales del mismo importe. |
| [`qr_full_refund`](examples/qr_full_refund.rs) | Seguí una devolución total en proceso hasta confirmarla por ID. |
| [`point`](examples/point.rs) | Conciliá los seis tipos de evento, una cancelación pendiente y un rechazo de cuotas preseleccionadas. |
| [`terminals`](examples/terminals.rs) | Listá y configurá terminales y comprobá las acciones de impresión. |
| [`point_legacy`](examples/point_legacy.rs) | Consultá dispositivos, intenciones de pago y eventos de la API anterior de Point. |
| [`checkout_pro`](examples/checkout_pro.rs) | Creá y consultá una [preferencia de Checkout Pro](docs/checkout-pro.es.md). |
| [`checkout_pro_orders`](examples/checkout_pro_orders.rs) | Verificá un enlace de Checkout Pro y conciliá la orden. |
| [`checkout_api`](examples/checkout_api.rs) | Verificá una aprobación de Visa, conciliá un rechazo tras un HTTP 402, editá transacciones, capturá y devolvé incluso a un receptor del pago dividido. |
| [`vouchers`](examples/vouchers.rs) | Verificá cupones impagos de Rapipago y Pago Fácil. Cancelá el de Pago Fácil. |
| [`checkout_mode`](examples/checkout_mode.rs) | Detectá señales contradictorias de `live_mode` antes de avanzar. |
| [`merchant_orders`](examples/merchant_orders.rs) | Recuperá una preferencia, manejá una búsqueda sin resultados y verificá que la orden y el pago posteriores correspondan al comprador registrado. |
| [`payment`](examples/payment.rs) | Revisá cómo se serializan un pago y una devolución parcial. |
| [`payments`](examples/payments.rs) | Autorizá, buscá, capturá, cancelá y devolvé con Payments. |
| [`catalog`](examples/catalog.rs) | Consultá vendedor, documentos, medios y cuotas. Probá un reintento de lectura. |
| [`customers`](examples/customers.rs) | Gestioná clientes, tokens simulados y tarjetas guardadas. |
| [`subscriptions`](examples/subscriptions.rs) | Seguí planes, suscripciones, facturas y pagos. |
| [`marketplace`](examples/marketplace.rs) | Dividí un pago avanzado y devolvé desembolsos. |
| [`chargebacks`](examples/chargebacks.rs) | Consultá contracargos por vendedor y manejá un acceso denegado. |
| [`oauth`](examples/oauth.rs) | Generá un enlace de autorización con PKCE y rotá tokens simulados. |
| [`webhook`](examples/webhook.rs) | Verificá una [firma v1](docs/notifications.md) y rechazá un ID alterado. |
| [`webhook_axum`](examples/webhook_axum.rs) | Levantá un receptor Axum local, rechazá avisos inválidos y conciliá una sola vez ante duplicados. |

[Ejecutá todo el conjunto](docs/verification.md#run-every-example) o consultá la [cobertura por API](docs/coverage.md#executable-examples). Las [consultas opcionales de Prueba](docs/verification.md#provider-readbacks) requieren un entorno verificado por separado. Los ejemplos nunca cambian a la API externa.

### Recuperá una orden y verificá una devolución

```sh
cargo run --locked --example qr_recovery
cargo run --locked --example qr_refund
```

- [Respuesta perdida](examples/qr_recovery.rs) corta la conexión después de que el servidor recibe la orden. Una búsqueda por referencia y una consulta por ID recuperan la orden pendiente sin volver a crearla.
- [Devolución parcial](examples/qr_refund.rs) distingue dos reintegros de ARS 5,00 sobre el mismo pago. Espera a que el ID de la nueva devolución coincida con el historial completo, aunque la primera consulta traiga datos desactualizados.

Los dos ejemplos usan un simulador local y guardan el estado en memoria. Antes de adaptarlos, revisá la [guía de recuperación y sus límites](docs/qr.md#recovery-and-limits).

## Instalación con Cargo

Cobrizo todavía no está publicado en crates.io. Para usar una revisión fija desde Git, agregá este bloque al `Cargo.toml` de tu aplicación.

```toml
[dependencies.cobrizo]
git = "https://github.com/yhibo/cobrizo"
rev = "17e72998299ea1367fe9a77510e9c981753de90d"
```

Si ya usás Cobrizo, revisá [qué cambió en órdenes, suscripciones y cobros recurrentes](docs/migration.md#orders-and-recurring-payments) antes de actualizar.

Para trabajar con una copia local al lado de tu aplicación, usá **en su lugar** el siguiente bloque. Incluye Tokio para el simulador. Si elegiste Git, agregá sólo la sección de Tokio para ejecutar el ejemplo asíncrono.

```toml
[dependencies.cobrizo]
path = "../cobrizo"

[dependencies.tokio]
version = "1"
features = [
    "macros",
    "rt-multi-thread",
    "net", "io-util",
]
```

Este programa arma la misma orden y comprueba el total sin conectarse a la red. El segundo argumento de `CreateOrder::new` es el **ID externo de la caja**.

```rust
use cobrizo::Error as E;
use cobrizo::qr::{
    CreateOrder, Item, Mode,
};

fn main() -> Result<(), E> {
    let item = Item::new(
        "Sample",
        "24.99".parse()?,
        2,
        "unit",
    );
    let qr = CreateOrder::new(
        "example_sale",
        "TESTPOS01",
        Mode::Hybrid,
        vec![item],
    )?;
    let sum =
        qr.total_amount();
    assert_eq!(
        sum.as_str(), "49.98"
    );
    Ok(())
}
```

Para probar el circuito QR completo, copiá [`examples/qr.rs`](examples/qr.rs) en `src/main.rs` y ejecutá `cargo run`. Usá `Client::loopback` para un simulador local. **Un cliente creado con `Client::new` envía solicitudes a la API compartida.** Antes de usar una credencial, verificá por separado el entorno de prueba, la aplicación y el vendedor. El prefijo del token por sí solo no identifica el entorno.

## ¿Qué API de Mercado Pago me conviene usar?

| Tarea | Por dónde empezar |
|---|---|
| Crear órdenes QR argentinas y administrar sucursales y cajas | [QR estático, dinámico e híbrido](docs/qr.md) |
| Crear una orden en línea con Checkout API | [Orders](docs/coverage.md#order) con `client.order()` y `Amount` |
| Abrir Checkout Pro con Preferencias u Orders | [Integración y conciliación](docs/checkout-pro.es.md) |
| Usar la API de pagos y hacer devoluciones | [Ejemplo de pago](examples/payment.rs) y [operaciones](docs/coverage.md#payment) |
| Trabajar con clientes, tarjetas, suscripciones, OAuth o Point | [Mapa de la API](docs/coverage.md) y [disponibilidad por país](docs/compatibility.md) |
| Administrar terminales Point o consultar cuotas | [Operaciones adicionales y límites de disponibilidad](docs/extensions.md) |
| Verificar firmas v1 de webhooks y conciliar una notificación | [Notificaciones](docs/notifications.md) |
| Migrar desde otro SDK de Rust, Go o Node.js | [Guía de migración](docs/migration.md) y [decisiones del port](PORTING.md) |

Usá `Amount` para los decimales que Orders recibe como texto y `NumberAmount` para los campos numéricos de Payments. Para comparar importes en ARS, `to_minor_units(2)` devuelve centavos o `None` si sobran decimales o hay desborde. Ejecutá `cargo run --locked --example payment` para comprobar en memoria los importes exactos en el JSON de un pago y una devolución parcial.

Revisá las reglas de la moneda y del producto antes de armar la solicitud. La simulación de eventos de Point solo corresponde a órdenes de prueba de Point.

## Cómo recuperar una orden QR si se pierde la respuesta

1. Guardá la solicitud y su clave de idempotencia **antes de enviarla**. Usá una clave distinta para cada operación nueva que la admita.
2. Si se agota el tiempo de espera, se cancela la tarea o se pierde la respuesta, consultá la orden con el cliente del vendedor original. Si no recibiste el ID al crearla, buscala por referencia externa y fecha y conciliá los resultados. El SDK nunca reintenta escrituras automáticamente. Si corresponde reintentar, conservá la clave y el contenido originales.
3. Antes de entregar la compra, verificá el vendedor, la referencia, la moneda, el importe, el pago y las devoluciones. Un escaneo o una notificación por sí solos no confirman el pago. En las rutas que exigen firma, rechazá los mensajes sin firma válida y conciliá las órdenes pendientes por separado.

Evitá registrar tokens, firmas, datos personales y contenido de códigos QR. Consultá la [guía de problemas frecuentes](docs/troubleshooting.md) y la [política de seguridad](SECURITY.md).

## Qué verifica cada flujo

El [mapa de la API](docs/coverage.md) cubre los 81 métodos de 19 recursos del [SDK de Go 1.17.0](docs/go.md) y registra aparte la [compatibilidad con Node.js 3.7.0](docs/node-coverage.md). La [matriz de pruebas](docs/flows.md) separa los recorridos locales de las respuestas recibidas de Mercado Pago.

| Flujo | Qué se comprobó |
|---|---|
| [Checkout Pro con Orders](docs/checkout-pro.es.md) | El [panel de Prueba de Argentina y Orders](docs/argentina-tests.md#guest-card-approval) mostraron una compra como invitado con Visa en una cuota por ARS 3.153,75. La orden y el pago devolvieron `processed/accredited`. Una [búsqueda en Payments](docs/argentina-tests.md#payments-search-environment-conflict) devolvió un posible pago con `live_mode: true`. **La discrepancia de entorno sigue abierta.** |
| [Checkout Pro con Preferencias](docs/argentina-tests.md#registered-buyer-approval) | El checkout mostró la acreditación de un pago de prueba con Visa por ARS 2.501,00. Merchant Orders devolvió una orden pagada con `is_test: true`. Payments devolvió el pago asociado en estado `approved/accredited` con `live_mode: true`. La búsqueda de la orden no confirmó el ID de la aplicación. Faltan las consultas directas por ID de orden y de pago. |
| [Búsqueda de órdenes de Checkout API](docs/argentina-tests.md#checkout-api-orders-search) | Pedimos la página 2 con un resultado por página y una referencia ficticia nueva. Recibimos una lista vacía con `offset=1` y `limit=1`. |
| [Checkout API con Orders](docs/argentina-tests.md#automatic-visa-approval) | Una orden automática de ARS 2.501,00 con Visa crédito en una cuota devolvió `processed/accredited` en la orden y en el pago. La [consulta independiente](docs/verification.md#optional-checkout-readback) confirmó ambos identificadores originales. Fields informó `live_mode: true` en el token del navegador. |
| [Rechazo de Visa tras un HTTP 402](docs/argentina-tests.md#visa-issuer-decline-after-http-402) | La segunda búsqueda por referencia encontró la orden. Dos consultas confirmaron `rejected_by_issuer` y un total pagado de cero. Enviamos la orden una sola vez. |
| [Cupones de pago en efectivo](docs/argentina-tests.md#checkout-api-via-orders-with-rapipago) | Verificamos cupones impagos de Rapipago y [Pago Fácil](docs/argentina-tests.md#checkout-api-via-orders-with-pago-fácil). Tras cancelar el cupón de Pago Fácil, la API seguía mostrando un enlace y un código de barras. |
| [Point en Argentina](docs/argentina-tests.md#point-with-a-virtual-terminal) | Confirmamos por GET los seis estados simulables en una terminal virtual, entre ellos [un rechazo de Visa Débito](docs/argentina-tests.md#point-debit-decline), [la devolución total tras simular QR en Point](docs/argentina-tests.md#point-qr-method-and-refund-receipt) y [la transición demorada a `action_required`](docs/argentina-tests.md#point-qr-decline-and-terminal-check). También consultamos la lista de terminales y verificamos la [cancelación por API](docs/argentina-tests.md#point-api-cancellation) desde `created`. Otro [pedido de devolución por API](docs/argentina-tests.md#point-refund-after-simulated-accreditation) recibió un 412. Al volver a consultar, el pago seguía acreditado. Quedan por probar la terminal física y `cancel_at_terminal`. Una [preselección de tres cuotas](docs/argentina-tests.md#point-installment-preset) devolvió HTTP 400. El [catálogo](docs/argentina-tests.md#point-catalog-check) devolvió distintos tipos para Visa. Verificamos una oferta explícita de crédito por ARS 1.000 en una y en varias cuotas. Falta verificar la financiación en la terminal. |
| [Conciliación de Checkout Pro](tests/hosted_checkout.rs) | Las pruebas locales cubren Preferencias y Orders, un aviso firmado, la consulta del pago, la conciliación de la orden comercial, avisos duplicados y [cancelación con respuesta incierta](tests/hosted_cancel.rs). Cobrizo interpretó una [respuesta de órdenes comerciales en Argentina](docs/argentina-tests.md#merchant-orders-search) con `elements: null` y un total explícito de cero. |
| [Captura manual con Visa en Argentina](docs/argentina-tests.md#manual-visa-capture-and-a-failed-partial-refund) | La orden y el pago de prueba confirmaron la captura de ARS 2.501,00. La devolución parcial de ARS 501,00 respondió HTTP 422. El GET mostró un intento fallido vinculado al pago original. |
| [Webhook firmado de Checkout API en Argentina](docs/argentina-tests.md#signed-order-webhook-and-automatic-capture) | Cobrizo verificó una simulación del panel y un aviso `order.processed` de una compra de prueba. Al cambiar el ID firmado, la verificación falló. Cotejamos la orden por separado en el panel y la API. |
| [Captura automática con Visa en Argentina](docs/argentina-tests.md#partial-refund-after-automatic-capture) | Otra devolución de ARS 501,00 respondió HTTP 422. Una consulta posterior confirmó un intento fallido y el pago original de ARS 2.501,00. Queda pendiente verificar una devolución parcial exitosa. |
| [Investigación del HTTP 422 en una devolución parcial](docs/refund-422.md) | Armá la solicitud para un solo pago con `order::Refund::online_partial`. Consultá la orden original antes de tomar otra medida. Todavía desconocemos la causa de los dos rechazos. |
| [Captura manual y devolución parcial](docs/flows.md#manual-capture-and-partial-refunds) | El ejemplo local consulta la orden original tras una captura pendiente. Las pruebas cubren conflictos de devolución y [avisos firmados de Checkout API](docs/notifications.md#checkout-api-order-events) que llegan antes de la acreditación. |
| [Checkout API y Payments](tests/checkout_flows.rs) | Por HTTP local, creación, captura, recuperación de respuestas inciertas, reservas, rechazos, cupones pendientes y devoluciones parciales. |
| [Clientes y suscripciones](tests/recurring_flows.rs) | [En Argentina](docs/argentina-tests.md#matching-a-customer-by-email-and-id) verificamos el alta, la búsqueda por correo con y sin resultados y la consulta por ID. Las pruebas locales cubren cambios y bajas de clientes, tarjetas guardadas, planes y suscripciones. |
| [Point, OAuth, socios y contracargos](tests/platform_flows.rs) | Por HTTP local, terminales, eventos, renovación de acceso, pagos avanzados y consultas por vendedor. |
| [QR argentino y catálogos](docs/argentina-tests.md) | Verificamos sucursales, cajas, medios de pago y cuotas. Confirmamos la cancelación y el vencimiento en los tres modos de QR. Órdenes separadas conservaron la [categoría del producto y la oferta de descuento con dinero en cuenta](docs/argentina-tests.md#qr-pricing-and-item-categories). El control de acreditación rechazó una [orden vencida](docs/argentina-tests.md#dynamic-qr-expiry-and-accreditation) y confirmó [dos compras de prueba desde el celular con QR dinámico](docs/argentina-tests.md#mobile-qr-purchase). Cada orden tuvo un solo pago con estado `processed/accredited` por el total de ARS 5.500,00. Tras tres consultas en `processing`, un nuevo GET confirmó la [devolución total del segundo pago](docs/argentina-tests.md#full-refund-of-a-dynamic-qr-order). También verificamos una [compra de prueba con una orden híbrida y el QR fijo de la caja](docs/argentina-tests.md#hybrid-purchase-with-the-register-qr) por ARS 15.500,00. |

Podés repetir los casos locales de Checkout y Point sin credenciales.

```sh
cargo test --locked --test hosted_checkout --test hosted_cancel --test checkout_flows --test checkout_compat --test checkout_order_webhook
cargo test --locked --test platform_flows --test point_response --test node_variants
cargo test --locked --features sandbox --test sandbox
```

Falta verificar con el proveedor los pagos de órdenes QR con `mode=static`, además de los webhooks y las devoluciones parciales de ese producto. La [consulta opcional](docs/verification.md#optional-checkout-readback) comprueba una venta de prueba existente sin emitir otro cobro.

## Verificá el código y colaborá

```sh
cargo test --locked
cargo doc --locked --no-deps
```

Abrí `target/doc/cobrizo/index.html` para consultar la API. Las pruebas predeterminadas no requieren cuenta. El [índice de documentación en texto plano](llms.txt) enlaza las guías, las verificaciones y sus límites. El [registro de verificación](docs/verification.md), la [configuración de CI](.github/workflows/ci.yml) y la [guía de contribución](CONTRIBUTING.md) detallan los controles.

Cobrizo es un proyecto comunitario independiente, sin afiliación ni aval de Mercado Pago. La publicación en crates.io está deshabilitada. Todavía no se otorgó una licencia de redistribución para el trabajo original. Revisá las [licencias y los avisos](docs/licenses.md) antes de distribuirlo.
