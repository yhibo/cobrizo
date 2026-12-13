[English](../README.md) · [Español](../README.es.md) · **Português** · [API](coverage.md)

# Cobrizo · SDK de Mercado Pago para Rust

Cobrizo é um SDK comunitário não oficial para integrar as APIs de servidor do Mercado Pago em Rust. Usa Tokio, reutiliza conexões HTTP e mantém os valores decimais exatos. A versão é preliminar. O pacote `cobrizo` está disponível pelo [Git ou por uma cópia local](../README.md#install-with-cargo). A publicação no crates.io está desativada.

## Como testar sem credenciais

Instale Rust 1.90 ou superior, Cargo, um compilador C e CMake. Os exemplos usam dados fictícios e rodam sem uma conta do Mercado Pago.

```sh
git clone https://github.com/yhibo/cobrizo.git
cd cobrizo
cargo run --locked --example checkout_pro
cargo run --locked --example webhook
cargo run --locked --example payment
```

- **Checkout Pro**. [Crie e consulte uma preferência](checkout-pro.md) com `client.preference()`. O simulador usa dois itens em pesos argentinos. Uma preferência criada ainda requer a confirmação do pagamento.
- **Webhooks**. O [exemplo de assinatura](../examples/webhook.rs) valida uma notificação sintética e rejeita uma alteração do identificador. Consulte o recurso na conta correta antes de considerar o pagamento aprovado.
- **Pagamentos e reembolsos**. O [exemplo em memória](../examples/payment.rs) usa `NumberAmount` para números JSON. Para valores decimais enviados como texto na API de Orders, use `Amount`.

Confira a [matriz de verificação](flows.md) para distinguir os fluxos locais de Checkout Pro com Preferências ou Orders, Checkout API, assinaturas e Point dos testes externos argentinos.

## O que foi verificado no Brasil?

Os testes externos de QR, Checkout Pro e Checkout API com Rapipago usaram [aplicações de teste da Argentina](argentina-tests.md). Eles não comprovam o funcionamento com uma conta brasileira. Consulte a [matriz por país e produto](compatibility.md) e a [documentação brasileira do Mercado Pago](https://www.mercadopago.com.br/developers/pt) antes de adaptar os exemplos a BRL ou Pix.

Se o seu projeto usa `mercadopago_sdk_rust`, confira o [guia de migração](migration.md#moving-from-mercadopago-sdk-rust). Verifique os [direitos de distribuição](licenses.md) antes de redistribuir o código.
