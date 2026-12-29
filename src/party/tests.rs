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
    assert!(harness.draws_text("P3 WINS"));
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
fn whoever_takes_the_winners_seat_does_not_take_the_winners_dog() {
    let mut harness = in_a_match(&[1, 2]);
    let seat = |harness: &mut GameHarness<SnakeGame>, who| {
        harness.context(|_, ctx| ctx.identities.set_guest(PlayerId(2), who));
        harness.step(FRAME, &[]);
    };
    seat(&mut harness, identity("em", "lemon", r#"{"base":"smoked","body":"chili"}"#));
    rules(&mut harness).winners = Some(vec![2]);
    harness.step(FRAME, &[]);
    let winner = worn(&harness, 2);
    assert_eq!(winner.len(), 2);
    seat(&mut harness, identity("jo", "sky", r#"{"base":"grill"}"#));
    harness.steps(2, FRAME);
    assert_eq!(worn(&harness, 2), winner);
    assert!(harness.draws_text("EM") && !harness.draws_text("JO"));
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
    let mut harness = in_a_match(&[1]);
    let role = |harness: &GameHarness<SnakeGame>, seat: u8| {
        let playing = harness.game().party.playing.as_ref().expect("a match is on");
        format!("{:?}", super::arrival_cue(&SeatIdentities::default(), PlayerId(seat), playing, false))
    };
    assert!(role(&harness, 1).contains("Bratdog"));
    assert!(role(&harness, 4).contains("next match"));
    rules(&mut harness).winners = Some(vec![1]);
    harness.step(FRAME, &[]);
    assert!(role(&harness, 1).contains("You win!"));
    assert!(role(&harness, 4).contains("P2 wins"));
}

fn identity(code: &str, color: &str, look: &str) -> engine_core::players::PlayerIdentity {
    engine_core::players::PlayerIdentity::from_text(code, color, look)
}

/// The textures a dog's body and its worn maps show, those with nothing on them left out.
fn worn(harness: &GameHarness<SnakeGame>, index: usize) -> Vec<u32> {
    let cast = &harness.game().party.playing.as_ref().expect("a match is on").cast;
    let map = |entity| harness.world().get::<Tilemap>(entity).expect("drawn");
    std::iter::once(cast.dogs[index])
        .chain(cast.worn[index])
        .map(map)
        .filter(|map| map.tiles.iter().any(|&tile| tile > 0))
        .map(|map| map.tileset)
        .collect()
}

#[test]
fn guests_run_in_their_own_outfits_on_their_own_colors_and_the_rest_in_plain_coats() {
    let mut harness = lobby(&[1, 2, 3]);
    harness.context(|_, ctx| {
        assert!(ctx.identities.set_guest(PlayerId(2), identity("em", "lemon", r#"{"base":"smoked","body":"chili","head":"pig"}"#)));
    });
    harness.step(FRAME, &[]);
    assert!(harness.draws_text("EM") && harness.draws_text("P2"), "the lobby says who is here");
    harness.tap(KeyCode::Enter);
    harness.step(FRAME, &[]);
    let plain = harness.game().sheets.plain_dogs.each_ref().map(|dog| dog.coat.texture.id);
    assert_eq!(worn(&harness, 1), [plain[1]]);
    assert_eq!(worn(&harness, 3), [plain[1]]);
    let dressed = worn(&harness, 2);
    assert_eq!(dressed.len(), 3, "a coat, a chili bun and pig ears");
    assert_eq!(dressed[0], plain[1]);
    assert!(harness.draws_text("EM"));
    let lemon = harness.game().sheets.player_color(PlayerColor::Lemon);
    let ground = |harness: &GameHarness<SnakeGame>, index: usize| {
        let cast = &harness.game().party.playing.as_ref().expect("a match is on").cast;
        harness.world().get::<Tilemap>(cast.grounds[index]).expect("laid").tileset
    };
    assert_eq!(ground(&harness, 2), lemon);
    let grounds: std::collections::HashSet<u32> = (0..4).map(|index| ground(&harness, index)).collect();
    assert_eq!(grounds.len(), 4, "no two dogs hold ground of one color");

    // Changed on the phone while the match runs.
    harness.context(|_, ctx| {
        ctx.identities.set_guest(PlayerId(2), identity("em", "lemon", r#"{"base":"grill"}"#));
    });
    harness.step(FRAME, &[]);
    assert_eq!(worn(&harness, 2), [plain[0]]);
}

#[test]
fn a_dog_that_is_out_and_a_winner_who_left_keep_their_names() {
    let mut harness = lobby(&[1, 2]);
    harness.context(|_, ctx| {
        ctx.identities.set_guest(PlayerId(1), identity("abe", "sky", ""));
        ctx.identities.set_guest(PlayerId(2), identity("zoe", "pink", ""));
    });
    harness.tap(KeyCode::Enter);
    rules(&mut harness).dogs[1].cells.clear();
    rules(&mut harness).winners = Some(vec![2]);
    harness.step(FRAME, &[]);
    harness.step(FRAME, &[guests(&[])]);
    harness.steps((PARTY_SEAT_GRACE_SECONDS / FRAME) as usize + 5, FRAME);
    assert!(harness.draws_text("ZOE WINS"));
    assert!(harness.draws_text("ABE"), "struck out along the top");
}

/// A party's players wear what they chose, so its pause menu has a row for them too.
#[test]
fn a_pause_offers_the_profile() {
    let mut harness = in_a_match(&[1, 2]);
    harness.tap(KeyCode::Escape);
    harness.tap(KeyCode::ArrowDown);
    harness.tap(KeyCode::Enter);
    assert!(harness.game().wardrobe.as_ref().expect("the outfits load").is_open());
}

/// Whether dog `index` shows a bite going down it.
fn gulping(harness: &GameHarness<SnakeGame>, index: usize) -> bool {
    let game = harness.game();
    let map = game.party.playing.as_ref().expect("a match is on").cast.dogs[index];
    let clips = &game.sheets.plain_dogs[index % 2].coat.clips;
    harness.world().get::<Tilemap>(map).expect("drawn").tiles.iter().any(|&tile| {
        clips.iter().any(|(name, clip)| name.starts_with("gulp_") && clip.frame_indices.iter().any(|&frame| frame + 1 == tile))
    })
}

#[test]
fn a_bite_goes_down_the_dog_that_ate_it_and_goes_with_the_dog() {
    let mut harness = in_a_match(&[1, 2]);
    harness.steps(190, FRAME);
    let head = rules(&mut harness).dogs[1].cells[0];
    let ahead = head + rules(&mut harness).dogs[1].direction.delta();
    rules(&mut harness).snacks = vec![PartySnack { cell: ahead, snack: crate::gameplay::Snack::Pretzel }];
    let mut seen = 0;
    for _ in 0..60 {
        harness.step(FRAME, &[]);
        assert!(!gulping(&harness, 0) && !gulping(&harness, 2), "only the dog that ate");
        seen += usize::from(gulping(&harness, 1));
        if seen == 3 {
            rules(&mut harness).dogs[1].cells.clear();
            rules(&mut harness).dogs[1].gulps.clear();
            harness.step(FRAME, &[]);
            assert!(!gulping(&harness, 1), "out of the match, it takes the bite along");
            return;
        }
    }
    panic!("no bite went down it");
}

#[test]
fn the_winner_swallows_the_bite_it_took_as_the_other_dog_went_out() {
    let mut harness = in_a_match(&[1]);
    let party = rules(&mut harness);
    let ahead = party.dogs[0].cells[0] + party.dogs[0].direction.delta();
    party.snacks = vec![PartySnack { cell: ahead, snack: crate::gameplay::Snack::Pretzel }];
    // The other faces the wall it stands at.
    party.dogs[1].cells = [IVec2::new(0, 3), IVec2::new(1, 3), IVec2::new(2, 3)].into();
    party.dogs[1].direction = Direction::Left;
    while rules(&mut harness).winners.is_none() {
        harness.step(FRAME, &[]);
    }
    assert_eq!(rules(&mut harness).winners, Some(vec![0]));
    let head = rules(&mut harness).dogs[0].cells[0];
    assert_eq!(head, ahead);
    let shown = (0..40).filter(|_| { harness.step(FRAME, &[]); gulping(&harness, 0) }).count();
    assert!(shown > 5, "it goes down on the result screen: {shown}");
    assert_eq!(rules(&mut harness).dogs[0].cells[0], head, "and the dog stands still");
}

#[test]
fn a_badge_floats_over_its_dog_in_a_small_window_too() {
    let mut harness = in_a_match(&[1, 2]);
    // An editor build's kitchen has no camera of its own, so stand one there.
    harness.context(|game, ctx| {
        if game.view.is_none() {
            let camera = ctx.world.spawn().with(Transform2D::default()).with(Camera::default().as_main_camera()).id();
            game.view = Some(camera);
        }
    });
    harness.set_window_size(Vec2::new(400.0, 300.0));
    harness.steps(2, FRAME);
    let head = rules(&mut harness).dogs[1].cells[0];
    let over = BOARD.cell_to_world(head) + Vec2::new(0.0, 24.0);
    let expected = Vec2::new(200.0, 150.0) + Vec2::new(over.x, -over.y) * 0.5;
    let near = harness.ui_commands().iter().any(|command| match command {
        engine_core::test_support::DrawCommand::Text { data, .. } if data.text == "P2" => {
            data.glyph_bounds().is_some_and(|bounds| bounds.center().distance(expected) < 6.0)
        }
        _ => false,
    });
    assert!(near, "no P2 badge near {expected}");
}

#[cfg(feature = "editor")]
type InEditor = GameHarness<editor_integration::EditorGame<SnakeGame>>;

/// The game in the real editor, not yet playing. Each test names its own preferences file.
#[cfg(feature = "editor")]
fn in_the_editor(test: &str) -> InEditor {
    let config = crate::game_config(&format!("{}/assets", env!("CARGO_MANIFEST_DIR")));
    let prefs = std::env::temp_dir().join(format!("insiculous_snake_editor_{test}_test.json"));
    let editor = editor_integration::EditorGame::new(SnakeGame::default()).with_prefs_path(prefs);
    let mut harness = GameHarness::new(editor, config);
    harness.step(FRAME, &[]);
    harness
}

/// Press Play and start a match of four: two at the keyboard, two on phones.
#[cfg(feature = "editor")]
fn play_a_match_of_four(harness: &mut InEditor) {
    harness.tap(KeyCode::F5);
    harness.steps(2, FRAME);
    for _ in 0..title_index(TitleItem::Party) {
        harness.tap(KeyCode::ArrowDown);
    }
    harness.tap(KeyCode::Enter);
    harness.step(FRAME, &[guests(&[2, 3])]);
    harness.tap(KeyCode::ArrowLeft);
    assert_eq!(harness.game().inner().party.seats.count(), 4, "the partner joined");
    harness.tap(KeyCode::Enter);
    assert_eq!(harness.game().inner().state, GameState::Party);
}

#[cfg(feature = "editor")]
#[test]
fn stop_in_the_editor_puts_the_party_away_and_the_next_play_starts_afresh() {
    let mut harness = in_the_editor("stop_party");
    for cycle in 1..=2 {
        play_a_match_of_four(&mut harness);

        let modifiers = [KeyCode::ControlLeft, KeyCode::ShiftLeft];
        harness.step(FRAME, &modifiers.map(InputEvent::KeyPressed));
        harness.tap(KeyCode::KeyP);
        harness.step(FRAME, &modifiers.map(InputEvent::KeyReleased));
        harness.step(FRAME, &[]);
        assert_eq!(harness.game().inner().state, GameState::TitleScreen { selection: 0 }, "cycle {cycle}");
        assert!(harness.game().inner().party.playing.is_none(), "cycle {cycle}: the match is gone");
    }
}

#[cfg(feature = "editor")]
#[test]
fn a_badge_stays_with_its_dog_when_the_editors_camera_pans_and_zooms() {
    use engine_core::test_support::DrawCommand;

    let labels = |harness: &InEditor| -> Vec<Vec2> {
        harness.ui_commands().iter().filter_map(|command| match command {
            DrawCommand::Text { data, .. } if data.text == "P2" => data.glyph_bounds().map(|bounds| bounds.center()),
            _ => None,
        }).collect()
    };
    // The row along the top is drawn first and stays put; the badge over the dog is the last.
    let badge = |harness: &InEditor| *labels(harness).last().expect("P2 has a badge");
    let mut harness = in_the_editor("badge");
    harness.set_window_size(Vec2::new(1600.0, 1000.0));
    play_a_match_of_four(&mut harness);

    // Everyone stands still before the off, so only the editor's camera moves a badge here.
    let pointer = Vec2::new(800.0, 450.0);
    let drag = Vec2::new(60.0, -35.0);
    let before = badge(&harness);
    harness.step(FRAME, &[InputEvent::MouseMoved(pointer.x, pointer.y), InputEvent::MouseButtonPressed(MouseButton::Middle)]);
    let dragged = pointer + drag;
    harness.step(FRAME, &[InputEvent::MouseMoved(dragged.x, dragged.y)]);
    harness.step(FRAME, &[InputEvent::MouseButtonReleased(MouseButton::Middle)]);
    let panned = badge(&harness);
    assert!(panned.distance(before + drag) < 2.0, "the badge went from {before} to {panned}, not by {drag}");

    harness.step(FRAME, &[InputEvent::MouseWheelScrolled(1.0)]);
    // The zoom eases in, and is done long before the off.
    harness.steps(60, FRAME);
    let zoomed = badge(&harness);
    let expected = dragged + (panned - dragged) * 1.1;
    assert!(zoomed.distance(expected) < 2.0, "the badge went from {panned} to {zoomed}, not to {expected}");
}

#[test]
fn guest_corner_arriving_in_one_frame_keeps_the_order_of_the_swipe() {
    let mut harness = in_a_match(&[1]);
    let dog = &mut rules(&mut harness).dogs[1];
    dog.direction = Direction::Down;
    dog.cells = crate::gameplay::starting_body(dog.cells[0], dog.direction, dog.length).into();
    harness.step(FRAME, &[press(1, REMOTE_ACTION_MOVE_RIGHT), press(1, REMOTE_ACTION_MOVE_UP)]);
    let guest = &rules(&mut harness).dogs[1];
    assert_eq!(guest.direction, Direction::Right);
    assert_eq!(guest.turns, [Direction::Up]);
    harness.steps(12, FRAME);
    assert_eq!(rules(&mut harness).dogs[1].direction, Direction::Up);
}

#[test]
fn the_host_can_flick_on_the_party_board() {
    let mut run = in_a_match(&[1]);
    run.use_phone(engine_core::test_support::PhoneScreen::Portrait);
    run.steps(2, FRAME);
    let board = run.on_phone(glam::vec2(400., 250.));
    run.finger(1, TouchPhase::Started, board);
    run.finger(1, TouchPhase::Ended, board - glam::vec2(0., 50.));
    run.steps(12, FRAME);
    assert_eq!(rules(&mut run).dogs[0].direction, Direction::Up);
}
