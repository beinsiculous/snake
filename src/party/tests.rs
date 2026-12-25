//! The party through the engine's real frame: the room, leaving, arriving, and the way in and out.

use engine_core::prelude::*;
use engine_core::test_support::{GameHarness, InputEvent};
use glam::IVec2;

use super::rules::*;
use crate::menu::{title_index, TitleItem};
use crate::test_support::{title_harness, FRAME};
use crate::types::*;

fn guests(seats: &[u8]) -> InputEvent {
    InputEvent::RemoteSeatsChanged { seat_mask: seats.iter().map(|seat| 1 << seat).sum() }
}

fn press(seat: u8, action_mask: u32) -> InputEvent {
    InputEvent::RemotePlayerUpdated { player: PlayerId(seat), action_mask, move_x: 0.0, move_y: 0.0 }
}

fn lobby(seats: &[u8]) -> GameHarness<SnakeGame> {
    let mut harness = title_harness();
    harness.game_mut().state = GameState::TitleScreen { selection: title_index(TitleItem::Party) };
    harness.tap(KeyCode::Enter);
    assert!(matches!(harness.game().state, GameState::ModeSelect { .. }));
    harness.step(FRAME, &[guests(seats)]);
    harness
}

/// A match whose dogs are off.
fn in_a_match(seats: &[u8]) -> GameHarness<SnakeGame> {
    let mut harness = lobby(seats);
    harness.tap(KeyCode::Enter);
    assert_eq!(harness.game().state, GameState::Party);
    while rules(&mut harness).ready_in().is_some() {
        harness.step(FRAME, &[]);
    }
    harness
}

fn rules(harness: &mut GameHarness<SnakeGame>) -> &mut Party {
    &mut harness.game_mut().party.playing.as_mut().expect("a match is on").rules
}

#[test]
fn every_seat_of_a_full_room_turns_its_own_dog_and_no_other() {
    let everyone = [1, 2, 3, 4, 5, 6, 7];
    for seat in 0..8_u8 {
        let mut harness = in_a_match(&everyone);
        assert_eq!(rules(&mut harness).dogs.len(), 8);
        let event = if seat == 0 { InputEvent::KeyPressed(KeyCode::KeyW) } else { press(seat, REMOTE_ACTION_MOVE_UP) };
        harness.step(FRAME, &[event]);
        harness.steps(12, FRAME);
        for dog in &rules(&mut harness).dogs {
            assert_eq!(dog.direction == Direction::Up, dog.seat == seat as usize, "seat {seat} turned dog {}", dog.seat);
        }
    }
}

#[test]
fn the_lobby_waits_for_a_second_dog_and_for_the_hosts_own_press() {
    let mut harness = lobby(&[]);
    harness.tap(KeyCode::Enter);
    assert!(matches!(harness.game().state, GameState::ModeSelect { .. }), "nobody to run against");
    assert!(harness.draws_text("It takes two dogs to start."));

    harness.step(FRAME, &[guests(&[4])]);
    harness.tap_remote(PlayerId(4), REMOTE_ACTION_1);
    assert!(matches!(harness.game().state, GameState::ModeSelect { .. }), "a guest does not start it");
    harness.tap(KeyCode::Enter);
    let seats: Vec<usize> = rules(&mut harness).dogs.iter().map(|dog| dog.seat).collect();
    assert_eq!(seats, [0, 4], "empty seats in between have no dogs");
}

#[test]
fn a_second_player_at_the_keyboard_joins_and_runs() {
    let mut harness = lobby(&[]);
    harness.tap(KeyCode::ArrowLeft);
    harness.tap(KeyCode::Enter);
    assert_eq!(rules(&mut harness).dogs.len(), 2);
}

