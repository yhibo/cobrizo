<div align="center">

[English](README.md) · **Español** &nbsp; | &nbsp; [QR](docs/qr.md) &nbsp; [API](docs/coverage.md) &nbsp; [Verificación](docs/verification.md) &nbsp; [Seguridad](SECURITY.md)

</div>

<h1 align="center">
  <img src="docs/assets/cobrizo.png" width="100%" alt="Cobrizo">
</h1>

**Cobrizo es un SDK no oficial de Rust para las API de servidor de Mercado Pago.** Creá órdenes QR, consultá pagos y conciliá devoluciones con importes decimales exactos y un cliente HTTP asíncrono que reutiliza las conexiones.

**0.1.0 · Versión preliminar.** El [mapa de la API](docs/coverage.md) toma como referencia el **[SDK de Go 1.17.0](docs/go.md)**, con 19 recursos y 81 métodos. También incluye el [cliente de Node.js 3.7.0](docs/node-coverage.md). Las [verificaciones en el entorno de prueba argentino](docs/argentina-tests.md) confirmaron la creación y la cancelación en las tres modalidades de QR. Al repetir una solicitud dinámica con la misma clave, se conservaron los identificadores de la orden y del pago. Falta verificar los pagos del comprador y las devoluciones.

## Probá una orden QR localmente

Necesitás **Rust 1.90 o posterior**, Cargo, un compilador de C y CMake. El cliente HTTPS usa rustls con AWS-LC. Desde la carpeta del SDK, ejecutá el [ejemplo de QR](examples/qr.rs) sin credenciales.

```sh
cargo run --locked --example qr
```

El ejemplo inicia un simulador HTTP local, crea una orden híbrida por dos unidades de ARS 24,99 cada una y vuelve a consultar la orden para comprobar el estado del pago.

Si ves `Local QR order is still awaiting payment.`, la prueba salió bien y la orden sigue pendiente de pago. El simulador devuelve `created` y nunca mueve dinero. La [guía de integración](docs/pos-integration.md) detalla qué identificadores e importes guardar antes de enviar la orden.

### Recuperá una orden y verificá una devolución

```sh
cargo run --locked --example qr_recovery
cargo run --locked --example qr_refund
```

- [Respuesta perdida](examples/qr_recovery.rs) corta la conexión después de que el servidor recibe la orden. Una búsqueda por referencia y una consulta por ID recuperan la orden pendiente sin volver a crearla.
- [Devolución parcial](examples/qr_refund.rs) distingue dos reintegros de ARS 5,00 sobre el mismo pago. Espera a que el ID de la nueva devolución coincida con el historial completo, aunque la primera consulta traiga datos desactualizados.

Los dos ejemplos usan un simulador local y guardan el estado en memoria. Antes de adaptarlos, revisá la [guía de recuperación y sus límites](docs/qr.md#recovery-and-limits).

## Usá el SDK en una aplicación Rust

El crate todavía no está publicado. Si tu aplicación y este repositorio están en carpetas hermanas, agregá estas dependencias al `Cargo.toml` de tu aplicación.

```toml
[dependencies.cobrizo]
path = "../mercadopago-rs"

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

Para probar el circuito completo, copiá [`examples/qr.rs`](examples/qr.rs) en `src/main.rs` y ejecutá `cargo run`. Usá `Client::loopback` para un simulador local. **Un cliente creado con `Client::new` envía solicitudes a la API compartida.** Antes de usar una credencial, verificá por separado el entorno de prueba, la aplicación y el vendedor. El prefijo del token por sí solo no identifica el entorno.

## Elegí una API

| Tarea | Por dónde empezar |
|---|---|
| Crear órdenes QR argentinas y administrar sucursales y cajas | [QR estático, dinámico e híbrido](docs/qr.md) |
| Crear pagos, hacer devoluciones y gestionar preferencias de checkout | [Ejemplo de pago](examples/payment.rs) y [matriz de operaciones](docs/coverage.md) |
| Trabajar con clientes, tarjetas, suscripciones, OAuth o Point | [Mapa de la API](docs/coverage.md) y [disponibilidad por país](docs/compatibility.md) |
| Administrar terminales Point o consultar cuotas | [Operaciones adicionales y límites de disponibilidad](docs/extensions.md) |
| Verificar firmas v1 de webhooks y conciliar una notificación | [Notificaciones](docs/notifications.md) |
| Migrar desde Go o Node.js | [Guía de migración](docs/migration.md) y [decisiones del port](PORTING.md) |

Usá `Amount` para los decimales que Orders recibe como texto y `NumberAmount` para los campos numéricos de Payments. Ejecutá `cargo run --locked --example payment` para comprobar en memoria los importes exactos en el JSON de un pago y una devolución parcial.

Revisá las reglas de la moneda y del producto antes de armar la solicitud. La simulación de eventos de Point solo corresponde a órdenes de prueba de Point.

## Si no sabés si la operación se completó

1. Guardá la solicitud y su clave de idempotencia **antes de enviarla**. Usá una clave distinta para cada operación nueva que la admita.
2. Si se agota el tiempo de espera, se cancela la tarea o se pierde la respuesta, consultá la orden con el cliente del vendedor original. Si no recibiste el ID al crearla, buscala por referencia externa y fecha y conciliá los resultados. El SDK nunca reintenta escrituras automáticamente. Si corresponde reintentar, conservá la clave y el contenido originales.
3. Antes de entregar la compra, verificá el vendedor, la referencia, la moneda, el importe, el pago y las devoluciones. Un escaneo o una notificación por sí solos no confirman el pago. En las rutas que exigen firma, rechazá los mensajes sin firma válida y conciliá las órdenes pendientes por separado.

Evitá registrar tokens, firmas, datos personales y contenido de códigos QR. Consultá la [guía de problemas frecuentes](docs/troubleshooting.md) y la [política de seguridad](SECURITY.md).

## Verificá el código y colaborá

```sh
cargo test --locked
cargo doc --locked --no-deps
```

Abrí `target/doc/cobrizo/index.html` para consultar la API. Las pruebas predeterminadas no requieren cuenta. El [registro de verificación](docs/verification.md), la [configuración de CI](.github/workflows/ci.yml) y la [guía de contribución](CONTRIBUTING.md) detallan los controles.

Cobrizo es un proyecto comunitario independiente, sin afiliación ni aval de Mercado Pago. La publicación en crates.io está deshabilitada. Todavía no se otorgó una licencia de redistribución para el trabajo original. Revisá las [licencias y los avisos](docs/licenses.md) antes de distribuirlo.
