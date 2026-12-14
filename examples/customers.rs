//! Manage a synthetic customer and two saved cards without handling raw card data.
//! All keys here are local fixtures. Persist a distinct key for each write intent.
#[path = "support/server.rs"]
pub mod server;

use cobrizo::{Client, Field, Id, card_token, customer, customer_card};
use serde_json::{Value, json};
use server::Step;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

async fn register(client: &Client) -> Result<Id> {
    let customers = client.customer();
    let query = customer::Search {
        email: Some("reader@example.invalid".into()),
        limit: Some(2),
        ..customer::Search::default()
    };
    let before = customers.search(&query).await?;
    if before.paging.and_then(|p| p.total) != Some(0)
        || !matches!(before.results.as_deref(), Some([]))
    {
        return Err("expected a new customer in this fixture".into());
    }

    // An empty page cannot prevent a concurrent creation. Track the returned ID.
    let input = customer::Create {
        email: query.email.clone(),
        ..customer::Create::default()
    };
    let created = customers.create(&input, &"local-profile".parse()?).await?;
    if created.email != input.email || created.live_mode != Some(false) {
        return Err("unexpected customer or environment".into());
    }
    let change = customer::Update {
        description: Field::Value("Book club".into()),
        ..customer::Update::default()
    };
    let updated = customers
        .update(&created.id, &change, &"local-describe".parse()?)
        .await?;
    let current = customers.get(&created.id).await?;
    let mut matches = customers.search_all(&query);
    let found = matches
        .next()
        .await?
        .ok_or("customer missing from search")?;
    if matches.next().await?.is_some() {
        return Err("ambiguous customer search".into());
    }
    for profile in [updated, current, found] {
        if profile.id != created.id
            || profile.email != input.email
            || profile.live_mode != Some(false)
            || profile.description.as_deref() != Some("Book club")
        {
            return Err("customer lookup disagrees with the update".into());
        }
    }
    Ok(created.id)
}

fn check_token(token: &card_token::CardTokenResponse, card: &Id) -> Result<()> {
    if token.card_id.as_deref() != Some(card.as_str())
        || token.live_mode != Some(false)
        || token.status.as_deref() != Some("active")
    {
        return Err("unexpected card, environment or token state".into());
    }
    Ok(())
}

async fn manage_saved_card(client: &Client, owner: &Id) -> Result<()> {
    // A secure client-side field supplies the first opaque, single-use token.
    let cards = client.customer_card();
    let input = customer_card::Create {
        token: Some("fixture-first".into()),
        ..customer_card::Create::default()
    };
    let saved = cards.create(owner, &input, &"local-save".parse()?).await?;
    if saved.customer_id.as_deref() != Some(owner.as_str()) || saved.live_mode != Some(false) {
        return Err("unexpected card owner or environment".into());
    }
    let patch = customer_card::Update {
        expiration_year: Field::Value(2034),
        ..customer_card::Update::default()
    };
    let updated = cards
        .update(owner, &saved.id, &patch, &"local-renew".parse()?)
        .await?;
    let current = cards.get(owner, &saved.id).await?;
    let list = cards.list(owner).await?;
    let [listed] = list.as_slice() else {
        return Err("expected one saved card".into());
    };
    for card in [&updated, &current, listed] {
        if card.id != saved.id
            || card.customer_id != saved.customer_id
            || card.live_mode != Some(false)
            || card.expiration_year != Some(2034)
        {
            return Err("inconsistent saved card".into());
        }
    }

    // Exercise the server token API with saved IDs only. Never log the lookup URL.
    let tokens = client.card_token();
    let request = card_token::Create {
        card_id: Some(current.id.as_str().to_owned()),
        customer_id: Some(owner.as_str().to_owned()),
        ..card_token::Create::default()
    };
    let issued = tokens.create(&request, &"local-token".parse()?).await?;
    check_token(&issued, &current.id)?;
    let verified = tokens.get(&issued.id).await?;
    check_token(&verified, &current.id)?;
    if verified.id != issued.id {
        return Err("mismatched token ID".into());
    }
    let removed = cards
        .remove(owner, &saved.id, &"local-unlink".parse()?)
        .await?;
    if removed.id != saved.id
        || removed.customer_id != saved.customer_id
        || removed.live_mode != Some(false)
    {
        return Err("unexpected saved card removal".into());
    }
    Ok(())
}