#[test]
fn a_leaver_goes_out_after_the_grace_and_an_arrival_waits() {
    let mut harness = in_a_match(&[1, 2]);
    // Held to a corner of the floor's middle, so nobody meets a wall while the grace runs.
    let circle = |harness: &mut GameHarness<SnakeGame>| {
        for (index, dog) in rules(harness).dogs.iter_mut().enumerate().filter(|(_, dog)| dog.is_running()) {
            let row = 4 + 5 * index as i32;
            dog.cells = [(12, row), (11, row), (10, row)].map(|(x, y)| IVec2::new(x, y)).into();
            dog.direction = Direction::Right;
        }
    };
    harness.step(FRAME, &[InputEvent::RemotePlayerCleared(PlayerId(1)), guests(&[2, 5])]);
    for _ in 0..(PARTY_SEAT_GRACE_SECONDS / FRAME) as usize - 5 {
        circle(&mut harness);
        harness.step(FRAME, &[]);
    }
    assert!(rules(&mut harness).dogs[1].is_running(), "a blink is not leaving");
    for _ in 0..10 {
        circle(&mut harness);
        harness.step(FRAME, &[]);
    }
    let party = rules(&mut harness);
    assert!(!party.dogs[1].is_running());
    assert_eq!(party.dogs.len(), 3, "the arrival has no dog yet");
    assert_eq!(party.winners, None);
}

#[test]
fn a_seat_that_empties_and_fills_in_a_pause_still_lost_its_dog() {
    let mut harness = in_a_match(&[1, 2]);
    harness.tap(KeyCode::Escape);
    harness.step(FRAME, &[guests(&[1])]);
    harness.steps((PARTY_SEAT_GRACE_SECONDS / FRAME) as usize + 5, FRAME);
    harness.step(FRAME, &[guests(&[1, 2])]);
    assert!(rules(&mut harness).dogs[2].is_running(), "nobody is judged in a pause");
    harness.tap(KeyCode::Escape);
    harness.steps(2, FRAME);
    let running: Vec<usize> = rules(&mut harness).dogs.iter().filter(|dog| dog.is_running()).map(|dog| dog.seat).collect();
    assert_eq!(running, [0, 1]);
}

#[test]
fn a_result_names_the_winner_and_the_next_match_takes_whoever_is_here() {
    let mut harness = in_a_match(&[1, 2]);
    rules(&mut harness).winners = Some(vec![2]);
    harness.step(FRAME, &[guests(&[1, 2, 6])]);
    harness.steps(70, FRAME);
    assert!(harness.draws_text("PLAYER 3 WINS"));
    harness.tap_remote(PlayerId(1), REMOTE_ACTION_1);
    assert!(rules(&mut harness).winners.is_some(), "a guest does not restart it");
    harness.tap(KeyCode::Enter);
    let seats: Vec<usize> = rules(&mut harness).dogs.iter().map(|dog| dog.seat).collect();
    assert_eq!(seats, [0, 1, 2, 6]);

    rules(&mut harness).winners = Some(vec![]);
    harness.steps(70, FRAME);
    assert!(harness.draws_text("DRAW"));
    harness.step(FRAME, &[guests(&[])]);
    harness.steps((PARTY_SEAT_GRACE_SECONDS / FRAME) as usize + 2, FRAME);
    harness.tap(KeyCode::Enter);
    assert!(matches!(harness.game().state, GameState::ModeSelect { .. }), "alone again, the host is back in the lobby");
}

#[test]
fn leaving_the_party_leaves_nothing_of_it_behind_and_saves_nothing() {
    let mut harness = lobby(&[1, 2]);
    let before = harness.world().entities().len();
    harness.tap(KeyCode::Enter);
    assert!(harness.world().entities().len() > before);
    rules(&mut harness).winners = Some(vec![0]);
    harness.steps(70, FRAME);
    let unlocked = harness.context(|_, ctx| ctx.achievements.unlocked_count());
    assert_eq!(unlocked, 0);
    harness.tap(KeyCode::Escape);
    assert_eq!(harness.game().state, GameState::TitleScreen { selection: 0 });
    assert_eq!(harness.world().entities().len(), before);
}

#[test]
fn an_arriving_phone_is_told_its_dog_its_wait_or_the_result() {
    let mut party = Party::new(&[0, 1], ChaosMode::Normal, 0);
    let role = |party: &Party, seat: u8| format!("{:?}", super::arrival_cue(PlayerId(seat), party, false));
    assert!(role(&party, 1).contains("Bratdog"));
    assert!(role(&party, 4).contains("next match"));
    party.winners = Some(vec![1]);
    assert!(role(&party, 1).contains("You win!"));
    assert!(role(&party, 4).contains("Player 2 wins"));
}
