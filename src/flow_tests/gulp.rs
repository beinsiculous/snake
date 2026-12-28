//! A swallowed bite going down a dog.
use super::*;
use crate::board::Board;
use crate::gameplay::{gulp_clip, Axis, HorizontalEdge, Piece, VerticalEdge};

type Run = GameHarness<SnakeGame>;

const WAYS: [Direction; 4] = [Direction::Up, Direction::Down, Direction::Left, Direction::Right];

fn gulp_named(run: &Run, tile: u32) -> Option<(String, usize)> {
    run.game().sheets.dogs[0].coat.clips.iter().filter(|(name, _)| name.starts_with("gulp_")).find_map(|(name, clip)| {
        clip.frame_indices.iter().position(|&frame| frame + 1 == tile).map(|position| (name.clone(), position))
    })
}

/// The cells of dog 0 that show a gulp, head first, with the clip and its frame.
fn gulping(run: &Run) -> Vec<(IVec2, String, usize)> {
    let cells = run.game().snakes[0].cells.clone();
    cells.into_iter().filter_map(|at| gulp_named(run, dog_tile(run, 0, at)).map(|(name, frame)| (at, name, frame))).collect()
}

/// A straight dog of `length` heading right with its head on `head`, and a snack before it.
fn hungry(chaos: ChaosMode, head: IVec2, length: i32) -> Run {
    let mut run = harness(GameMode::SinglePlayer, chaos);
    let cells: Vec<IVec2> = (0..length).map(|back| cell(head.x - back, head.y)).collect();
    place_dog(&mut run, 0, &cells, Direction::Right);
    lay_snack(&mut run, head + IVec2::X, Snack::Pretzel);
    step_one_tick(&mut run);
    assert_eq!(run.game().snakes[0].foods_eaten, 1);
    run.context(|game, ctx| {
        for food in game.foods.drain(..) {
            ctx.world.remove_entity(&food.entity).ok();
        }
    });
    run
}

#[test]
fn a_bite_starts_where_it_was_eaten_and_rolls_back_over_the_floor_to_the_tail() {
    let mut run = hungry(ChaosMode::Normal, cell(8, 7), 7);
    assert!(gulping(&run).is_empty(), "it is in his mouth");
    let mut lump: Vec<i32> = Vec::new();
    let mut tail = 0;
    let mut over = false;
    for _ in 0..90 {
        run.step(FRAME, &[]);
        let shown = gulping(&run);
        assert!(shown.len() <= 2, "one lump, over a join at most: {shown:?}");
        if run.game().snakes[0].gulps.is_empty() {
            break;
        }
        assert!(!over || shown.is_empty(), "it does not blink: {lump:?}");
        if let Some((at, ..)) = shown.first() {
            lump.push(at.x);
            tail = run.game().snakes[0].cells.back().expect("a tail").x;
        } else {
            over = !lump.is_empty();
        }
    }
    assert_eq!(lump.first(), Some(&9), "the cell he ate on");
    assert!(lump.windows(2).all(|pair| pair[0] - pair[1] == 0 || pair[0] - pair[1] == 1), "never forward, never a jump: {lump:?}");
    assert!(over && lump.last().is_some_and(|last| last - tail <= 2), "it went all the way: {lump:?}, tail {tail}");
    assert!(run.game().snakes[0].gulps.is_empty(), "and it is gone at the tail");
}

#[test]
fn neighbouring_pieces_carry_one_bite_five_frames_apart() {
    let mut run = hungry(ChaosMode::Normal, cell(12, 7), 10);
    let mut joins = 0;
    for _ in 0..60 {
        run.step(FRAME, &[]);
        if let [(_, _, ahead), (_, _, behind)] = gulping(&run).as_slice() {
            // Backwards, for the head is to the east. A play clock lands between frames at will.
            assert!((4..=6).contains(&(*behind as i32 - *ahead as i32)), "{ahead} and {behind}");
            joins += 1;
        }
    }
    assert!(joins > 5, "{joins}");
}

