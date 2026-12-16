[Primeros pasos](../README.es.md) · [English](faq.md) · [Português](pt-BR.md) · [Mapa de la API](coverage.md)

# Cómo integrar Mercado Pago con Rust · Preguntas frecuentes sobre Cobrizo

## ¿Cobrizo es un SDK oficial de Mercado Pago?

Cobrizo es un cliente comunitario no oficial de Rust para las API de servidor de Mercado Pago. Usa Tokio y reutiliza conexiones HTTP. El [directorio de Mercado Pago](https://www.mercadopago.com.ar/developers/es/docs/sdks-library/overview) enumera las bibliotecas del proveedor. La referencia principal de Cobrizo es el [SDK de Go](go.md). Las [diferencias con Node.js](node-coverage.md) se documentan por separado.

## ¿Cómo instalo Cobrizo con Cargo?

Usá [una revisión fija de Git o una ruta local](../README.es.md#instalación-con-cargo). El nombre que importás en Rust es `cobrizo`. Es una versión preliminar y la publicación en crates.io está deshabilitada. Revisá los [derechos y avisos](licenses.md) antes de redistribuir el código. Si tu proyecto importa `mercadopago_sdk_rust`, consultá la [guía de migración](migration.md#moving-from-mercadopago-sdk-rust).

## ¿En qué se diferencian Checkout Pro, Checkout API, Pagos y QR?

- Para **Checkout Pro**, la API de la aplicación determina si creás una preferencia con `client.preference()` o una orden en línea manual con `client.order()`. Guardá el ID y [comprobá el pago después del checkout](checkout-pro.es.md).
- Para **Checkout API con Orders**, usá `client.order()` e importes decimales en texto con `Amount`. Consultá las [operaciones de Orders](coverage.md#order) y la [guía del producto](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/overview).
- Para la **API de pagos**, usá `client.payment()` e importes numéricos de tipo `NumberAmount`. El [ejemplo de pago](../examples/payment.rs) comprueba el JSON en memoria.
- Para **cobros presenciales con QR en Argentina**, armá una `qr::CreateOrder` con el ID externo de la caja, los ítems y sus precios. Usá `client.qr()` para enviarla y consultarla. [Compará QR estático, dinámico e híbrido](qr.md).

Antes de dar por acreditado el pago, consultá su estado y cotejá el importe con la venta.

## ¿Puedo incluir un ticket con el detalle de los productos en el QR?

Enviá los ítems en la orden. Podés agregar un [resumen breve](qr.md#show-the-cart) en `description` con productos y cantidades, sin datos personales. Para el QR dinámico, codificá la cadena de `Order::qr_data()` sin modificarla. El [modelo de orden QR](../src/qr/orders.rs) acepta de uno a diez ítems y controla el cálculo del total en centavos.

En [una prueba de QR en Argentina](argentina-tests.md#qr-preview-checks), el celular mostró el resumen completo como un único título. En otra prueba, la API conservó el título y tres renglones separados por `\n` dentro de un solo campo, `description`. Antes de pagar, el celular mostró el título con puntos suspensivos y el total. Los tres renglones quedaron ocultos. Después del pago, [Actividad mostró la aprobación y el importe](argentina-tests.md#multiline-description-after-payment). La descripción y los productos seguían en la orden, aunque no aparecieron en esa pantalla. Al [omitir la descripción](argentina-tests.md#products-without-an-order-description), el comprador vio «Producto» y el total. Para que siempre se vea el desglose, armá el ticket con la orden guardada y mostralo al lado del QR.

## ¿Cómo verifico un webhook de Mercado Pago en Rust?

Conservá los valores originales de `x-signature`, `x-request-id` y el parámetro de consulta `data.id`. Verificá la firma con `webhook::Delivery`, cotejá el ID con el recurso guardado y consultalo con la cuenta del vendedor esperado. La firma no autentica el cuerpo JSON ni confirma el pago. [Probá el ejemplo firmado](../examples/webhook.rs) y revisá los [límites por producto](notifications.md).

## ¿Qué hago si se agota el tiempo de espera de un pago?

Conservá la intención, el contenido enviado y la clave de idempotencia originales. Cobrizo nunca reintenta escrituras automáticamente. Para órdenes QR, el [ejemplo de respuesta perdida](../examples/qr_recovery.rs) busca por referencia y fecha y consulta el ID encontrado. Si faltan resultados o las consultas se contradicen, dejá el caso en revisión. Para otros productos, buscá su operación de consulta en el [mapa de la API](coverage.md).

## ¿Cómo distingo dos devoluciones por el mismo importe?

Compará los ID de devolución y de transacción de pago, los importes y el historial previo contra una consulta nueva. Una respuesta desactualizada puede mostrar sólo el reintegro anterior. El [ejemplo de devolución parcial QR](../examples/qr_refund.rs) reproduce ese caso. Si se perdió el ID de la devolución, conciliá la operación antes de volver a escribir.

## ¿Cómo gestiono suscripciones o conecto varios vendedores?

Para pagos recurrentes usá [suscripciones](../src/pre_approval.rs) y [planes](../src/pre_approval_plan.rs). Para una plataforma con varios comercios, [OAuth](../src/oauth.rs) ofrece operaciones de servidor para autorizar y renovar el acceso. Separá las credenciales de cada vendedor. Consultá la [disponibilidad por país y producto](compatibility.md).

## ¿Qué puedo probar sin una cuenta de Mercado Pago?

Los [ejemplos](../README.es.md#ejemplos) y las pruebas predeterminadas usan datos ficticios. Podés reproducir localmente el alta y la consulta de órdenes, la recuperación de respuestas inciertas y los controles que evitan mostrar un cupón cancelado.

## ¿Qué se verificó con Mercado Pago en Argentina?

- [QR](argentina-tests.md#observed-results) cubre alta, consulta, cancelación y vencimiento. En [dos compras de prueba desde el celular con QR dinámico](argentina-tests.md#mobile-qr-purchase), cada orden tuvo un solo pago con estado `processed/accredited` por el total. Después verificamos por ID la [devolución total del segundo pago](argentina-tests.md#full-refund-of-a-dynamic-qr-order).
- [Point](argentina-tests.md#point-with-a-virtual-terminal) confirmó por API la acreditación y la devolución simuladas del mismo pago en una terminal virtual. También [cancelamos otra orden por API](argentina-tests.md#point-api-cancellation) y verificamos el detalle `canceled_by_api` en el pago.
- [Checkout Pro con Orders](argentina-tests.md#guest-card-approval) informó una acreditación con Visa como invitado. Una [búsqueda en Payments](argentina-tests.md#payments-search-environment-conflict) devolvió un posible pago con `live_mode: true`. Queda por confirmar si corresponde a la misma transacción.
- [Rapipago](argentina-tests.md#checkout-api-via-orders-with-rapipago) y [Pago Fácil](argentina-tests.md#checkout-api-via-orders-with-pago-fácil) emitieron cupones impagos. Tras cancelar el cupón de Pago Fácil, la API seguía devolviendo un enlace y un código de barras.

La [búsqueda de Preferencias](argentina-tests.md#checkout-pro-via-preferences) y la tokenización en el navegador informaron `live_mode: true` en aplicaciones de prueba. En un intento posterior, la consulta independiente de Orders confirmó un [pago automático con Visa](argentina-tests.md#automatic-visa-approval). El [comprador de prueba de Preferencias](argentina-tests.md#registered-buyer-approval) vio la acreditación. Las búsquedas de la orden y del pago coincidieron en la compra. Quedan pendientes las consultas por ID de ese par y los webhooks de Preferencias. Verificamos por separado los [avisos firmados de Checkout API con Orders](argentina-tests.md#signed-order-webhook-and-automatic-capture). En QR falta verificar la entrega de avisos firmados y las devoluciones parciales.
