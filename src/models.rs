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
        $crate::model!(@model [serde::Deserialize,] [] $name { $(#[$attr])* $required:$rt } { $($fields)* });
    };
    (object $name:ident { required $id:ident: $rt:ty; $($(#[$attr:meta])* $field:ident:$ty:ty,)* }) => {
        $crate::model!(@model [] [] $name { $id:$rt } { $($(#[$attr])* $field:$ty,)* });
        $crate::models::object_decoder!($name { $id:$rt, $($(#[$attr])* $field:Option<$ty>,)* });
    };
    (object $name:ident { $($(#[$attr:meta])* $field:ident:$ty:ty,)* }) => {
        $crate::model!(@model [Default,] [] $name {} { $($(#[$attr])* $field:$ty,)* });
        $crate::models::object_decoder!($name { $($(#[$attr])* $field:Option<$ty>,)* });
    };
    (strict $name:ident { $($fields:tt)* }) => {
        $crate::model!(@model [Default, serde::Deserialize,] [#[serde(deny_unknown_fields)]] $name {} { $($fields)* });
    };
    ($name:ident { $($fields:tt)* }) => {
        $crate::model!(@model [Default, serde::Deserialize,] [] $name {} { $($fields)* });
    };
    (@model [$($derive:tt)*] [$($config:tt)*] $name:ident { $($(#[$rattr:meta])* $required:ident:$rt:ty)? }
          { $($(#[$attr:meta])* $field:ident:$ty:ty,)* }) => {
        #[doc=concat!("Typed `",stringify!($name),"` wire object. Absent optional fields are omitted.")]
        #[derive($($derive)* Clone, serde::Serialize)]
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

// Serde's derived struct decoder also accepts positional lists. Require a
// map for named receipts, preserving raw fields and duplicate key errors
// without allocating an intermediate object or parsing the body twice.
macro_rules! object_decoder {
    ($(#[$config:meta])* $name:ident { $($(#[$attr:meta])* $field:ident:$ty:ty,)* }) => {
        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                struct Object;
                impl<'de> serde::de::Visitor<'de> for Object {
                    type Value = $name;

                    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                        f.write_str(concat!("a ", stringify!($name), " object"))
                    }

                    fn visit_map<M: serde::de::MapAccess<'de>>(self, map: M) -> Result<$name, M::Error> {
                        #[derive(serde::Deserialize)]
                        $(#[$config])*
                        struct Fields {
                            $($(#[$attr])* $field: $ty,)*
                        }
                        let fields: Fields = serde::Deserialize::deserialize(
                            serde::de::value::MapAccessDeserializer::new(map),
                        )?;
                        Ok($name { $($field: fields.$field,)* })
                    }
                }
                d.deserialize_map(Object)
            }
        }
    };
}
pub(crate) use object_decoder;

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