#[test]
fn a_bite_follows_the_dog_round_a_corner_and_over_an_open_wall() {
    let mut run = harness(GameMode::SinglePlayer, ChaosMode::Ridiculous);
    let edge = GRID_COLS - 1;
    // Down a column, right along a row to the wall, and about to eat across it.
    let mut body: Vec<IVec2> = (0..4).map(|back| cell(edge - back, 5)).collect();
    body.extend((6..GRID_ROWS).map(|row| cell(edge - 3, row)));
    place_dog(&mut run, 0, &body, Direction::Right);
    lay_snack(&mut run, cell(0, 5), Snack::Pretzel);
    step_one_tick(&mut run);
    assert_eq!(run.game().snakes[0].foods_eaten, 1);
    let mut names: Vec<(IVec2, String)> = Vec::new();
    for _ in 0..60 {
        run.step(FRAME, &[]);
        for (at, name, _) in gulping(&run) {
            if !names.contains(&(at, name.clone())) {
                names.push((at, name));
            }
        }
    }
    let straight = "gulp_horizontal".to_string();
    assert_eq!(&names[..2], [(cell(0, 5), straight.clone()), (cell(edge, 5), straight)], "over the seam");
    assert!(names.contains(&(cell(edge - 3, 5), "gulp_north_east".to_string())), "{names:?}");
}

#[test]
fn a_dead_dog_s_bite_stops_and_a_new_match_starts_without_one() {
    let mut run = hungry(ChaosMode::Normal, cell(GRID_COLS - 3, 7), 8);
    while run.game().state == GameState::Playing {
        run.step(FRAME, &[]);
    }
    run.step(FRAME, &[]);
    let stopped = gulping(&run);
    assert!(!stopped.is_empty());
    for _ in 0..30 {
        run.step(FRAME, &[]);
        assert_eq!(gulping(&run), stopped);
    }
    run.context(|game, ctx| game.start_game(ctx));
    assert!(gulping(&run).is_empty() && run.game().snakes[0].gulps.is_empty());
}

#[test]
fn two_bites_in_a_row_go_down_as_two_lumps() {
    let mut run = harness(GameMode::SinglePlayer, ChaosMode::Normal);
    place_dog(&mut run, 0, &(0..9).map(|back| cell(10 - back, 7)).collect::<Vec<_>>(), Direction::Right);
    for ahead in [11, 13] {
        lay_snack(&mut run, cell(ahead, 7), Snack::Pretzel);
    }
    for _ in 0..3 {
        step_one_tick(&mut run);
    }
    assert_eq!(run.game().snakes[0].gulps.len(), 2);
    for _ in 0..12 {
        run.step(FRAME, &[]);
    }
    let shown = gulping(&run);
    let (first, last) = (shown.first().expect("a lump").0.x, shown.last().expect("a lump").0.x);
    assert!(first - last >= 3, "apart: {shown:?}");
}

#[test]
fn a_bite_that_reached_the_tail_does_not_come_back_when_the_head_takes_its_cell() {
    let mut run = harness(GameMode::SinglePlayer, ChaosMode::Insane);
    place_dog(&mut run, 0, &[cell(4, 5), cell(3, 5), cell(2, 5)], Direction::Right);
    lay_snack(&mut run, cell(5, 5), Snack::Pretzel);
    let step = |run: &mut Run, turn: Option<Direction>| {
        run.context(|game, _| {
            // As fast as a long versus match makes it.
            game.tick_timer = game.tick_timer.min(INSANE_TICK_MIN);
            game.snakes[0].input_queue.extend(turn);
        });
        step_one_tick(run);
        run.context(|game, ctx| {
            for food in game.foods.drain(..) {
                ctx.world.remove_entity(&food.entity).ok();
            }
        });
    };
    step(&mut run, None);
    assert_eq!(run.game().snakes[0].gulps.len(), 1);
    for turn in [Direction::Up, Direction::Left, Direction::Down, Direction::Right] {
        step(&mut run, Some(turn));
    }
    assert_eq!(run.game().snakes[0].cells.front(), Some(&cell(5, 5)), "round onto the cell he ate on");
    assert!(run.game().snakes[0].gulps.is_empty());
}

