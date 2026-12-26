use std::collections::VecDeque;

use engine_core::prelude::*;
use engine_core::test_support::DrawCommand;
use glam::IVec2;

use crate::achievements::OUROBOROS;
use crate::board::Board;
use crate::constants::{GRID_COLS, GRID_ROWS, START_LENGTH};
use crate::gameplay::{
    starting_body, versus_result, versus_spawn, Mover, Snack, StepOutcome, VersusStep,
};
use crate::party::rules::{Party, BOARD as PARTY_BOARD};
use crate::test_support::{harness, lay_snack, place_dog, step_one_tick, FRAME};
use crate::types::{DeathCause, Direction, GameMode, GameResult, GameState};

use super::*;

fn snake(cells: &[(i32, i32)]) -> VecDeque<IVec2> {
    cells.iter().map(|&(x, y)| IVec2::new(x, y)).collect()
}

#[test]
fn meatball_moves_on_every_second_snake_tick_only() {
    let mut meatball = Meatball::new(IVec2::new(5, 7), Direction::Right);
    meatball = meatball.next_state(Board::CLASSIC, false);
    assert_eq!(meatball.cell, IVec2::new(5, 7), "tick 1 is a hold beat");
    assert_eq!(meatball.tick_counter, 1);

    meatball = meatball.next_state(Board::CLASSIC, false);
    assert_eq!(meatball.cell, IVec2::new(6, 7), "tick 2 steps one cell");
    assert_eq!(meatball.tick_counter, 2);

    meatball = meatball.next_state(Board::CLASSIC, false);
    assert_eq!(meatball.cell, IVec2::new(6, 7), "tick 3 holds");

    meatball = meatball.next_state(Board::CLASSIC, false);
    assert_eq!(meatball.cell, IVec2::new(7, 7), "tick 4 steps again");
}

#[test]
fn meatball_bounces_on_closed_walls_and_wraps_on_open_walls() {
    let right_edge = IVec2::new(GRID_COLS - 1, 7);
    let at_edge = Meatball { cell: right_edge, direction: Direction::Right, tick_counter: 1 };

    let bounced = at_edge.next_state(Board::CLASSIC, false);
    assert_eq!(bounced.cell, IVec2::new(GRID_COLS - 2, 7));
    assert_eq!(bounced.direction, Direction::Left);

    let wrapped = at_edge.next_state(Board::CLASSIC, true);
    assert_eq!(wrapped.cell, IVec2::new(0, 7));
    assert_eq!(wrapped.direction, Direction::Right);

    let left_edge = Meatball { cell: IVec2::new(0, 7), direction: Direction::Left, tick_counter: 1 };
    let bounced_left = left_edge.next_state(Board::CLASSIC, false);
    assert_eq!(bounced_left.cell, IVec2::new(1, 7));
    assert_eq!(bounced_left.direction, Direction::Right);
    assert_eq!(left_edge.next_state(Board::CLASSIC, true).cell, IVec2::new(GRID_COLS - 1, 7));
}

#[test]
fn meatball_bounce_on_one_cell_board_reverses_without_panicking() {
    let tiny = Board { cols: 1, rows: 1, cell_px: 32.0 };
    let start = Meatball { cell: IVec2::ZERO, direction: Direction::Right, tick_counter: 1 };
    let after = start.next_state(tiny, false);
    assert_eq!(after.cell, IVec2::ZERO);
    assert_eq!(after.direction, Direction::Left);
}

