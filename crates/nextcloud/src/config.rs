use laravel::config::Section;

#[derive(Clone, Debug, Section)]
pub struct NextcloudConfig {
    #[env("PRODUCT_NAME", default = "a.cloud")]
    pub product_name: String,
}
