//! A real snack, a buffered turn, and a head-on collision around two pause edits.
use super::*;
use engine_core::{
    players::{Outfit, Roster, Seat},
    test_support::{zap_and_boo, SavedPlayers},
};
use KeyCode::*;

type Run = GameHarness<SnakeGame>;

fn dog_map(run: &Run, index: usize) -> &Tilemap {
    run.world()
        .get::<Tilemap>(run.game().snakes[index].map)
        .unwrap()
}

/// The sheets drawn for a dog, its coat first. Each map over the body has to be on the body's tiles.
fn sheets(run: &Run, index: usize) -> Vec<u32> {
    let body = dog_map(run, index);
    let mut drawn = vec![body.tileset];
    let mut depth = body.depth;
    for map in run.game().snakes[index].worn_maps {
        let map = run.world().get::<Tilemap>(map).unwrap();
        assert!(map.depth > depth, "each piece lies over the last");
        depth = map.depth;
        if map.tiles.iter().any(|&tile| tile > 0) {
            assert_eq!(map.tiles, body.tiles);
            drawn.push(map.tileset);
        }
    }
    drawn
}

/// From a match, pause and pick from a player's Profile screen.
fn change(run: &mut Run, index: usize, picks: &[[&str; 2]]) {
    for key in [Escape, ArrowDown, Enter] {
        run.tap(key);
    }
    assert!(run.game().wardrobe.as_ref().unwrap().is_open());
    let seat = (run.game().mode == GameMode::TwoPlayerVersus).then_some([Seat::One, Seat::Two][index]);
    run.dress_on_player_screen(seat, picks);
    assert!(run.game().pause.is_active());
    assert!(!run.game().wardrobe.as_ref().unwrap().is_open());
}

fn with_players(run: &mut Run, roster: Roster) {
    run.context(|game, ctx| game.wardrobe = Some(crate::wardrobe::load_coats(ctx, &game.sheets.dogs[0].coat, roster)));
}

#[test]
fn a_costume_preserves_the_tiles_and_turn_buffer_and_the_next_snack_grows_the_same_dog() {
    let mut run = harness(GameMode::SinglePlayer, ChaosMode::Normal);
    place_dog(
        &mut run,
        0,
        &[cell(12, 8), cell(11, 8), cell(11, 7)],
        Direction::Right,
    );
    lay_snack(&mut run, cell(12, 9), Snack::BaconBone);
    run.tap(KeyW);
    let state = |run: &Run| {
        let dog = &run.game().snakes[0];
        (
            run.game().play_time,
            run.game().tick_timer,
            dog.cells.clone(),
            dog.input_queue.clone(),
            dog.score,
            dog.foods_eaten,
            dog.since_last_eat,
            dog.map,
            dog_map(run, 0).tiles.clone(),
            run.game().foods[0].entity,
        )
    };
    let before = state(&run);
    assert_eq!(before.3.front(), Some(&Direction::Up));
    let bare = sheets(&run, 0);
    change(&mut run, 0, &[["Costume", "Chili dog"]]);
    assert_eq!(state(&run), before);
    let tied = sheets(&run, 0);
    assert_ne!(tied, bare);
    run.tap(Escape);
    step_one_tick(&mut run);
    let dog = &run.game().snakes[0];
    assert_eq!(dog.cells.len(), 4);
    assert_eq!(dog.cells.front(), Some(&cell(12, 9)));
    assert_eq!(dog.foods_eaten, 1);
    assert_eq!(dog.score, 10);
    assert_eq!(sheets(&run, 0), tied);
    change(&mut run, 0, &[["Costume", "None"]]);
    assert_eq!(sheets(&run, 0), bare);
}

