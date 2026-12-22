use acloud_api::{AiBlock, AiBlockAction, AiEntityCard};
use serde_json::{Map, Value};

pub fn confine(plugin_id: &str, version: &str, blocks: Vec<AiBlock>) -> Vec<AiBlock> {
    blocks
        .into_iter()
        .filter_map(|block| match block {
            AiBlock::PluginSlot(mut slot) if slot.plugin_id == plugin_id => {
                version.clone_into(&mut slot.plugin_version);
                Some(AiBlock::PluginSlot(slot))
            }
            AiBlock::Entity(card) => Some(AiBlock::Entity(own_card(plugin_id, card))),
            AiBlock::Visual(visual) => Some(AiBlock::Visual(visual)),
            AiBlock::PluginSlot(_) | AiBlock::ActionPreview(_) => None,
        })
        .collect()
}

fn own_card(plugin_id: &str, mut card: AiEntityCard) -> AiEntityCard {
    card.href = card.href.filter(|href| is_own_page(plugin_id, href));
    card.actions = card
        .actions
        .into_iter()
        .filter(|action| action.action == "plugin_action")
        .map(|action| own_action(plugin_id, action))
        .collect();
    card
}

fn own_action(plugin_id: &str, mut action: AiBlockAction) -> AiBlockAction {
    let mut payload = match action.payload {
        Value::Object(fields) => fields,
        _ => Map::new(),
    };
    payload.insert("pluginId".to_owned(), Value::from(plugin_id));
    action.payload = Value::Object(payload);
    action
}

fn is_own_page(plugin_id: &str, href: &str) -> bool {
    href.strip_prefix("/apps/")
        .and_then(|rest| rest.strip_prefix(plugin_id))
        .is_some_and(|rest| {
            (rest.is_empty() || rest.starts_with('/'))
                && !rest.contains("..")
                && !rest.contains(['%', '\\'])
        })
}

#[cfg(test)]
mod tests {
    use acloud_api::{AiActionCard, AiPluginBlock, PluginSlotMode, ResourceAccess};
    use serde_json::json;

    use super::*;

    fn slot(plugin_id: &str) -> AiBlock {
        AiBlock::PluginSlot(AiPluginBlock {
            plugin_id: plugin_id.to_owned(),
            plugin_version: "../../admin".to_owned(),
            slot_id: "main".to_owned(),
            title: "Slot".to_owned(),
            mode: PluginSlotMode::Declarative,
            entry: "render".to_owned(),
            props: json!({}),
            access: ResourceAccess::Available,
        })
    }

    fn card(href: &str, action: &str) -> AiBlock {
        AiBlock::Entity(AiEntityCard {
            entity_kind: "thing".to_owned(),
            id: "1".to_owned(),
            title: "Card".to_owned(),
            subtitle: None,
            status: None,
            tone: None,
            href: Some(href.to_owned()),
            meta: Vec::new(),
            actions: vec![AiBlockAction {
                id: "go".to_owned(),
                label: "Go".to_owned(),
                action: action.to_owned(),
                payload: json!({ "pluginId": "other", "action": "wipe" }),
                primary: true,
            }],
        })
    }

    #[test]
    fn a_plugin_cannot_speak_for_another_one() {
        let preview = AiBlock::ActionPreview(AiActionCard {
            token: "t".to_owned(),
            tool: "t".to_owned(),
            app: "files".to_owned(),
            title: "Delete".to_owned(),
            summary: String::new(),
            fields: Vec::new(),
        });
        let kept = confine(
            "mine",
            "1.0.0",
            vec![slot("other"), slot("../admin"), slot("mine"), preview],
        );
        let [AiBlock::PluginSlot(own)] = kept.as_slice() else {
            panic!("only the own slot stays: {kept:?}");
        };
        assert_eq!(own.plugin_version, "1.0.0");
    }

    #[test]
    fn cards_link_and_act_only_within_the_own_plugin() {
        for href in [
            "//evil.example",
            "/logout",
            "/apps/minefield",
            "/apps/mine/../other",
        ] {
            let kept = confine("mine", "1", vec![card(href, "export_drive_csv")]);
            let [AiBlock::Entity(found)] = kept.as_slice() else {
                panic!("the card stays");
            };
            assert_eq!(found.href, None, "{href}");
            assert!(found.actions.is_empty());
        }
        let kept = confine("mine", "1", vec![card("/apps/mine/a", "plugin_action")]);
        let [AiBlock::Entity(found)] = kept.as_slice() else {
            panic!("the card stays");
        };
        assert_eq!(found.href.as_deref(), Some("/apps/mine/a"));
        assert_eq!(found.actions[0].payload["pluginId"], "mine");
    }
}
