//! Shared serde and documentation conventions for the schema declarations.

macro_rules! model {
    (Search { $($(#[$attr:meta])* $field:ident:$ty:ty,)* }) => {
        /// Typed search fields and additional resource-specific filters.
        #[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
        pub struct Search {
            /// Extra API query parameters. Use the dedicated fields for limit and offset.
            /// Keys are case insensitive. Never include credentials in filters.
            #[serde(default,skip_serializing_if="std::collections::BTreeMap::is_empty")]
            pub filters:std::collections::BTreeMap<String,String>,
            $(
                #[doc=concat!("Optional `",stringify!($field),"` filter.")]
                $(#[$attr])*
                #[serde(skip_serializing_if="Option::is_none")]
                pub $field:Option<$ty>,
            )*
        }
        impl Search {
            pub(crate) fn query(&self) -> Result<std::collections::BTreeMap<String,String>,crate::Error> {
                crate::pagination::query(self,self.limit,self.offset)
            }
        }
        $crate::redact!(Search);
    };
    ($name:ident { $(#[$attr:meta])* required $required:ident: $rt:ty; $($fields:tt)* }) => {
        $crate::model!(@model [] [] $name { $(#[$attr])* $required:$rt } { $($fields)* });
    };
    (strict $name:ident { $($fields:tt)* }) => {
        $crate::model!(@model [Default,] [#[serde(deny_unknown_fields)]] $name {} { $($fields)* });
    };
    ($name:ident { $($fields:tt)* }) => {
        $crate::model!(@model [Default,] [] $name {} { $($fields)* });
    };
    (@model [$($default:tt)*] [$($config:tt)*] $name:ident { $($(#[$rattr:meta])* $required:ident:$rt:ty)? }
          { $($(#[$attr:meta])* $field:ident:$ty:ty,)* }) => {
        #[doc=concat!("Typed `",stringify!($name),"` wire object. Absent optional fields are omitted.")]
        #[derive($($default)* Clone, serde::Serialize, serde::Deserialize)]
        $($config)*
        pub struct $name {
            $(
                #[doc=concat!("Required `",stringify!($required),"` value.")]
                $(#[$rattr])*
                pub $required:$rt,
            )?
            $(
                #[doc=concat!("Optional `",stringify!($field),"` value.")]
                $(#[$attr])*
                #[serde(skip_serializing_if="Option::is_none")]
                pub $field:Option<$ty>,
            )*
        }
        $crate::redact!($name);
    };
}
pub(crate) use model;

macro_rules! patch {
    ($name:ident { $($(#[$attr:meta])* $field:ident:$ty:ty,)* }) => {
        /// Partial update. Unset fields are omitted. Use explicit null only when supported.
        #[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            $(
                #[doc=concat!("Update for `",stringify!($field),"`.")]
                $(#[$attr])*
                #[serde(default, skip_serializing_if="crate::Field::is_omitted")]
                pub $field:crate::Field<$ty>,
            )*
        }
        $crate::redact!($name);
    }
}
pub(crate) use patch;

/// Omission uses the provider default. Explicit null is ambiguous for capture settings.
pub(crate) fn present<'de, D, T>(de: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    T::deserialize(de).map(Some)
}
