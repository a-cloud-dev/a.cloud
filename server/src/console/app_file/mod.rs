mod commands;
mod door;
mod file;
mod shown;

use laravel::console::Commands;

const NAMES: [&str; 5] = ["plan", "apply", "export", "adopt", "settings"];

pub(super) fn register(commands: &mut Commands) {
    commands
        .add::<commands::Plan>()
        .add::<commands::Apply>()
        .add::<commands::Export>()
        .add::<commands::Adopt>()
        .add::<commands::Settings>();
}

pub(super) fn is_named(command: &str) -> bool {
    NAMES.contains(&command)
}