#[test]
fn both_coats_follow_their_own_hurt_clock_and_survive_a_fresh_round() {
    let mut run = harness(GameMode::TwoPlayerVersus, ChaosMode::Normal);
    run.step(FRAME, &[]);
    let bare = sheets(&run, 0);
    let spots = sheets(&run, 1);
    assert_ne!(bare, spots);
    change(&mut run, 0, &[["Costume", "Chili dog"]]);
    assert_eq!(sheets(&run, 1), spots);
    run.tap(Escape);
    change(&mut run, 1, &[["Costume", "Corn dog"]]);
    let dressed = [0, 1].map(|index| sheets(&run, index));
    assert_ne!(dressed[0], dressed[1]);
    assert!(!dressed.contains(&bare) && !dressed.contains(&spots));
    run.tap(Escape);
    place_dog(
        &mut run,
        0,
        &[cell(10, 7), cell(9, 7), cell(8, 7)],
        Direction::Right,
    );
    place_dog(
        &mut run,
        1,
        &[cell(12, 7), cell(13, 7), cell(14, 7)],
        Direction::Left,
    );
    step_one_tick(&mut run);
    assert_eq!(
        run.game().state,
        GameState::GameOver {
            result: GameResult::Draw
        }
    );
    for _ in 0..30 {
        run.step(FRAME, &[]);
        for (index, snake) in run.game().snakes.iter().enumerate() {
            let elapsed = run.game().play_time - snake.death_time.unwrap();
            let frame = clip_tile(
                run.game().sheets.dog(snake.dog),
                hurt_clip(snake.direction),
                elapsed,
            );
            assert_eq!(dog_tile(&run, index, snake.cells[0]), frame);
            assert_eq!(sheets(&run, index), dressed[index]);
        }
    }
    run.tap(Space);
    assert_eq!(run.game().state, GameState::Playing);
    assert_eq!([0, 1].map(|index| sheets(&run, index)), dressed);
    assert!(run
        .game()
        .snakes
        .iter()
        .all(|dog| dog.alive && dog.cells.len() == START_LENGTH));
}

#[test]
fn the_first_round_after_reload_uses_the_selected_dogs_without_visiting_players() {
    use engine_core::players::GearSlot;
    let mut run = title_harness();
    let mut roster = Roster::default();
    let mut draft = roster.players().clone();
    let pip = draft
        .create("Pip", Outfit::new("smoked", Some("spikes")))
        .unwrap();
    let rue = draft
        .create(
            "Rue",
            Outfit::new("grill", None)
                .with(GearSlot::Head, Some("pig"))
                .with(GearSlot::Neck, Some("bow"))
                .with(GearSlot::Body, Some("blanket")),
        )
        .unwrap();
    draft.select(Seat::One, Some(pip)).unwrap();
    draft.select(Seat::Two, Some(rue)).unwrap();
    roster.apply(&draft).unwrap();
    run.context(|game, ctx| {
        game.wardrobe = Some(crate::wardrobe::load_coats(ctx, &game.sheets.dogs[0].coat, roster));
    });
    for key in [ArrowDown, Enter, Enter] {
        run.tap(key);
    }
    let drawn = [0, 1].map(|index| sheets(&run, index));
    run.context(|_, ctx| {
        let names = drawn.map(|handles| handles.into_iter().map(|handle| ctx.assets.texture_path(handle).unwrap()).collect::<Vec<_>>());
        // Pip was saved when a dog had one piece of gear and no slots.
        assert_eq!(names[0], ["sprites/ai_frank_smoked_bare_3d.png", "sprites/ai_frank_smoked_gear_spikes_3d.png"]);
        let rue = ["bare", "gear_blanket", "gear_bow", "gear_pig"].map(|sheet| format!("sprites/ai_frank_grill_{sheet}_3d.png"));
        assert_eq!(names[1], rue);
    });
}

