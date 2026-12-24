//! The whole game with fingers alone, through the engine's real frame.

use engine_core::prelude::*;
use engine_core::test_support::{row_centre, GameHarness, TouchMatch};

use crate::menu::mode_select_panel;
use crate::test_support::title_harness;
use crate::types::*;

#[test]
fn a_match_starts_steers_pauses_resumes_and_restarts_by_touch_alone() {
    let walk = TouchMatch::<SnakeGame> {
        rows: vec![
            |game, ctx| row_centre(&title_layout("", ctx.window_size, game.title_art.as_ref(), &crate::constants::TITLE_MENU, ctx.touch.menu_scale()).panel, 0),
            |_, ctx| row_centre(&mode_select_panel("", ctx.window_size, ctx.touch.menu_scale()), 0),
        ],
        in_a_match: |game| game.state == GameState::Playing,
        pause: |game| &game.pause,
        mark: |game| game.snakes[0].score = 777,
        is_marked: |game| game.snakes[0].score == 777,
        steers: (GameAction::MoveUp, |harness| harness.game().snakes[0].cells[0].y as f32),
    };
    GameHarness::play_a_match_by_touch(title_harness, &walk);
}
