use acloud_runtime::{Fault, Val};

use crate::convert::{amount, bytes, list, malformed, optional_value, subject, text, texts};

pub(crate) trait Wire: Sized {
    fn read(value: &Val) -> Result<Self, Fault>;

    fn take<'a>(rest: &mut Rest<'a>) -> Result<Self, Fault> {
        Self::read(rest.args.next().ok_or_else(malformed)?)
    }
}

pub(crate) struct Rest<'a> {
    args: std::slice::Iter<'a, Val>,
    block: Option<&'a [u8]>,
}

impl<'a> Rest<'a> {
    pub(crate) fn of(args: &'a [Val], block: Option<&'a [u8]>) -> Self {
        Self {
            args: args.iter(),
            block,
        }
    }

    pub(crate) fn only(mut self) -> Option<&'a Val> {
        let first = self.args.next()?;
        self.spent().then_some(first)
    }

    pub(crate) fn spent(&mut self) -> bool {
        self.args.next().is_none() && self.block.is_none()
    }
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

    fn take<'a>(rest: &mut Rest<'a>) -> Result<Self, Fault> {
        match rest.block.take() {
            Some(block) => Ok(block.to_vec()),
            None => Self::read(rest.args.next().ok_or_else(malformed)?),
        }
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
                rest: crate::capability::Rest<'_>,
            ) -> Result<Self, acloud_runtime::Fault> {
                let mut rest = rest;
                let call = match function {
                    $($function => Self::$variant {
                        $($field: <$kind as crate::capability::Wire>::take(&mut rest)?),*
                    },)*
                    _ => return Err(crate::convert::malformed()),
                };
                match rest.spent() {
                    true => Ok(call),
                    false => Err(crate::convert::malformed()),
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
