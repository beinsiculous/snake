//! The whole game with fingers alone, through the engine's real frame.

use engine_core::prelude::*;
use engine_core::test_support::{row_centre, GameHarness, PhoneScreen, TouchMatch};

use crate::menu::mode_select_panel;
use crate::test_support::{title_harness, FRAME};
use crate::types::*;

#[test]
fn the_touch_title_explains_versus_and_opens_players() {
    use crate::menu::{title_index, TitleItem};

    for screen in [PhoneScreen::Portrait, PhoneScreen::Landscape] {
        let mut harness = title_harness();
        harness.use_phone(screen);
        harness.steps(3, FRAME);
        assert!(harness.draws_text("Versus (2nd on pad or keys)"));
        let players = harness.context(|game, ctx| {
            let panel = title_layout(
                "",
                ctx.window_size,
                game.title_art.as_ref(),
                &crate::constants::TITLE_MENU,
                ctx.touch.menu_scale(),
            )
            .panel;
            let bounds = panel.panel_rect();
            assert!(bounds.left() >= 0. && bounds.right() <= ctx.window_size.x);
            assert!(bounds.top() >= 0. && bounds.bottom() <= ctx.window_size.y);
            row_centre(&panel, usize::from(title_index(TitleItem::Players)))
        });
        harness.tap_window(players);
        harness.steps(3, FRAME);
        assert!(harness.game().wardrobe.as_ref().unwrap().is_open());
    }
}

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