#[test]
fn a_slow_frame_starts_each_bite_when_its_own_step_was_due() {
    let mut run = harness(GameMode::SinglePlayer, ChaosMode::Normal);
    place_dog(&mut run, 0, &(0..9).map(|back| cell(10 - back, 7)).collect::<Vec<_>>(), Direction::Right);
    for ahead in [11, 12] {
        lay_snack(&mut run, cell(ahead, 7), Snack::Pretzel);
    }
    let until_step = run.game().tick_timer;
    run.step(until_step + NORMAL_TICK + 0.02, &[]);
    let game = run.game();
    let eaten: Vec<f32> = game.snakes[0].gulps.iter().map(|gulp| game.play_time - gulp.eaten_at).collect();
    assert_eq!(eaten.len(), 2, "both in one frame");
    assert!((eaten[0] - NORMAL_TICK - 0.02).abs() < 0.001 && (eaten[1] - 0.02).abs() < 0.001, "{eaten:?}");
    assert_eq!(game.snakes[0].gulps.iter().map(|gulp| gulp.start).collect::<Vec<_>>(), [1, 0]);
}

/// The committed art against the game's idea of it: the clips' rates, and that a bite comes in
/// from the side toward the head whichever way the piece lies.
#[test]
fn the_gulp_clips_run_from_the_side_the_game_thinks_they_do() {
    let sheet = sidecar(&FRANK);
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join(FRANK.path);
    let art = image::open(file).expect("synced").to_rgba8();
    let columns = sheet.sheet.grid.cols;
    let pixel = |frame: u32, x: u32, y: u32| art.get_pixel(frame % columns * 32 + x, frame / columns * 32 + y).0;
    let clip = |name: &str| sheet.sheet.clips.iter().find(|(clip, _)| clip == name).expect("a clip").1.clone();
    // Pixels a gulp frame changes along one edge of the cell.
    let changed = |frame: u32, rest: u32, edge: Direction| {
        (0..32).filter(|&along| {
            let (x, y) = match edge {
                Direction::Up => (along, 0),
                Direction::Down => (along, 31),
                Direction::Left => (0, along),
                Direction::Right => (31, along),
            };
            pixel(frame, x, y) != pixel(rest, x, y)
        }).count()
    };
    let mut pieces = vec![Piece::Straight(Axis::Horizontal), Piece::Straight(Axis::Vertical)];
    for vertical in [VerticalEdge::North, VerticalEdge::South] {
        pieces.extend([HorizontalEdge::East, HorizontalEdge::West].map(|horizontal| Piece::Corner(vertical, horizontal)));
    }
    let middle = cell(5, 5);
    for piece in pieces {
        for toward_head in WAYS {
            for toward_tail in WAYS {
                let laid = Board::CLASSIC;
                if crate::gameplay::piece_on(laid, Some(middle + toward_head.delta()), middle, Some(middle + toward_tail.delta())) != Some(piece) || toward_head == toward_tail {
                    continue;
                }
                let (name, forwards) = gulp_clip(piece, toward_head).expect("a body piece");
                let clip = clip(name);
                let seconds = clip.frame_indices.len() as f32 / clip.fps;
                assert!((seconds - GULP_CLIP_SECONDS).abs() < 0.001 && (GULP_SECONDS_PER_PIECE * clip.fps - 5.0).abs() < 0.01, "{name}");
                let mut frames = clip.frame_indices.clone();
                if !forwards {
                    frames.reverse();
                }
                let rest = clip_frame(&sheet, piece.clip());
                let (early, late) = (frames[2], frames[6]);
                assert!(changed(early, rest, toward_head) > changed(early, rest, toward_tail), "{name} from {toward_head:?}");
                assert!(changed(late, rest, toward_tail) > changed(late, rest, toward_head), "{name} to {toward_tail:?}");
            }
        }
    }
    for facing in WAYS {
        assert_eq!(gulp_clip(Piece::Head(facing), facing), None);
        assert_eq!(gulp_clip(Piece::Tail(facing), facing), None);
    }
}

fn clip_frame(sheet: &engine_core::assets::sprite_sheet::PreparedSheet, name: &str) -> u32 {
    sheet.sheet.clips.iter().find(|(clip, _)| clip == name).expect("a clip").1.frame_indices[0]
}
