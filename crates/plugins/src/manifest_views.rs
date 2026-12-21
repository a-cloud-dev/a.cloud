use acloud_api::{
    PluginCatalogItemView, PluginConfigFieldType, PluginConfigFieldView, PluginEditorView,
    PluginRuntime, PluginSlotMode, PluginSlotView, PluginStatus, ResourceAccess,
};

use crate::manifest::PluginManifest;

impl PluginManifest {
    pub fn runtime_enum(&self) -> PluginRuntime {
        match self.runtime.as_str() {
            "http" => PluginRuntime::Http,
            "builtin" => PluginRuntime::Builtin,
            _ => PluginRuntime::Wasm,
        }
    }

    pub fn config_field_views(&self, present_keys: &[String]) -> Vec<PluginConfigFieldView> {
        self.config
            .instance
            .iter()
            .map(|(key, spec)| PluginConfigFieldView {
                key: key.clone(),
                label: spec.label.clone().unwrap_or_else(|| key.clone()),
                field_type: parse_field_type(&spec.field_type),
                required: spec.required,
                default_value: spec.default.clone(),
                options: spec.options.clone(),
                has_value: present_keys.iter().any(|present| present == key),
            })
            .collect()
    }

    pub fn slot_views(&self, access: &ResourceAccess) -> Vec<PluginSlotView> {
        self.contributes
            .slots
            .iter()
            .enumerate()
            .map(|(index, slot)| PluginSlotView {
                plugin_id: self.id.clone(),
                plugin_version: self.version.clone(),
                id: if slot.id.is_empty() {
                    format!("slot-{index}")
                } else {
                    slot.id.clone()
                },
                target: slot.target.clone(),
                mode: parse_slot_mode(&slot.mode),
                entry: slot.entry.clone(),
                title: if slot.title.is_empty() {
                    self.name.clone()
                } else {
                    slot.title.clone()
                },
                access: access.clone(),
            })
            .collect()
    }

    pub fn editor_views(&self, access: &ResourceAccess) -> Vec<PluginEditorView> {
        let icon_url = self.icon.as_deref().map(|path| {
            format!(
                "/plugin-assets/{}/{}/{}",
                self.id,
                self.version,
                path.trim_start_matches('/')
            )
        });
        self.contributes
            .editors
            .iter()
            .enumerate()
            .map(|(index, editor)| PluginEditorView {
                templates: editor
                    .templates
                    .iter()
                    .map(|item| acloud_api::PluginProjectTemplate {
                        id: item.id.clone(),
                        label: item.label.clone(),
                        folder: item.folder.clone(),
                        main: item.main.clone(),
                    })
                    .collect(),
                plugin_id: self.id.clone(),
                plugin_version: self.version.clone(),
                id: if editor.id.is_empty() {
                    format!("editor-{index}")
                } else {
                    editor.id.clone()
                },
                title: if editor.title.is_empty() {
                    self.name.clone()
                } else {
                    editor.title.clone()
                },
                extensions: editor.extensions.clone(),
                mime_types: editor.mime_types.clone(),
                mode: parse_slot_mode(&editor.mode),
                entry: editor.entry.clone(),
                icon_url: icon_url.clone(),
                capabilities: editor.capabilities.clone(),
                access: access.clone(),
            })
            .collect()
    }

    pub fn to_catalog_view(
        &self,
        installed: bool,
        enabled: bool,
        status: PluginStatus,
        last_error: Option<String>,
        registry_id: Option<String>,
        present_keys: &[String],
    ) -> PluginCatalogItemView {
        let asset_url = |path: &str| {
            format!(
                "/plugin-assets/{}/{}/{}",
                self.id,
                self.version,
                path.trim_start_matches('/')
            )
        };
        let icon_url = self.icon.as_deref().map(asset_url);
        let screenshots = self
            .screenshots
            .iter()
            .map(|path| asset_url(path))
            .collect();
        let video_url = self.video.as_deref().map(asset_url);
        let readme_url = self.readme.as_deref().map(asset_url);
        let home_url = self
            .contributes
            .slots
            .iter()
            .any(|slot| slot.target == "app.main")
            .then(|| format!("/apps/{}", self.id));
        PluginCatalogItemView {
            id: self.id.clone(),
            name: self.name.clone(),
            version: self.version.clone(),
            description: self.description.clone(),
            category: self.category.clone(),
            runtime: self.runtime_enum(),
            icon_url,
            screenshots,
            video_url,
            readme_url,
            home_url,
            author: self.author.clone(),
            registry_id,
            min_zone: self.network.default_min_zone.clone(),
            depends_on: self.network.depends_on.clone(),
            scopes: self.capabilities.scopes.clone(),
            http_hosts: self.capabilities.http.clone(),
            installed,
            enabled,
            installed_version: installed.then(|| self.version.clone()),
            builtin: self.runtime == "builtin",
            has_update: false,
            status,
            last_error,
            config_fields: self.config_field_views(present_keys),
            slots: self.slot_views(&ResourceAccess::Available),
        }
    }
}

fn parse_field_type(raw: &str) -> PluginConfigFieldType {
    match raw {
        "url" => PluginConfigFieldType::Url,
        "secret" => PluginConfigFieldType::Secret,
        "boolean" => PluginConfigFieldType::Boolean,
        "folder_picker" => PluginConfigFieldType::FolderPicker,
        "select" => PluginConfigFieldType::Select,
        _ => PluginConfigFieldType::Text,
    }
}

fn parse_slot_mode(raw: &str) -> PluginSlotMode {
    match raw {
        "remote-ui" => PluginSlotMode::RemoteUi,
        "canvas" => PluginSlotMode::Canvas,
        "action" => PluginSlotMode::Action,
        "engine" => PluginSlotMode::Engine,
        _ => PluginSlotMode::Declarative,
    }
}
