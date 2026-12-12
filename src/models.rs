//! Shared serde and documentation conventions for the schema declarations.

macro_rules! model {
    ($name:ident { required $required:ident: $rt:ty; $($fields:tt)* }) => {
        $crate::model!(@model [] $name { $required:$rt } { $($fields)* });
    };
    ($name:ident { $($fields:tt)* }) => {
        $crate::model!(@model [Default,] $name {} { $($fields)* });
    };
    (@model [$($default:tt)*] $name:ident { $($required:ident:$rt:ty)? }
          { $($(#[$attr:meta])* $field:ident:$ty:ty,)* }) => {
        #[doc=concat!("Typed `",stringify!($name),"` wire object. Absent optional fields are omitted.")]
        #[derive($($default)* Clone, serde::Serialize, serde::Deserialize)]
        pub struct $name {
            $(
                #[doc=concat!("Required `",stringify!($required),"` value.")]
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
