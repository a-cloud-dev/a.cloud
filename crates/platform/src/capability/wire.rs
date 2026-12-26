use acloud_runtime::{Fault, Val};

use crate::convert::{amount, bytes, list, malformed, optional_value, subject, text, texts};

pub(crate) trait Wire: Sized {
    fn read(value: &Val) -> Result<Self, Fault>;
}

pub(crate) trait Shown {
    fn show(self) -> Val;
}

impl Wire for String {
    fn read(value: &Val) -> Result<Self, Fault> {
        text(value).map(str::to_owned)
    }
}

impl Shown for String {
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
}

impl Shown for bool {
    fn show(self) -> Val {
        Val::Bool(self)
    }
}

impl Wire for Vec<u8> {
    fn read(value: &Val) -> Result<Self, Fault> {
        bytes(list(value)?)
    }
}

impl Shown for Vec<u8> {
    fn show(self) -> Val {
        Val::List(self.into_iter().map(Val::U8).collect())
    }
}

impl Wire for (String, String) {
    fn read(value: &Val) -> Result<Self, Fault> {
        subject(value)
    }
}

impl Wire for Vec<String> {
    fn read(value: &Val) -> Result<Self, Fault> {
        texts(value)
    }
}

impl Wire for u32 {
    fn read(value: &Val) -> Result<Self, Fault> {
        amount(value)
    }
}

impl Shown for u32 {
    fn show(self) -> Val {
        Val::U32(self)
    }
}

impl Wire for Option<(String, String)> {
    fn read(value: &Val) -> Result<Self, Fault> {
        optional_value(value)?.map(subject).transpose()
    }
}

impl Wire for Option<String> {
    fn read(value: &Val) -> Result<Self, Fault> {
        optional_value(value)?
            .map(|one| text(one).map(str::to_owned))
            .transpose()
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
