mod app;
mod game;
mod lobby;

fn main() -> anyhow::Result<()> {
    app::run()
}