#[test]
fn spawn_meatballs_picks_safe_lanes_for_solo_versus_and_every_party_layout() {
    // Solo: Frank starts on row 7 -> preferred 2-row clearance picks row 5 at center column.
    let solo_body = starting_body(IVec2::new(GRID_COLS / 2, GRID_ROWS / 2), Direction::Right, START_LENGTH);
    let solo = spawn_meatballs(Board::CLASSIC, &solo_body, 1);
    assert_eq!(solo.len(), 1);
    assert_eq!(solo[0].cell, IVec2::new(11, 5));
    assert_eq!(solo[0].direction, Direction::Right);

    // Versus: P1 on row 5, P2 on row 9 -> exact center row 7, equidistant from both dogs.
    let (head_one, dir_one) = versus_spawn(0);
    let (head_two, dir_two) = versus_spawn(1);
    let mut versus_occupied = starting_body(head_one, dir_one, START_LENGTH);
    versus_occupied.extend(starting_body(head_two, dir_two, START_LENGTH));
    let versus = spawn_meatballs(Board::CLASSIC, &versus_occupied, 1);
    assert_eq!(versus.len(), 1);
    assert_eq!(versus[0].cell, IVec2::new(11, 7));
    assert_eq!((versus[0].cell.y - head_one.y).abs(), (versus[0].cell.y - head_two.y).abs());

    // Party: verify safety invariants across every seat count (2..=8) and rotation.
    for count in 2..=MAX_PARTY_SEATS {
        let seats: Vec<usize> = (0..count).collect();
        for match_number in 0..8 {
            let party = Party::new(&seats, ChaosMode::Normal, match_number);
            let occupied: Vec<IVec2> = party.dogs.iter().flat_map(|dog| dog.cells.iter().copied()).collect();
            let spawned = spawn_meatballs(PARTY_BOARD, &occupied, 1);
            assert_eq!(spawned.len(), 1, "count={count} match={match_number}");
            let cell = spawned[0].cell;
            assert!(PARTY_BOARD.contains(cell), "in bounds");
            assert!(
                occupied.iter().all(|taken| taken.y != cell.y),
                "party meatball must not share a starting dog's row (count={count}, match={match_number})"
            );
            let any_wide_row = (0..PARTY_BOARD.rows)
                .any(|row| occupied.iter().all(|taken| (taken.y - row).abs() >= 2));
            if any_wide_row {
                assert!(
                    occupied.iter().all(|taken| (taken.y - cell.y).abs() >= 2),
                    "must prefer >= 2-row clearance whenever available (count={count}, match={match_number})"
                );
            } else {
                // Eight-seat Party has no 2-row clear lane; Tier 2 picks center_row = 9.
                assert_eq!(cell, IVec2::new(15, 9));
            }
        }
    }

    assert!(spawn_meatballs(Board::CLASSIC, &solo_body, 0).is_empty());
}

#[test]
fn head_into_meatball_and_head_on_swap_are_lethal_and_preserve_snake_cells() {
    // Stationary meatball on hold tick (tick 0 -> tick 1 holds at (6, 5)).
    let mut cells = snake(&[(5, 5), (4, 5), (3, 5)]);
    let before_cells = cells.clone();
    let mut meatballs = [Meatball::new(IVec2::new(6, 5), Direction::Left)];
    let outcome = step_snake_with_meatballs(
        Board::CLASSIC,
        &mut cells,
        Direction::Right,
        &[],
        &mut meatballs,
        false,
    );
    assert_eq!(outcome, StepOutcome::Died(DeathCause::Meatball));
    assert_eq!(cells, before_cells, "fatal step must leave snake cells intact");
    assert_eq!(meatballs[0].tick_counter, 1);

    // Head-on swap on a move tick: head (5,5)->(6,5), meatball (6,5)->(5,5).
    let mut cells = snake(&[(5, 5), (4, 5), (3, 5)]);
    let mut meatballs = [Meatball { cell: IVec2::new(6, 5), direction: Direction::Left, tick_counter: 1 }];
    let outcome = step_snake_with_meatballs(
        Board::CLASSIC,
        &mut cells,
        Direction::Right,
        &[],
        &mut meatballs,
        false,
    );
    assert_eq!(outcome, StepOutcome::Died(DeathCause::Meatball));
    assert_eq!(meatballs[0].cell, IVec2::new(5, 5));
}

