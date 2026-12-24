use insiculous_snake::{native_config, SnakeGame};

fn main() {
    let config = native_config(&engine_core::game_places!());

    // With `--features editor` the game runs inside the scene editor
    // (hierarchy, inspector, gizmos, play/pause/stop, collider overlay);
    // without it the game runs bare. Same game code either way.
    #[cfg(feature = "editor")]
    editor_integration::run_game_with_editor(SnakeGame::default(), config).unwrap();
    #[cfg(not(feature = "editor"))]
    engine_core::prelude::run_game(SnakeGame::default(), config).unwrap();
}
