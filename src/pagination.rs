//! Shared parameters for the ten searchable Go clients.
use crate::Error;
use std::collections::BTreeMap;

pub(crate) fn query(
    input: &impl serde::Serialize,
    limit: Option<u64>,
    offset: Option<u64>,
) -> Result<BTreeMap<String, String>, Error> {
    let bad = || Error::InvalidInput("invalid search parameter");
    let serde_json::Value::Object(mut fields) = serde_json::to_value(input).map_err(|_| bad())?
    else {
        return Err(bad());
    };
    let mut params = BTreeMap::new();
    if let Some(serde_json::Value::Object(filters)) = fields.remove("filters") {
        for (name, value) in filters {
            let name = name.to_ascii_lowercase();
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
                || [
                    "token",
                    "secret",
                    "authorization",
                    "password",
                    "api_key",
                    "api-key",
                    "card_number",
                    "security_code",
                ]
                .iter()
                .any(|key| name.contains(key))
                || params
                    .insert(name, value.as_str().ok_or_else(bad)?.to_owned())
                    .is_some()
            {
                return Err(bad());
            }
        }
    }
    for (name, value) in fields {
        let value = match value {
            serde_json::Value::String(s) => s,
            serde_json::Value::Bool(b) => b.to_string(),
            serde_json::Value::Number(n) => n.to_string(),
            _ => return Err(bad()),
        };
        params.insert(name, value);
    }
    params.insert(
        "limit".into(),
        limit.filter(|n| *n > 0).unwrap_or(30).to_string(),
    );
    params.insert("offset".into(), offset.unwrap_or_default().to_string());
    Ok(params)
}

macro_rules! cursor {
    ($item:ty) => {
        impl<'a> Api<'a> {
            /// Load matching results lazily. Stops on an empty page or when the total is reached.
            pub fn search_all(&self, query: &Search) -> Results<'a> {
                Results {
                    api: *self,
                    query: query.clone(),
                    items: Vec::new().into_iter(),
                    done: false,
                }
            }
        }

        /// A lazy cursor with an independent offset. Dropping the cursor stops further reads.
        #[derive(Debug)]
        pub struct Results<'a> {
            api: Api<'a>,
            query: Search,
            items: std::vec::IntoIter<$item>,
            done: bool,
        }
        impl Results<'_> {
            /// Return the next item, fetching one page if needed.
            /// # Errors
            /// Propagates retrieval errors without advancing the offset.
            pub async fn next(&mut self) -> Result<Option<$item>, Error> {
                if let Some(item) = self.items.next() {
                    return Ok(Some(item));
                }
                if self.done {
                    return Ok(None);
                }
                let offset = self.query.offset.unwrap_or_default();
                self.query.offset = Some(offset);
                if self.query.limit.unwrap_or_default() == 0 {
                    self.query.limit = Some(100);
                }
                let page = self.api.search(&self.query).await?;
                let items = page.results.unwrap_or_default();
                let next = offset
                    .checked_add(items.len() as u64)
                    .ok_or(Error::InvalidInput("pagination overflow"))?;
                self.done = items.is_empty()
                    || page
                        .paging
                        .and_then(|p| p.total)
                        .is_some_and(|total| next >= total);
                self.query.offset = Some(next);
                self.items = items.into_iter();
                Ok(self.items.next())
            }
        }
    };
}
pub(crate) use cursor;
