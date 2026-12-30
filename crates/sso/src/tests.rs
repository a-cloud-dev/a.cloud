mod discovery;
mod tokens;
mod tokens_real;

fn now() -> u64 {
    u64::try_from(acloud_base::secret::unix_now()).expect("a time after 1970")
}

pub(crate) fn provider() -> acloud_people::identity::Provider {
    acloud_people::identity::Provider {
        id: 7,
        slug: "main".to_owned(),
        label: "Company".to_owned(),
        issuer: "https://idp.example.test".to_owned(),
        client_id: "acloud".to_owned(),
        client_secret_sealed: None,
        scopes: "openid".to_owned(),
        is_enabled: true,
        auto_create: true,
        link_by_verified_email: false,
        allowed_domains: Vec::new(),
        allowed_groups: Vec::new(),
        claim_username: "preferred_username".to_owned(),
        claim_display_name: "name".to_owned(),
        claim_email: "email".to_owned(),
        claim_quota: None,
        claim_groups: None,
        claim_admin: None,
        claim_title: Some("job".to_owned()),
        claim_department: None,
        admin_values: Vec::new(),
        sync_groups: false,
        provider_handles_second_factor: false,
        created_at: 0,
    }
}