#[test]
fn portrait_phone_score_and_length_stay_at_least_twelve_css_px_in_the_top_bar() {
    use engine_core::players::{Outfit, Roster, Seat};
    use engine_core::test_support::DrawCommand;

    for mode in [GameMode::SinglePlayer, GameMode::TwoPlayerVersus] {
        let mut run = crate::test_support::harness(mode, ChaosMode::Normal);
        let mut roster = Roster::default();
        let mut draft = roster.players().clone();
        let pip = draft.create("Pip", Outfit::new("smoked", Some("spikes"))).unwrap();
        let rue = draft.create("Rue", Outfit::new("grill", Some("bow"))).unwrap();
        draft.select(Seat::One, Some(pip)).unwrap();
        draft.select(Seat::Two, Some(rue)).unwrap();
        roster.apply(&draft).unwrap();
        run.context(|game, ctx| {
            game.wardrobe = Some(crate::wardrobe::load_coats(ctx, &game.sheets.dogs[0].coat, roster));
        });
        run.use_phone(PhoneScreen::Portrait);
        run.steps(2, FRAME);
        let (scale, view) = run.context(|_, ctx| (ctx.touch.menu_scale(), ctx.game_ui_bounds()));
        let needle = match mode {
            GameMode::SinglePlayer => "SCORE ",
            GameMode::TwoPlayerVersus | GameMode::Party => "P1  ",
        };
        let label = run
            .ui_commands()
            .iter()
            .find_map(|command| match command {
                DrawCommand::Text { data, .. } if data.text.starts_with(needle) => Some(data),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing {needle} in {mode:?}"));
        assert!(
            label.height / scale >= 12.0,
            "{mode:?} score is {} CSS px",
            label.height / scale
        );
        let bounds = label.glyph_bounds().expect("HUD glyphs");
        assert!(bounds.left() >= view.left() && bounds.right() <= view.right());
        assert!(bounds.bottom() <= view.top() + 44.0, "stays inside the top HUD band");
        let p1_label = run.game().wardrobe.as_ref().unwrap().label(0).expect("P1 label");
        assert!(run.draws_text(&p1_label), "{mode:?} keeps P1 local name on portrait phone");
        if mode == GameMode::TwoPlayerVersus {
            let p2_label = run.game().wardrobe.as_ref().unwrap().label(1).expect("P2 label");
            assert!(run.draws_text(&p2_label), "versus keeps P2 local name on portrait phone");
        }
    }
}

#[test]
fn a_fast_corner_keeps_the_order_of_two_touch_directions_in_one_frame() {
    let mut run = crate::test_support::harness(GameMode::SinglePlayer, ChaosMode::Normal);
    run.use_phone(PhoneScreen::Portrait);
    run.context(|_, ctx| ctx.settings.set_custom_value(crate::menu::STEERING, GameSettingValue::Text("dpads".into())));
    run.steps(3, FRAME);
    assert_eq!(run.touch_style(), Some(TouchStyle::Dpads));
    let board = run.on_phone(glam::vec2(400., 250.));
    run.finger(2, TouchPhase::Started, board);
    run.finger(2, TouchPhase::Ended, board - glam::vec2(0., 60.));
    run.step(FRAME, &[]);
    assert!(run.game().snakes[0].input_queue.is_empty());
    run.game_mut().snakes[0].direction = Direction::Down;
    let right = run.control_for(GameAction::MoveRight);
    let up = run.control_for(GameAction::MoveUp);
    run.finger(1, TouchPhase::Started, right);
    run.finger(1, TouchPhase::Moved, up);
    run.step(FRAME, &[]);
    assert_eq!(run.game().snakes[0].input_queue, [Direction::Right, Direction::Up]);
}

#[test]
fn a_phone_in_seat_two_can_turn_around_in_solo_and_versus() {
    use engine_core::test_support::InputEvent;
    for (mode, dog) in [(GameMode::SinglePlayer, 0), (GameMode::TwoPlayerVersus, 1)] {
        let mut run = crate::test_support::harness(mode, ChaosMode::Normal);
        run.game_mut().snakes[dog].direction = Direction::Right;
        let turn = |action_mask| InputEvent::RemotePlayerUpdated {
            player: PlayerId::P2, action_mask, move_x: 0.0, move_y: 0.0,
        };
        run.step(FRAME, &[
            turn(REMOTE_ACTION_MOVE_RIGHT), turn(REMOTE_ACTION_MOVE_UP), turn(REMOTE_ACTION_MOVE_LEFT),
        ]);
        assert_eq!(run.game().snakes[dog].input_queue, [Direction::Up, Direction::Left]);
    }
}

#[test]
fn a_gamepad_diagonal_still_takes_the_vertical_turn_first() {
    use engine_core::test_support::InputEvent;
    let mut run = crate::test_support::harness(GameMode::SinglePlayer, ChaosMode::Normal);
    run.game_mut().snakes[0].direction = Direction::Left;
    run.step(FRAME, &[
        InputEvent::GamepadButtonPressed(0, GamepadButton::DPadRight),
        InputEvent::GamepadButtonPressed(0, GamepadButton::DPadUp),
    ]);
    assert_eq!(run.game().snakes[0].input_queue, [Direction::Up, Direction::Right]);
}

#[test]
fn a_released_pad_turn_precedes_the_next_turn_even_in_one_frame() {
    use engine_core::test_support::InputEvent;
    let mut run = crate::test_support::harness(GameMode::SinglePlayer, ChaosMode::Normal);
    run.game_mut().snakes[0].direction = Direction::Down;
    run.step(FRAME, &[
        InputEvent::GamepadButtonPressed(0, GamepadButton::DPadRight),
        InputEvent::GamepadButtonReleased(0, GamepadButton::DPadRight),
        InputEvent::GamepadButtonPressed(0, GamepadButton::DPadUp),
    ]);
    assert_eq!(run.game().snakes[0].input_queue, [Direction::Right, Direction::Up]);
}

#[test]
fn a_stick_reversing_into_a_diagonal_keeps_vertical_priority_in_either_order() {
    use engine_core::test_support::InputEvent::{GamepadAxisUpdated, GamepadButtonPressed};
    for horizontal_first in [true, false] {
        let mut run = crate::test_support::harness(GameMode::SinglePlayer, ChaosMode::Normal);
        run.game_mut().snakes[0].direction = Direction::Left;
        run.step(FRAME, &[GamepadAxisUpdated(0, GamepadAxis::LeftStickX, -1.)]);
        let right = GamepadAxisUpdated(0, GamepadAxis::LeftStickX, 1.);
        let up = GamepadAxisUpdated(0, GamepadAxis::LeftStickY, 1.);
        let (first, second) = if horizontal_first { (right, up) } else { (up, right) };
        run.step(FRAME, &[first, GamepadButtonPressed(0, GamepadButton::A), second]);
        assert_eq!(run.game().snakes[0].input_queue, [Direction::Up, Direction::Right]);
    }
}

#[test]
fn a_board_swipe_can_corner_while_another_thumb_rests() {
    for mode in [GameMode::SinglePlayer, GameMode::TwoPlayerVersus] {
        for chaos in ChaosMode::ALL {
            let mut run = crate::test_support::harness(mode, chaos);
            run.use_phone(PhoneScreen::Portrait);
            run.steps(2, FRAME);
            assert_eq!(run.touch_style(), Some(TouchStyle::Swipes));
            let board = run.on_phone(glam::vec2(400., 250.));
            let up = board - glam::vec2(0., 50.);
            run.game_mut().snakes[0].direction = Direction::Right;
            run.finger(1, TouchPhase::Started, board + glam::vec2(50., 0.));
            run.finger(2, TouchPhase::Started, board);
            run.finger(2, TouchPhase::Moved, up);
            run.finger(1, TouchPhase::Moved, board);
            run.finger(2, TouchPhase::Ended, up - glam::vec2(50., 0.));
            run.step(FRAME, &[]);
            assert_eq!(run.game().snakes[0].input_queue, [Direction::Up, Direction::Left]);
            assert_eq!(run.input().touches().controls().action_mask(), 0);
        }
    }
}

#[test]
fn a_cancel_never_flicks_and_releases_a_held_swipe() {
    let mut run = crate::test_support::harness(GameMode::SinglePlayer, ChaosMode::Normal);
    run.use_phone(PhoneScreen::Landscape);
    run.steps(2, FRAME);
    let board = run.on_phone(glam::vec2(400., 250.));
    let up = board - glam::vec2(0., 50.);
    run.finger(1, TouchPhase::Started, board);
    run.finger(1, TouchPhase::Cancelled, up);
    run.step(FRAME, &[]);
    assert!(run.game().snakes[0].input_queue.is_empty());
    run.finger(2, TouchPhase::Started, board);
    run.finger(2, TouchPhase::Moved, up);
    run.step(FRAME, &[]);
    assert_eq!(run.input().touches().controls().action_mask(), REMOTE_ACTION_MOVE_UP);
    run.finger(2, TouchPhase::Cancelled, board);
    run.step(FRAME, &[]);
    assert_eq!(run.input().touches().controls().action_mask(), 0);
}

#[test]
fn pausing_retires_the_swipe_before_the_same_finger_can_turn_again() {
    let mut run = crate::test_support::harness(GameMode::SinglePlayer, ChaosMode::Normal);
    run.use_phone(PhoneScreen::Portrait);
    run.steps(2, FRAME);
    let board = run.on_phone(glam::vec2(400., 250.));
    let up = board - glam::vec2(0., 50.);
    run.finger(2, TouchPhase::Started, board);
    run.finger(2, TouchPhase::Moved, up);
    run.step(FRAME, &[]);
    assert_eq!(run.input().touches().controls().action_mask(), REMOTE_ACTION_MOVE_UP);
    run.tap_control(GameAction::Menu);
    assert!(run.game().pause.is_active());
    assert_eq!(run.input().touches().controls().action_mask(), 0);
    run.tap_control(GameAction::Menu);
    assert!(!run.game().pause.is_active());
    run.finger(2, TouchPhase::Moved, up - glam::vec2(50., 0.));
    run.step(FRAME, &[]);
    assert_eq!(run.input().touches().controls().action_mask(), 0);
    run.finger(2, TouchPhase::Ended, up - glam::vec2(50., 0.));
    run.step(FRAME, &[]);
    assert!(!run.game().snakes[0].input_queue.contains(&Direction::Left));
}
