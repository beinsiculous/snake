//! The shared Settings menu as Bratdog carries it: opened from both menus, its preferences felt
//! in play and kept across a restart, and out of a Party Room guest's reach.

use std::path::PathBuf;

use engine_core::prelude::*;
use engine_core::test_support::{with_settings_saved_in, GameHarness};

use crate::menu::{title_index, TitleItem};
use crate::test_support::{place_dog, title_harness, FRAME};
use crate::types::*;

type Harness = GameHarness<SnakeGame>;

/// Player one's shipped key for `MoveUp`, the first action the Controls tab lists.
const FIRST_ACTION_KEY: KeyCode = KeyCode::KeyW;

fn config() -> GameConfig {
    crate::game_config(&format!("{}/assets", env!("CARGO_MANIFEST_DIR")))
}

/// The game booted with its preferences saved in `directory`: twice over the same one is a restart.
fn booted_in(directory: &std::path::Path) -> Harness {
    let mut harness = GameHarness::new(SnakeGame::default(), with_settings_saved_in(config(), directory));
    harness.step(FRAME, &[]);
    harness
}

/// Two players, so player one's own keys are all that drive player one.
fn start_two_player_match(harness: &mut Harness) {
    harness.context(|game, ctx| {
        game.mode = GameMode::TwoPlayerVersus;
        game.start_game(ctx);
    });
    harness.step(FRAME, &[]);
}

fn in_a_match() -> Harness {
    let mut harness = title_harness();
    start_two_player_match(&mut harness);
    harness
}

/// Whether `key` turns player one's dog up from a rightward trot.
fn first_action_answers(harness: &mut Harness, key: KeyCode) -> bool {
    let middle = |step: i32| glam::IVec2::new(10 - step, 5);
    place_dog(harness, 0, &[middle(0), middle(1), middle(2)], Direction::Right);
    harness.tap(key);
    let dog = &harness.game().snakes[0];
    dog.direction == Direction::Up || dog.input_queue.contains(&Direction::Up)
}

fn highlight(harness: &mut Harness, item: TitleItem) {
    harness.game_mut().state = GameState::TitleScreen { selection: title_index(item) };
}

fn open_from_title(harness: &mut Harness) {
    highlight(harness, TitleItem::Settings);
    harness.tap(KeyCode::Enter);
}

fn open_from_pause(harness: &mut Harness) {
    harness.tap(KeyCode::Escape);
    harness.tap(KeyCode::ArrowDown);
    harness.tap(KeyCode::ArrowDown);
    harness.tap(KeyCode::Enter);
}

/// A directory of this test's own, empty.
fn scratch(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("snake_settings_{name}_{}", std::process::id()));
    std::fs::remove_dir_all(&directory).ok();
    directory
}

#[test]
fn the_title_menu_opens_settings_with_this_games_action_names_and_escape_returns_to_it() {
    let mut harness = title_harness();
    open_from_title(&mut harness);
    assert!(harness.draws_text("SETTINGS"));

    harness.tap(KeyCode::Tab);
    harness.tap(KeyCode::Tab);
    for label in ["Trot Up", "Trot Down", "Trot Left"] {
        assert!(harness.draws_text(label), "the Controls tab names {label}");
    }

    harness.tap(KeyCode::Escape);
    assert!(!harness.draws_text("SETTINGS"));
    assert_eq!(harness.game().state, GameState::TitleScreen { selection: title_index(TitleItem::Settings) });
}

#[test]
fn the_pause_menu_opens_settings_and_the_match_stays_frozen_beneath_it() {
    let mut harness = in_a_match();
    open_from_pause(&mut harness);
    assert!(harness.draws_text("SETTINGS"));
    assert!(!first_action_answers(&mut harness, FIRST_ACTION_KEY), "the match is frozen");

    harness.tap(KeyCode::Escape);
    assert!(harness.draws_text("PAUSED"), "closing Settings returns to the pause menu");
    harness.tap(KeyCode::Escape);
    assert!(first_action_answers(&mut harness, FIRST_ACTION_KEY), "and resuming returns to the match");
}

#[test]
fn a_key_remapped_in_settings_drives_play_and_the_old_key_no_longer_does() {
    let mut harness = in_a_match();
    open_from_pause(&mut harness);
    harness.rebind_in_settings("Trot Up", KeyCode::KeyI);
    harness.tap(KeyCode::Escape);
    harness.tap(KeyCode::Escape);

    assert!(!first_action_answers(&mut harness, FIRST_ACTION_KEY));
    assert!(first_action_answers(&mut harness, KeyCode::KeyI));
}