#[test]
fn meatball_hitting_body_kills_but_vacating_tail_is_a_close_shave() {
    // Snake moves up from (5,5),(5,4),(5,3) -> (5,6),(5,5),(5,4). Tail (5,3) vacates.
    // Meatball moves right from (4,3) -> (5,3) onto vacating tail: snake survives!
    let mut cells = snake(&[(5, 5), (5, 4), (5, 3)]);
    let mut meatballs = [Meatball { cell: IVec2::new(4, 3), direction: Direction::Right, tick_counter: 1 }];
    let outcome = step_snake_with_meatballs(
        Board::CLASSIC,
        &mut cells,
        Direction::Up,
        &[],
        &mut meatballs,
        false,
    );
    assert_eq!(outcome, StepOutcome::Moved);
    assert_eq!(cells, snake(&[(5, 6), (5, 5), (5, 4)]));
    assert_eq!(meatballs[0].cell, IVec2::new(5, 3));

    // Same setup, but food at (5,6) keeps the tail at (5,3) -> meatball crushes tail!
    let mut cells = snake(&[(5, 5), (5, 4), (5, 3)]);
    let before = cells.clone();
    let mut meatballs = [Meatball { cell: IVec2::new(4, 3), direction: Direction::Right, tick_counter: 1 }];
    let outcome = step_snake_with_meatballs(
        Board::CLASSIC,
        &mut cells,
        Direction::Up,
        &[IVec2::new(5, 6)],
        &mut meatballs,
        false,
    );
    assert_eq!(outcome, StepOutcome::Died(DeathCause::Meatball));
    assert_eq!(cells, before, "dying to a tail hit must not eat the snack");

    // Meatball rolling into middle segment (5,4) kills immediately.
    let mut cells = snake(&[(5, 5), (5, 4), (5, 3)]);
    let mut meatballs = [Meatball { cell: IVec2::new(4, 4), direction: Direction::Right, tick_counter: 1 }];
    let outcome = step_snake_with_meatballs(
        Board::CLASSIC,
        &mut cells,
        Direction::Up,
        &[],
        &mut meatballs,
        false,
    );
    assert_eq!(outcome, StepOutcome::Died(DeathCause::Meatball));
}

#[test]
fn meatball_overrides_eating_a_snack_on_the_same_cell() {
    let mut cells = snake(&[(5, 5), (4, 5), (3, 5)]);
    let snack = IVec2::new(6, 5);
    let mut meatballs = [Meatball::new(snack, Direction::Right)];
    let outcome = step_snake_with_meatballs(
        Board::CLASSIC,
        &mut cells,
        Direction::Right,
        &[snack],
        &mut meatballs,
        false,
    );
    assert_eq!(outcome, StepOutcome::Died(DeathCause::Meatball));
}

#[test]
fn death_cause_precedence_keeps_wall_head_on_and_body_before_meatball() {
    let s1 = snake(&[(GRID_COLS - 1, 5), (GRID_COLS - 2, 5), (GRID_COLS - 3, 5)]);
    let s2 = snake(&[(5, 5), (4, 5), (3, 5)]);
    let movers = [
        Mover { cells: &s1, direction: Direction::Right, grows: false },
        Mover { cells: &s2, direction: Direction::Right, grows: false },
    ];
    // Meatball rolls onto s1's neck while s1 steps into the wall -> Wall wins.
    let meatball = Meatball { cell: IVec2::new(GRID_COLS - 2, 4), direction: Direction::Up, tick_counter: 1 };
    let (steps, _) = resolve_step_with_meatballs(Board::CLASSIC, &movers, &[], &[meatball], false);
    assert_eq!(steps[0], VersusStep::Died(DeathCause::Wall));
    assert_eq!(steps[1], VersusStep::Moved(IVec2::new(6, 5)));

    // Two snakes enter (10, 5) together where a meatball sits -> HeadOn wins.
    let left = snake(&[(9, 5), (8, 5), (7, 5)]);
    let right = snake(&[(11, 5), (12, 5), (13, 5)]);
    let head_on_movers = [
        Mover { cells: &left, direction: Direction::Right, grows: false },
        Mover { cells: &right, direction: Direction::Left, grows: false },
    ];
    let center_ball = Meatball::new(IVec2::new(10, 5), Direction::Up);
    let (steps, _) = resolve_step_with_meatballs(Board::CLASSIC, &head_on_movers, &[], &[center_ball], false);
    assert_eq!(steps, [VersusStep::Died(DeathCause::HeadOn), VersusStep::Died(DeathCause::HeadOn)]);
}

