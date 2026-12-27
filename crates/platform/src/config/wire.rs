use acloud_apps::settings::SettingValue;

use crate::Settings;
use acloud_runtime::Val;
use async_trait::async_trait;

use crate::capability::{About, Answer, Capability, Turn, calls};
use crate::convert::{case, optional, string};

calls! { pub(crate) enum ConfigCall {
    reading "get" => Get { name: String },
} }

fn shown(value: SettingValue) -> Val {
    match value {
        SettingValue::Text(text) => case("text", string(text)),
        SettingValue::Integer(number) => case("integer", Val::S64(number)),
        SettingValue::Boolean(flag) => case("boolean", Val::Bool(flag)),
    }
}

pub(crate) struct Config {
    pub(crate) settings: Settings,
}

#[async_trait]
impl Capability for Config {
    const ABOUT: About = About {
        name: "config",
        wit: include_str!("../../wit/config.wit"),
    };
    type Call = ConfigCall;

    async fn call(&self, turn: &mut Turn<'_>, call: ConfigCall) -> Answer {
        let ConfigCall::Get { name } = call;
        let found = self.settings.get(turn.call, &name).await?;
        Ok(Some(optional(found.map(shown))))
    }
}
