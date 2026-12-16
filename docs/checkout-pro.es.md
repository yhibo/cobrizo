[English](checkout-pro.md) · **Español** · [README en español](../README.es.md) · [README](../README.md)

# Checkout Pro de Mercado Pago en Rust con Preferencias y Orders

Revisá la API elegida en los [datos de integración](https://www.mercadopago.com.ar/developers/es/docs/your-integrations/application-details) de tu aplicación argentina. Usá un solo recorrido por venta y guardá el ID que devuelve Mercado Pago. **La apertura del checkout y la confirmación del pago son pasos distintos.**

| API elegida | Qué creás en el servidor | Cómo abrís el checkout |
|---|---|---|
| [Preferencias](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/create-preference/post) | `client.preference().create(&request, &key).await?` | Pasale el ID de preferencia a Wallet o usá `init_point` para redirigir. |
| [Orders](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/create-order) | `client.order().create(&request, &key).await?` | Usá la `checkout_url` que recibís al crear la orden. |

Para redirigir con Preferencias, [Mercado Pago indica usar `init_point` incluso en pruebas](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/get-preference/get). Conservamos `sandbox_init_point` por compatibilidad. Si falta el enlace esperado, guardá el ID, frená la redirección y conciliá la operación. Evitá armar el enlace a mano, registrarlo o repetir la creación.

El [control de identidad](verification.md#preference-identity-only) permite cotejar la preferencia y su búsqueda aunque `live_mode` sea `true`. Registra ambos valores por separado. Una coincidencia solo identifica el carrito. Verificá la aplicación, la procedencia de las credenciales de Prueba y el vendedor antes de continuar.

Ejecutá `cargo run --locked --example checkout_mode` para [reproducir tres casos sin credenciales](argentina-tests.md#checkout-environment-diagnostics). El Access Token de prueba puede empezar con `APP_USR`. Mantené la venta en revisión aunque una respuesta posterior omita el campo. Guardá el ID de la preferencia y la referencia en el registro privado de la venta. La fecha de alta del vendedor no permite identificar la aplicación ni saber cuándo se creó la preferencia.

## Probá Preferencias en local

Con los [requisitos de compilación](../README.es.md) instalados, ejecutá el [ejemplo completo en Rust](../examples/checkout_pro.rs) desde la raíz del repositorio.

```sh
cargo run --locked --example checkout_pro
```

Si la prueba sale bien, vas a ver `Verified a local Checkout Pro preference in ARS.`

El ejemplo comprueba el JSON de dos cuadernos de ARS 1.250,50 cada uno. Envía un POST y un GET a un [simulador HTTP local](../examples/support/server.rs) y compara el ID, la referencia de la venta y los artículos. No necesitás cuenta ni credenciales. El ejemplo no se conecta a Mercado Pago ni prueba un pago del comprador.

### Conciliá una venta con un comprador registrado

Ejecutá `cargo run --locked --example merchant_orders` para seguir [otra venta local](../examples/merchant_orders.rs). El comercio ya conoce el ID del comprador en Mercado Pago.

1. Antes del pago, buscá por ID de preferencia, aplicación, sitio y referencia de venta. Para informar cero coincidencias, exigí `total: 0`, ninguna fila y ningún indicio de otra página. Esto solo describe la consulta de ese momento. No repitas el alta ni entregues el pedido por ese resultado.
2. Cuando llegue una notificación verificada o toque conciliar, repetí la búsqueda con los mismos filtros. Descartá resultados ambiguos o contradictorios antes de consultar la orden por ID.
3. Compará `payer.id` tanto en la orden comercial como en el pago con el ID guardado. Los dos comprobantes podrían coincidir entre sí y ser de otra persona. La [prueba de entrega](../tests/hosted_checkout.rs) cubre ese caso, la falta de datos del comprador y los reembolsos contradictorios.

**Una búsqueda sin resultados después de la aprobación.** En una [prueba argentina](argentina-tests.md#registered-buyer-approval), los cuatro filtros juntos devolvieron cero coincidencias después de que el comprador vio la acreditación. Con el mismo vendedor de prueba, buscá en Merchant Orders solo por `preference_id` y en Payments por `external_reference`. Antes de consultar por ID, cotejá los vínculos en ambos sentidos, las identidades, los importes y los reembolsos. Si quedan dudas sobre la aplicación o el entorno, mantené la entrega en espera. Ejecutá `cargo test --locked --test hosted_checkout conflicting_modes` para reproducir los tres GET locales.

Exigí que coincida el ID del comprador solo si la venta está vinculada a una cuenta conocida. En un pago como invitado puede faltar el ID. Consultá por separado el [resultado de la prueba externa](argentina-tests.md#hosted-checkout-from-a-preference).

## Armá la solicitud en el servidor

Usá los precios de tu catálogo. Antes de enviar la solicitud, verificá el ID del artículo, el título, la cantidad positiva, la moneda y el precio. Los [modelos de Rust](../src/preference/models.rs) permiten omitir campos, así que serializar el JSON por sí solo no garantiza que se cumplan las reglas del producto.

```rust
let unit_price: NumberAmount = "1250.50".parse()?;
let item = Items {
    id: Some("NOTE-A5".parse()?),
    title: Some("A5 notebook".into()),
    quantity: Some(2),
    currency_id: Some("ARS".parse()?),
    unit_price: Some(unit_price),
    ..Items::default()
};
let request = Create {
    external_reference: Some("demo-42".into()),
    items: Some(vec![item]),
    ..Create::default()
};
```

Este fragmento usa `cobrizo::NumberAmount` y `cobrizo::preference::{Create, Items}`. Al convertir el texto decimal con punto, conservás los centavos y obtenés el número JSON `1250.50`. Asignale a cada venta una `external_reference` única y sin datos personales.

## Creá y consultá la preferencia y conciliá el pago

El ejemplo usa `Client::loopback`. **`Client::new` apunta a la API compartida.** Antes de cualquier prueba externa, verificá por separado la aplicación, el vendedor de prueba y el entorno. Mantené el token de acceso en el servidor.

1. **Antes del POST**, guardá la solicitud y una `IdempotencyKey` única para esa operación. Usá la clave fija del ejemplo solo en el simulador. Cobrizo envía la clave, pero no puede garantizar que la API de preferencias descarte solicitudes duplicadas.
2. **Después de crear la preferencia**, cotejá la venta y, si estás haciendo una prueba, verificá el entorno antes de pasarle el ID guardado al [SDK del frontend](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-preferences/web-integration/add-frontend-sdk). Para volver a consultar la preferencia, usá `client.preference().get(&created.id).await?`.
3. **Si perdés la respuesta**, usá [`search`](../src/preference.rs) con [`external_reference`](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/search-preferences/get) y el mismo vendedor. La búsqueda cubre los últimos 90 días. [`page.single_result()`](migration.md#preference-response-fields) comprueba la cantidad de resultados y la paginación. Verificá la aplicación, el vendedor, el sitio, la referencia exacta, el entorno y el ID si lo guardaste. Si perdiste el ID y hay una sola coincidencia, consultala por el ID devuelto y cotejá la respuesta completa con la venta guardada antes de asociarle ese ID. Si quedan dudas, dejá la operación pendiente. Evitá repetir el POST a ciegas.
4. **Antes de entregar la compra**, recordá que las [URLs de retorno](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-preferences/configure-back-urls) solo sirven para navegar. Verificá las [notificaciones de pago](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-preferences/payment-notifications) y [consultá el pago](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/get-payment/get) con `client.payment().get(&payment_id).await?`. Acá usá el **ID del pago**. Compará el vendedor, la referencia de la venta, la moneda y el importe. Comprobá la aprobación y las devoluciones. Dejá pendientes los casos sin resolver y [evitá procesar dos veces una notificación](notifications.md).

## Abrí Checkout Pro con Orders

Si tu aplicación usa [Checkout Pro con Orders](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/create-order), armá una `order::Create` con `kind` en `online`, `processing_mode` en `manual`, una referencia única de la venta y el total exacto en `Amount`. Verificá el título, la cantidad y el precio de cada producto. Sumá los importes en la moneda de la venta y controlá los desbordes. El [recorrido de prueba](../tests/hosted_checkout.rs) envía dos unidades de ARS 1.250,50 y comprueba un total de ARS 2.501,00.

Probá el [ejemplo de Orders](../examples/checkout_pro_orders.rs) en el simulador local.

```sh
cargo run --locked --example checkout_pro_orders
```

Vas a ver `Verified a local Checkout Pro order in ARS. Status created. Paid total not reported.` El ejemplo comprueba la suma en centavos, la identidad del vendedor y la aplicación. Si enviás `payer`, incluí el correo del comprador en `payer.email`. Configurá las [URLs de retorno](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/web-integration/configure-back-urls) en `config.online`. Para `auto_return` incluí también `success_url`. El GET simulado omite el enlace y el token para comprobar que la conciliación funciona con el ID guardado.

Guardá el ID de la orden con la venta original. Para abrir el checkout, usá la `checkout_url` que devuelve Mercado Pago. Mantené tanto la URL como el `client_token` fuera de los registros. Conservá todos los parámetros del enlace original. En el [primer carrito de prueba argentino](argentina-tests.md#guest-card-form) la orden figuraba en `created`, sin pagos asociados. El SDK leyó `total_paid_amount` como `None`. Distinguí ese caso de un cero explícito. La búsqueda puede omitir el país y el enlace. Consultá la orden completa por ID antes de avanzar. Cuando recibas un aviso, vinculá el ID verificado con la venta y consultá `client.order().get(&id).await?`. Contrastá la aplicación, el vendedor, la moneda, los totales, el pago y las posibles reversiones con los datos guardados.

**Comprobá la vigencia y el estado antes de mostrar el enlace.** Nuestra [orden de prueba](argentina-tests.md#guest-card-form) seguía en `created` y devolvía un enlace después de cuatro horas. Para una orden de Checkout Pro en `created` sin duración explícita, la [referencia de la API](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro/create-order/post) indica una hora en pruebas y 24 horas en producción. Una consulta por ID no reinicia el plazo.

El ejemplo local envía `expiration_time: "PT1H"` en la orden. Conserva en memoria la hora del primer intento y la clave de idempotencia. En tu servidor, guardá el cuerpo original, la clave y la hora de forma persistente antes del primer POST. El ejemplo deja de ofrecer el enlace una hora después de ese intento, aunque el GET omita la duración. Ese límite del comercio puede adelantarse al [vencimiento que Mercado Pago calcula desde la creación](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/additional-settings/define-order-validity). El ejemplo presupone disponibilidad inmediata y se detiene si detecta un inicio programado o una duración diferente. Cada pago puede tener su propio vencimiento.

En la [prueba de cancelación con dos productos](argentina-tests.md#cancellation-before-payment), el GET todavía devolvía `checkout_url` cuando la orden ya estaba en `canceled`. Dejá de ofrecer el enlace al cancelar. Si hay dudas sobre el estado, el plazo o la identidad de la orden, dejá la venta pendiente de conciliación.

### Cancelá una orden impaga

Antes de [cancelar](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro/cancel-order/post), consultá la orden y compará la referencia de venta, el vendedor, la aplicación, los importes exactos y los movimientos de pago. Avanzá sólo si la orden está impaga y admite cancelación en `created` o `action_required`. Guardá una clave propia para esta operación y llamá a `client.order().cancel(&id, &cancel_key).await?`. Si perdés la respuesta, recuperá la orden original y conciliá cada pago. Las [pruebas locales de cancelación](../tests/hosted_cancel.rs) cubren un cupón pendiente, una respuesta 503 y datos contradictorios.

## Prepará una compra de prueba en Argentina

Verificá primero la aplicación y las credenciales en **Prueba**. Separá el navegador del comprador de la sesión del vendedor. Usá únicamente los datos ficticios de la guía del producto.

### Preferencias con comprador de prueba

Para [Preferencias](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-preferences/integration-test/test-purchases), usá la cuenta de comprador de prueba en una ventana privada.

En **Cuentas de prueba**, buscá al comprador y usá **Copiar nombre de usuario**. El [panel](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-preferences/test-accounts) puede abreviar el nombre en pantalla. En la [prueba argentina](argentina-tests.md#hosted-checkout-from-a-preference), Chrome en modo incógnito aceptó el nombre completo aunque el formulario solo mencionaba DNI, correo o teléfono. El **User ID** numérico falló al ingresar. Guardalo para la conciliación. Revisá el medio de pago antes de seguir porque el checkout puede preseleccionar el saldo disponible.

Si el checkout pide verificar el correo después de tocar **Pagar**, conservá la preferencia y la referencia originales. Conciliá la venta antes de evaluar otro intento. En la [prueba con comprador](argentina-tests.md#registered-buyer-approval), el checkout después mostró la acreditación del mismo carrito sin volver a pedir el código.

### Orders como invitado

Para [Orders con tarjeta](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/integration-test/test-purchase-with-card), empezá en una ventana privada sin sesión iniciada y seguí como invitado.

1. **Usá los datos de prueba publicados.** Elegí el escenario de aprobación con Visa de crédito de la guía de Orders y una cuota. En la [prueba argentina](argentina-tests.md#guest-card-approval), el formulario rechazó un correo de ejemplo aunque la guía admite cualquier dirección válida. Funcionó el [ejemplo oficial de prueba](https://www.mercadopago.com.ar/developers/es/reference/test_user/_users_test/post) del dominio `@testuser.com`.
2. **Consultá la orden original ante un error.** Verificá el vendedor, la aplicación, la referencia, el importe, la vigencia y los pagos. Si el resultado es incierto, hacé consultas espaciadas de la misma orden con un límite de tiempo. Si la duda persiste, dejá la venta pendiente. Que falte el total abonado o que la API siga devolviendo el enlace no justifica repetir la compra.
3. **Conciliá en el servidor.** El [control opcional `pro_accredited`](verification.md#optional-checkout-readback) exige que la orden y su único pago figuren en `processed` con detalle `accredited`. Compara el subtotal del carrito y los importes abonados en centavos. Pasó para esta compra como invitado y rechazó el [carrito sin pagos informados](argentina-tests.md#guest-card-form).

**Frená si hay señales de entorno contradictorias.** Una [búsqueda en Payments](argentina-tests.md#payments-search-environment-conflict) devolvió un posible pago con `live_mode: true` para la misma referencia. Frenamos antes de consultar ese pago por ID. El resultado de Orders por sí solo no confirma el entorno de otra API.

La [URL de retorno de Orders](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/web-integration/configure-back-urls) puede traer `payment_id` y, si está disponible, `order_id`. Tomalos solo como pistas y conciliá contra la orden guardada en el servidor. El retorno no permite dar la venta por cobrada, equiparar el ID de Payments con el de una transacción de Orders ni despejar una duda sobre el entorno.

## Probá el servidor en ambos recorridos

```sh
cargo test --locked --test hosted_checkout --test hosted_cancel
```

Las [pruebas](../tests/hosted_checkout.rs) usan un servidor local y notificaciones ficticias firmadas de forma independiente. El caso de Preferencias espera la aprobación del pago completo y consulta la orden comercial asociada. El de Orders vuelve a consultar la orden en línea original después de recibir un aviso firmado. Estas pruebas cubren el servidor. El recorrido en el navegador, la habilitación para operar y la entrega de avisos del proveedor requieren evidencia propia. Consultá la [matriz de verificación](flows.md).