#[test]
#[cfg(not(feature = "editor"))]
fn the_panel_clears_the_ring_and_both_numbers_follow_matching_dogs_when_resized() {
    let mut run = harness(GameMode::TwoPlayerVersus, ChaosMode::Normal);
    change(&mut run, 1, &[["Look", "Grill marks"]]);
    run.tap(Escape);
    assert!(!run.game().pause.is_active());
    assert_eq!(sheets(&run, 0), sheets(&run, 1));
    for size in [Vec2::new(640., 480.), Vec2::new(400., 300.), Vec2::new(WIN_W, WIN_H)] {
        run.set_window_size(size);
        run.step(FRAME, &[]);
        let ring_top = run.context(|_, ctx| {
            let camera = ctx.game_ui_camera();
            assert_eq!(camera.zoom, size.x / WIN_W);
            camera
                .world_to_screen(Vec2::new(0., RING_ROWS as f32 * WALL_TILE_PX / 2.))
                .y
        });
        let panel = run
            .ui_commands()
            .iter()
            .find_map(|command| match command {
                DrawCommand::Rect { bounds, .. }
                    if bounds.width == size.x && bounds.top() == 0. =>
                {
                    Some(*bounds)
                }
                _ => None,
            })
            .unwrap();
        assert!(panel.bottom() <= ring_top && panel.height >= 18.);
        for label in ["P1", "P2"] {
            assert!(
                run.ui_commands().iter().any(|command| {
                    matches!(command, DrawCommand::Text {data, ..} if data.text == label)
                }),
                "{size:?} missing {label}"
            );
        }
    }
}

#[test]
fn a_first_match_waits_for_the_creator_and_saved_players_just_load() {
    let saved = SavedPlayers::new("bratdog");
    let launch = || {
        let mut run = title_harness();
        with_players(&mut run, saved.roster());
        for key in [ArrowDown, Enter, Enter] {
            run.tap(key);
        }
        run
    };
    let mut run = launch();
    assert!(run.player_screen_is_open());
    assert!(matches!(run.game().state, GameState::ModeSelect { .. }));
    run.tap(Escape);
    assert!(matches!(run.game().state, GameState::ModeSelect { .. }), "leaving starts nothing");
    run.tap(Enter);
    assert!(run.press_through_the_creator() > 2);
    assert_eq!(run.game().state, GameState::Playing);
    assert_eq!(launch().game().state, GameState::Playing);
}

#[test]
fn players_go_by_their_codes_and_colors_on_every_screen() {
    let mut run = title_harness();
    with_players(&mut run, zap_and_boo([Outfit::new("smoked", None), Outfit::new("grill", None)]));
    run.step(FRAME, &[]);
    assert_eq!(run.texts_naming_a_seat(), [""; 0]);
    for key in [ArrowDown, Enter, Enter] {
        run.tap(key);
    }
    for label in ["ZAP", "BOO", "ZAP  0  LEN 3", "BOO  0  LEN 3"] {
        assert!(run.draws_text(label), "{label}");
    }
    assert_eq!(run.context(|_, ctx| ctx.identities.color(PlayerId::P2).id()), "mint");
    assert_eq!(run.texts_naming_a_seat(), [""; 0]);
    run.game_mut().state = GameState::GameOver { result: GameResult::Draw };
    run.step(FRAME, &[]);
    assert!(run.draws_text("ZAP 0    -    BOO 0"));
    run.game_mut().state = GameState::GameOver {
        result: GameResult::Winner { player: 2, loser_cause: DeathCause::Wall },
    };
    run.step(FRAME, &[]);
    assert!(run.draws_text("BOO WINS"));
    assert_eq!(run.texts_naming_a_seat(), [""; 0]);
}

#[test]
fn everything_listed_can_be_worn() {
    let listing = SnakeGame::default().list_wardrobe();
    assert_eq!(listing.looks.len(), 2);
    let mut run = title_harness();
    run.context(|game, ctx| game.open_players(ctx, engine_core::players_menu::Entry::Title));
    run.step(FRAME, &[]);
    run.choose_on_player_screen("Continue");
    for look in &listing.looks {
        run.choose_on_player_screen("Look");
        run.choose_on_player_screen(look.choice.label);
        for (gear, _) in &look.gear {
            let slot = listing.rules.slots.iter().find(|slot| slot.gear.contains(&gear.id)).expect("a slot");
            run.choose_on_player_screen(slot.name.label);
            run.choose_on_player_screen(gear.label);
        }
    }
}

#[test]
fn the_wardrobe_the_site_reads_can_be_written() {
    let folder = std::env::temp_dir().join(format!("snake-wardrobe-{}", std::process::id()));
    let written = SnakeGame::default().list_wardrobe().write(&folder.join("wardrobe.json"), &crate::test_support::asset_base(), &Strings::default());
    std::fs::remove_dir_all(&folder).ok();
    written.expect("every listed sheet and clip");
}