#[test]
fn preferences_and_a_remapped_key_survive_a_restart_and_apply_before_play() {
    let directory = scratch("restart");
    {
        let mut harness = booted_in(&directory);
        open_from_title(&mut harness);
        // The first Audio row is the per-game override switch, the second the master volume.
        harness.tap(KeyCode::ArrowDown);
        harness.tap(KeyCode::ArrowLeft);
        harness.rebind_in_settings("Trot Up", KeyCode::KeyI);
        harness.context(|_, ctx| {
            ctx.settings.set_muted(true);
            ctx.settings.set_bloom_enabled(false);
            ctx.settings.set_screen_shake(ScreenShakeLevel::Off);
        });
        harness.step(FRAME, &[]);
    }

    let mut restarted = booted_in(&directory);
    assert!((restarted.audio().master_volume() - 0.95).abs() < 1e-3, "the saved volume reached the mixer");
    restarted.context(|_, ctx| {
        let effective = ctx.settings.effective();
        assert!(effective.muted && !effective.bloom_enabled);
        assert_eq!(ctx.settings.screen_shake_multiplier(), 0.0);
    });
    start_two_player_match(&mut restarted);
    assert!(first_action_answers(&mut restarted, KeyCode::KeyI), "the saved key still drives play");
    std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn a_party_room_guest_can_open_settings_from_neither_menu() {
    let mut harness = title_harness();
    highlight(&mut harness, TitleItem::Settings);
    harness.tap_remote(PlayerId::P2, REMOTE_ACTION_1);
    assert!(!harness.draws_text("SETTINGS"));
    harness.game_mut().state = GameState::TitleScreen { selection: 0 };
    harness.tap_remote(PlayerId::P2, REMOTE_ACTION_1);
    assert!(!matches!(harness.game().state, GameState::TitleScreen { .. }), "the guest's press does arrive");

    start_two_player_match(&mut harness);
    harness.tap_remote(PlayerId::P2, REMOTE_ACTION_MENU);
    assert!(!harness.draws_text("PAUSED"), "a guest cannot pause the host");
}

#[test]
fn a_party_room_guest_cannot_steer_settings_the_host_has_open() {
    let mut harness = in_a_match();
    open_from_pause(&mut harness);
    harness.tap(KeyCode::ArrowDown);
    let preferences = |harness: &mut Harness| {
        harness.context(|_, ctx| {
            (ctx.settings.effective(), ctx.players.action_summary(PlayerId::P1, GameAction::MoveUp))
        })
    };
    let before = preferences(&mut harness);

    for buttons in [
        REMOTE_ACTION_MOVE_LEFT,
        REMOTE_ACTION_MOVE_DOWN,
        REMOTE_ACTION_1,
        REMOTE_ACTION_CANCEL,
        REMOTE_ACTION_KNOWN_MASK,
    ] {
        harness.tap_remote(PlayerId::P2, buttons);
    }
    assert!(harness.draws_text("SETTINGS"), "still open");
    assert_eq!(preferences(&mut harness), before);
}

#[test]
fn the_play_again_prompt_names_the_key_as_now_bound() {
    let mut harness = title_harness();
    open_from_title(&mut harness);
    harness.rebind_in_settings("Play Again", KeyCode::KeyI);
    harness.tap(KeyCode::Escape);
    harness.game_mut().state = GameState::GameOver { result: GameResult::Draw };
    harness.step(FRAME, &[]);
    assert!(harness.draws_text("I or ENTER to play again"));
}

#[test]
fn f1_pressed_inside_settings_leaves_the_collider_overlay_alone() {
    let mut harness = in_a_match();
    let before = harness.game().debug_colliders;
    open_from_pause(&mut harness);
    harness.tap(KeyCode::F1);
    assert_eq!(harness.game().debug_colliders, before);
}

fn start_one_player_match(harness: &mut Harness) {
    harness.context(|game, ctx| {
        game.mode = GameMode::SinglePlayer;
        game.start_game(ctx);
    });
    harness.step(FRAME, &[]);
}

#[test]
fn a_key_swapped_onto_player_two_is_dead_for_a_lone_player_and_kept_for_two() {
    let mut harness = title_harness();
    start_one_player_match(&mut harness);
    open_from_pause(&mut harness);
    harness.rebind_in_settings("Trot Up", KeyCode::ArrowUp);
    harness.tap(KeyCode::Escape);
    harness.tap(KeyCode::Escape);

    assert!(first_action_answers(&mut harness, KeyCode::ArrowUp));
    assert!(!(first_action_answers(&mut harness, FIRST_ACTION_KEY)), "the old key is gone");
    harness.context(|_, ctx| {
        assert!(ctx.players.prompt_label(PlayerId::P2, GameAction::MoveUp) == "W", "player two has it");
    });
}

/// Ends the running match with player one's Up key swapped onto player two's fire.
fn end_with_fire_swapped(harness: &mut Harness) {
    harness.context(|game, ctx| {
        ctx.players
            .rebind_with_swap(PlayerId::P1, GameAction::MoveUp, PlayerSource::Keyboard(KeyCode::Enter))
            .expect("the swap is taken");
        game.state = GameState::GameOver { result: GameResult::Solo(DeathCause::Wall) };
    });
    harness.step(FRAME, &[]);
}

#[test]
fn a_swapped_out_key_restarts_a_match_for_two_and_not_for_one() {
    let mut harness = title_harness();
    start_one_player_match(&mut harness);
    end_with_fire_swapped(&mut harness);
    assert!(harness.draws_text("SPACE or A to play again"), "the pad's A, and not the W key");
    harness.tap(KeyCode::KeyW);
    assert!(matches!(harness.game().state, GameState::GameOver { .. }));
    harness.tap(KeyCode::Space);
    assert!(!matches!(harness.game().state, GameState::GameOver { .. }));

    start_two_player_match(&mut harness);
    end_with_fire_swapped(&mut harness);
    assert!(harness.draws_text("SPACE or W to play again"));
    harness.tap(KeyCode::KeyW);
    assert!(!matches!(harness.game().state, GameState::GameOver { .. }));
}
