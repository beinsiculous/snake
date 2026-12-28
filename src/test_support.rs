//! Shared test fixtures.
//!
//! The synced sheets are read back through the engine's own GPU-free load path, so a
//! test can check the game's clip names against the committed art without a window, a
//! GPU or a `GameContext`. The fixtures also drive the whole game through the engine's
//! harness: the real frame, with no window.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use engine_core::assets::sprite_sheet::{prepare_sheet, PreparedSheet};
use engine_core::prelude::*;
use engine_core::test_support::GameHarness;
use glam::IVec2;

use crate::board::Board;
use crate::gameplay::{piece_on, Piece, Snack};
use crate::spawning::spawn_snack;
use crate::types::*;

pub(crate) const FRAME: f32 = 1.0 / 60.0;

/// The classic board's own answers, by the names the one- and two-dog tests ask them by.
pub(crate) fn in_bounds(cell: IVec2) -> bool {
    Board::CLASSIC.contains(cell)
}

pub(crate) fn step_direction(from: IVec2, to: IVec2) -> Option<Direction> {
    Board::CLASSIC.step_direction(from, to)
}

pub(crate) fn piece_for(toward_head: Option<IVec2>, cell: IVec2, toward_tail: Option<IVec2>) -> Option<Piece> {
    piece_on(Board::CLASSIC, toward_head, cell, toward_tail)
}

/// The synced art's directory, anchored to the crate so the working directory never
/// matters.
pub(crate) fn asset_base() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}

/// A synced sheet read through the engine's own GPU-free load path.
pub(crate) fn sidecar(spec: &SheetSpec) -> PreparedSheet {
    prepare_sheet(&asset_base(), spec.path)
        .unwrap_or_else(|error| panic!("{} does not load: {error}", spec.path))
}

/// The title screen's world: the game's own config over the synced art, with no save
/// paths so achievements and scores stay in memory, and one frame run so `init` has
/// loaded the sheets and spawned the kitchen.
pub(crate) fn title_harness() -> GameHarness<SnakeGame> {
    let base = asset_base();
    let config = crate::game_config(base.to_str().expect("the asset path is UTF-8"));
    let mut harness = GameHarness::new(SnakeGame::default(), config);
    harness.step(FRAME, &[]);
    harness
}

/// A match started as the mode select does it, in `mode` and `chaos`, with its pellets
/// cleared so nothing is eaten unless a test puts a snack in the way.
pub(crate) fn harness(mode: GameMode, chaos: ChaosMode) -> GameHarness<SnakeGame> {
    let mut harness = title_harness();
    harness.context(|game, ctx| {
        game.mode = mode;
        game.chaos_mode = chaos;
        ctx.chaos_mode = chaos;
        game.start_game(ctx);
        for food in game.foods.drain(..) {
            ctx.world.remove_entity(&food.entity).ok();
        }
    });
    harness
}

/// Put snake `index` on `cells`, head first, heading `direction`, with nothing buffered.
pub(crate) fn place_dog(harness: &mut GameHarness<SnakeGame>, index: usize, cells: &[IVec2], direction: Direction) {
    harness.context(|game, ctx| {
        let snake = &mut game.snakes[index];
        snake.cells = cells.iter().copied().collect();
        snake.direction = direction;
        snake.input_queue.clear();
        game.retile_dogs(ctx.world);
    });
}

/// Put a snack on `at`, in front of the dog.
pub(crate) fn lay_snack(harness: &mut GameHarness<SnakeGame>, at: IVec2, snack: Snack) {
    harness.context(|game, ctx| {
        let entity = spawn_snack(ctx.world, Board::CLASSIC, game.sheets.snack(snack), snack, at);
        game.foods.push(Food { cell: at, snack, entity });
    });
}

/// Frames with wall time between them, so the song's virtual clock renders blocks and the
/// conductor drains what the frames sent.
pub(crate) fn settle(harness: &mut GameHarness<SnakeGame>) {
    for _ in 0..6 {
        std::thread::sleep(Duration::from_millis(3));
        harness.step(FRAME, &[]);
    }
}

/// Step with wall time between frames until `done` holds, failing past `limit`.
pub(crate) fn poll(
    harness: &mut GameHarness<SnakeGame>,
    limit: Duration,
    what: &str,
    done: impl Fn(&GameHarness<SnakeGame>) -> bool,
) {
    let started = Instant::now();
    while !done(harness) {
        assert!(started.elapsed() < limit, "{what} within {limit:?}");
        std::thread::sleep(Duration::from_millis(3));
        harness.step(FRAME, &[]);
    }
}

/// Step until the next grid tick has run, and say how many frames that took.
pub(crate) fn step_one_tick(harness: &mut GameHarness<SnakeGame>) -> usize {
    let head = harness.game().snakes[0].cells.front().copied();
    for frame in 1..=60 {
        harness.step(FRAME, &[]);
        let game = harness.game();
        if game.snakes[0].cells.front().copied() != head || game.state != GameState::Playing {
            return frame;
        }
    }
    panic!("no tick ran in a second");
}

/// The tile a dog's map holds at grid cell `cell`.
pub(crate) fn dog_tile(harness: &GameHarness<SnakeGame>, index: usize, cell: IVec2) -> u32 {
    let map = harness.world().get::<Tilemap>(harness.game().snakes[index].map).expect("a dog has a map");
    map.tiles[Board::CLASSIC.tile_slot(cell)]
}

/// The tile value a clip shows `elapsed` seconds in, from the loaded sheet.
pub(crate) fn clip_tile(sheet: &SpriteSheet, clip: &str, elapsed: f32) -> u32 {
    crate::spawning::clip_cell(sheet, clip, elapsed).expect("the sheet declares the clip") + 1
}
