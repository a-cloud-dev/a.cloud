use self::acloud::platform::sql;
use exports::vendor::jot::keeper::Guest;

wit_bindgen::generate!({
    path: [
        "../../../../crates/platform/wit",
        "wit-jot",
    ],
    world: "vendor:jot/store@1.0.0",
    generate_all,
});

struct Keeper;

impl Guest for Keeper {
    fn jot(title: String) -> String {
        let title = [sql::Value::Text(title)];
        match sql::execute(include_str!("../sql/add.sql"), &title) {
            Ok(_) => "written".to_owned(),
            Err(error) => format!("refused: {error:?}"),
        }
    }

    fn titles() -> String {
        let Ok(rows) = sql::query(include_str!("../sql/list.sql"), &[]) else {
            return "unreadable".to_owned();
        };
        let titles: Vec<&str> = rows
            .rows
            .iter()
            .filter_map(|row| match row.first() {
                Some(sql::Value::Text(title)) => Some(title.as_str()),
                _ => None,
            })
            .collect();
        format!("titles:{}", titles.join(","))
    }
}

export!(Keeper);
