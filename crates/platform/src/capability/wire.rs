use acloud_runtime::{Fault, Val};

use crate::convert::{bytes, list, malformed, text};

pub(crate) trait Wire: Sized {
    fn read(value: &Val) -> Result<Self, Fault>;
    fn show(self) -> Val;
}

impl Wire for String {
    fn read(value: &Val) -> Result<Self, Fault> {
        text(value).map(str::to_owned)
    }

    fn show(self) -> Val {
        Val::String(self)
    }
}

impl Wire for bool {
    fn read(value: &Val) -> Result<Self, Fault> {
        match value {
            Val::Bool(flag) => Ok(*flag),
            _ => Err(malformed()),
        }
    }

    fn show(self) -> Val {
        Val::Bool(self)
    }
}

impl Wire for Vec<u8> {
    fn read(value: &Val) -> Result<Self, Fault> {
        bytes(list(value)?)
    }

    fn show(self) -> Val {
        Val::List(self.into_iter().map(Val::U8).collect())
    }
}

macro_rules! is_reading_word {
    () => {
        false
    };
    (reading) => {
        true
    };
}

macro_rules! calls {
    (pub(crate) enum $name:ident {
        $($($word:ident)? $function:literal => $variant:ident { $($field:ident: $kind:ty),* },)*
    }) => {
        pub(crate) enum $name {
            $($variant { $($field: $kind),* },)*
        }

        #[cfg(test)]
        impl $name {
            pub(crate) const FUNCTIONS: &[(&str, bool)] =
                &[$(($function, crate::capability::is_reading_word!($($word)?)),)*];
        }

        impl crate::capability::Call for $name {
            fn read(
                function: &str,
                args: &[acloud_runtime::Val],
            ) -> Result<Self, acloud_runtime::Fault> {
                match (function, args) {
                    $(($function, [$($field),*]) => Ok(Self::$variant {
                        $($field: <$kind as crate::capability::Wire>::read($field)?),*
                    }),)*
                    _ => Err(crate::convert::malformed()),
                }
            }

            fn is_reading(&self) -> bool {
                match self {
                    $(Self::$variant { .. } =>
                        crate::capability::is_reading_word!($($word)?),)*
                }
            }
        }
    };
}

pub(crate) use {calls, is_reading_word};
