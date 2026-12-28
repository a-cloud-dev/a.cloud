use super::Home;

pub(crate) const THEME_OF_THE_DEVICE: &str = "system";
const THEMES: [&str; 3] = [THEME_OF_THE_DEVICE, "light", "dark"];

impl Home {
    pub async fn set_theme(&self, user_id: i64, theme: &str) -> crate::Result<()> {
        if !THEMES.contains(&theme) {
            return Err(crate::Error::invalid("theme", "unknown theme"));
        }
        sqlx::query(
            "INSERT INTO user_preferences (user_id, key, value) VALUES ($1, 'theme', $2)
             ON CONFLICT (user_id, key) DO UPDATE SET value = EXCLUDED.value",
        )
        .bind(user_id)
        .bind(theme)
        .execute(&self.db)
        .await?;

        Ok(())
    }
}