#[test]
fn versus_meatball_awards_survivor_or_draws_on_simultaneous_deaths() {
    let p1 = snake(&[(5, 5), (4, 5), (3, 5)]);
    let p2 = snake(&[(15, 9), (16, 9), (17, 9)]);
    let movers = [
        Mover { cells: &p1, direction: Direction::Right, grows: false },
        Mover { cells: &p2, direction: Direction::Left, grows: false },
    ];
    let ball = Meatball::new(IVec2::new(6, 5), Direction::Up);
    let (steps, _) = resolve_step_with_meatballs(Board::CLASSIC, &movers, &[], &[ball], false);
    assert_eq!(
        versus_result(&[steps[0], steps[1]]),
        Some(GameResult::Winner { player: 2, loser_cause: DeathCause::Meatball })
    );

    // P1 hits meatball while P2 hits a second meatball on the same tick -> Draw.
    let ball_two = Meatball::new(IVec2::new(14, 9), Direction::Down);
    let (steps, _) = resolve_step_with_meatballs(Board::CLASSIC, &movers, &[], &[ball, ball_two], false);
    assert_eq!(versus_result(&[steps[0], steps[1]]), Some(GameResult::Draw));
}

#[test]
fn solo_meatball_death_shows_game_over_copy_and_does_not_unlock_ouroboros() {
    let mut game_harness = harness(GameMode::SinglePlayer, ChaosMode::Normal);
    assert!(
        game_harness.game().meatballs.is_empty(),
        "live matches stay hazard-free until top-down meatball art lands"
    );
    place_dog(
        &mut game_harness,
        0,
        &[IVec2::new(5, 5), IVec2::new(4, 5), IVec2::new(3, 5)],
        Direction::Right,
    );
    game_harness.game_mut().meatballs.push(Meatball::new(IVec2::new(6, 5), Direction::Left));

    // Fresh snacks must avoid live meatball cells.
    game_harness.context(|game, ctx| game.spawn_missing_food(ctx.world));
    assert!(
        game_harness.game().foods.iter().all(|food| food.cell != IVec2::new(6, 5)),
        "snack must not spawn underneath a meatball"
    );

    step_one_tick(&mut game_harness);
    assert_eq!(
        game_harness.game().state,
        GameState::GameOver { result: GameResult::Solo(DeathCause::Meatball) }
    );
    let ouroboros = game_harness.context(|_, ctx| ctx.achievements.is_unlocked(OUROBOROS));
    assert!(!ouroboros, "meatball death must not unlock Ouroboros");

    // Verify the GameOver overlay draws the meatball title cleanly.
    game_harness.step(FRAME, &[]);
    let has_title = game_harness.ui_commands().iter().any(|command| {
        matches!(command, DrawCommand::Text { data, .. } if data.text == "ROLLED BY A MEATBALL")
    });
    assert!(has_title, "GameOver panel must name the angry meatball");
}

#[test]
fn meatball_patrol_survives_eating_and_food_replenishment_frames() {
    let mut game_harness = harness(GameMode::SinglePlayer, ChaosMode::Normal);
    place_dog(
        &mut game_harness,
        0,
        &[IVec2::new(5, 7), IVec2::new(4, 7), IVec2::new(3, 7)],
        Direction::Right,
    );
    let initial = Meatball::new(IVec2::new(11, 2), Direction::Right);
    game_harness.game_mut().meatballs.push(initial);

    // First frame runs with zero foods on the board, triggering the missing-food
    // replenishment branch in update_gameplay before the first grid tick.
    game_harness.step(FRAME, &[]);
    assert_eq!(
        game_harness.game().meatballs,
        vec![initial],
        "missing-food replenishment must not wipe or reset active meatballs"
    );

    // Place a snack directly ahead of the dog and advance two ticks: tick 1 eats
    // the snack (hold tick for meatball), tick 2 moves the meatball one cell right.
    lay_snack(&mut game_harness, IVec2::new(6, 7), Snack::Pretzel);
    step_one_tick(&mut game_harness);
    assert_eq!(game_harness.game().snakes[0].foods_eaten, 1);
    assert_eq!(
        game_harness.game().meatballs,
        vec![Meatball { cell: IVec2::new(11, 2), direction: Direction::Right, tick_counter: 1 }],
        "eating a snack must preserve meatball state and tick counter"
    );

    step_one_tick(&mut game_harness);
    assert_eq!(
        game_harness.game().meatballs,
        vec![Meatball { cell: IVec2::new(12, 2), direction: Direction::Right, tick_counter: 2 }],
        "meatball must advance on the second tick after eating"
    );
}