// Customer also exposes aliases for four card operations. Use a new single-use token.
async fn manage_second_card(client: &Client, owner: &Id) -> Result<()> {
    let profiles = client.customer();
    let second = customer::CreateCard {
        token: Some("fixture-second".into()),
        ..customer::CreateCard::default()
    };
    let saved = profiles
        .create_card(owner, &second, &"local-second".parse()?)
        .await?;
    let list = profiles.list_cards(owner).await?;
    let [listed] = list.as_slice() else {
        return Err("expected one replacement card".into());
    };
    let current = profiles.get_card(owner, &saved.id).await?;
    for card in [&saved, listed, &current] {
        if card.id != saved.id
            || card.customer_id.as_deref() != Some(owner.as_str())
            || card.live_mode != Some(false)
        {
            return Err("unexpected replacement card".into());
        }
    }
    let removed = profiles
        .remove_card(owner, &saved.id, &"local-drop-second".parse()?)
        .await?;
    if removed.id != saved.id
        || removed.customer_id != saved.customer_id
        || removed.live_mode != Some(false)
    {
        return Err("unexpected replacement card removal".into());
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let (client, server) = server::simulate(fixtures()?).await?;
    let owner = register(&client).await?;
    manage_saved_card(&client, &owner).await?;
    manage_second_card(&client, &owner).await?;
    let removed = client
        .customer()
        .remove(&owner, &"local-close".parse()?)
        .await?;
    server.await??;
    if removed.id != owner || removed.live_mode != Some(false) {
        return Err("unexpected customer removal".into());
    }
    println!("Verified a local customer, saved cards and an unused test token.");
    Ok(())
}

fn fixtures() -> Result<Vec<Step>> {
    let search = "/v1/customers/search?email=reader%40example.invalid&limit=2&offset=0";
    let profile = "/v1/customers/reader";
    let cards = "/v1/customers/reader/cards";
    let first = "/v1/customers/reader/cards/71";
    let second = "/v1/customers/reader/cards/72";
    let mut reader = json!({"id":"reader","email":"reader@example.invalid","live_mode":false});
    let created = Step::json(
        "POST",
        "/v1/customers",
        Some(&"local-profile".parse()?),
        json!({"email":"reader@example.invalid"}),
        reader.clone(),
    )
    .status(201);
    reader["description"] = json!("Book club");
    let mut card = json!({"id":71,"customer_id":"reader","live_mode":false,"expiration_year":2031});
    let saved = Step::json(
        "POST",
        cards,
        Some(&"local-save".parse()?),
        json!({"token":"fixture-first"}),
        card.clone(),
    )
    .status(201);
    card["expiration_year"] = json!(2034);
    let token = json!({"id":"fixture-unused","card_id":"71","live_mode":false,"status":"active"});
    let replacement = json!({"id":72,"customer_id":"reader","live_mode":false});
    let remove = |path: &str, intent: &str, response: Value| -> Result<Step> {
        Ok(Step::request(
            "DELETE",
            path,
            Some(&intent.parse()?),
            Vec::new(),
            Some(response),
        ))
    };
    Ok(vec![
        Step::get(search, json!({"paging":{"total":0},"results":[]})),
        created,
        Step::json(
            "PUT",
            profile,
            Some(&"local-describe".parse()?),
            json!({"description":"Book club"}),
            reader.clone(),
        ),
        Step::get(profile, reader.clone()),
        Step::get(search, json!({"paging":{"total":1},"results":[reader]})),
        saved,
        Step::json(
            "PUT",
            first,
            Some(&"local-renew".parse()?),
            json!({"expiration_year":2034}),
            card.clone(),
        ),
        Step::get(first, card.clone()),
        Step::get(cards, json!([card])),
        Step::json(
            "POST",
            "/v1/card_tokens",
            Some(&"local-token".parse()?),
            json!({"card_id":"71","customer_id":"reader"}),
            token.clone(),
        )
        .status(201),
        Step::get("/v1/card_tokens/fixture-unused", token),
        remove(first, "local-unlink", card)?,
        Step::json(
            "POST",
            cards,
            Some(&"local-second".parse()?),
            json!({"token":"fixture-second"}),
            replacement.clone(),
        )
        .status(201),
        Step::get(cards, json!([replacement])),
        Step::get(second, replacement.clone()),
        remove(second, "local-drop-second", replacement)?,
        remove(profile, "local-close", reader)?,
    ])
}

#[test]
fn active_token_without_test_mode_cannot_pass() -> Result<()> {
    let token = serde_json::from_value(json!({"id":"sample","card_id":"71","status":"active"}))?;
    assert!(check_token(&token, &"71".parse()?).is_err());
    Ok(())
}
