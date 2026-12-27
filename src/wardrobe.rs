//! One matched tileset per coat and collar. Changing it keeps every tile,
//! including turns and the current wag, on the same animation clock.
use crate::{
    board::Board,
    constants::{CELL_PX, FRANK, FRANK_PLAYER_TWO},
    gameplay::{hurt_clip, piece_on, Piece},
    types::{GameMode, SnakeGame},
};
use engine_core::{
    players::{Roster, Seat},
    players_menu::{Choice, Entry, Preview, SheetLook, Wardrobe},
    prelude::*,
};
use glam::IVec2;

const BOW: Choice = Choice::new("bow", "players.gear.bow", "Picnic bow");
const SPIKES: Choice = Choice::new("spikes", "players.gear.spikes", "Spiked collar");

const fn collar(path: &'static str) -> SheetSpec {
    SheetSpec { path, ..FRANK }
}

const COATS: [SheetLook; 2] = [
    SheetLook {
        choice: Choice::new("grill", "players.look.grill", "Grill marks"),
        bare: FRANK,
        gear: &[
            (BOW, collar("sprites/ai_frank_grill_bow_overhead_3d.png")),
            (SPIKES, collar("sprites/ai_frank_grill_spikes_overhead_3d.png")),
        ],
    },
    SheetLook {
        choice: Choice::new("smoked", "players.look.smoked", "Smoke spots"),
        bare: FRANK_PLAYER_TWO,
        gear: &[
            (BOW, collar("sprites/ai_frank_smoked_bow_overhead_3d.png")),
            (SPIKES, collar("sprites/ai_frank_smoked_spikes_overhead_3d.png")),
        ],
    },
];

const POSES: [Choice; 6] = [
    Choice::new("wag", "players.pose.wag", "Wag"),
    Choice::new("turn", "players.pose.turn", "Turn"),
    Choice::new("up", "players.pose.up", "Run up"),
    Choice::new("down", "players.pose.down", "Run down"),
    Choice::new("back", "players.pose.back", "Run back"),
    Choice::new("hurt", "players.pose.hurt", "Ouch"),
];

#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) fn optional_asset(path: &str) -> bool {
    SheetLook::optional_asset(&COATS, path)
}

pub(crate) fn load(ctx: &mut GameContext, reference: &SpriteSheet) -> Wardrobe<SpriteSheet> {
    let roster = if cfg!(any(test, feature = "editor")) || !ctx.settings.has_game_slot() {
        Roster::default()
    } else {
        Roster::for_game("bratdog")
    };
    load_coats(ctx, reference, roster)
}

pub(crate) fn load_coats(
    ctx: &mut GameContext,
    reference: &SpriteSheet,
    roster: Roster,
) -> Wardrobe<SpriteSheet> {
    Wardrobe::load_sheets(roster, ctx.assets, reference, &COATS, &POSES)
        .expect("the default grill coat")
        .with_guest_base(Seat::Two, COATS[1].choice)
}

fn sample(seat: Seat, pose: &str) -> [IVec2; 3] {
    let forward = if seat == Seat::One {
        IVec2::X
    } else {
        IVec2::NEG_X
    };
    let head = match pose {
        "turn" | "up" => IVec2::Y,
        "down" => IVec2::NEG_Y,
        "back" => -forward,
        _ => forward,
    };
    let tail = if pose == "turn" { -forward } else { -head };
    [head, IVec2::ZERO, tail]
}

pub(crate) fn preview(ui: &mut UIContext, preview: Preview<'_>, sheet: &SpriteSheet) {
    draw_dog(
        ui,
        preview.bounds,
        preview.seat,
        preview.pose.id,
        sheet,
        |clip| preview.cell(sheet, clip),
    );
}

pub(crate) fn portrait(
    ui: &mut UIContext,
    bounds: Rect,
    index: usize,
    sheet: &SpriteSheet,
    elapsed: f32,
    death_time: Option<f32>,
) {
    let seat = if index == 0 { Seat::One } else { Seat::Two };
    let pose = if death_time.is_some() { "hurt" } else { "wag" };
    draw_dog(ui, bounds, seat, pose, sheet, |clip| {
        crate::spawning::clip_cell(sheet, clip, elapsed - death_time.unwrap_or_default())
    });
}

fn draw_dog(
    ui: &mut UIContext,
    bounds: Rect,
    seat: Seat,
    pose: &str,
    sheet: &SpriteSheet,
    frame_for: impl Fn(&str) -> Option<u32>,
) {
    let cells = sample(seat, pose);
    let start = cells[0].min(cells[2]).min(IVec2::ZERO);
    let end = cells[0].max(cells[2]).max(IVec2::ZERO);
    let dimensions = (end - start + IVec2::ONE).as_vec2();
    let available = (bounds.size() / dimensions).min_element();
    let size = if available >= CELL_PX {
        (available / CELL_PX).floor() * CELL_PX
    } else {
        available
    };
    if size <= 0. {
        return;
    }
    // Snap one origin and use one pitch so neighbouring cells meet at every scale.
    let density = ui.pixels_per_point();
    let pitch = (size * density).floor() / density;
    let origin = bounds.center() - dimensions * pitch * 0.5;
    let origin = (origin * density).round() / density;
    for (index, cell) in cells.into_iter().enumerate() {
        let neck = index.checked_sub(1).map(|other| cells[other]);
        let Some(piece) = piece_on(Board::CLASSIC, neck, cell, cells.get(index + 1).copied()) else {
            continue;
        };
        let clip = match piece {
            Piece::Head(facing) if pose == "hurt" => hurt_clip(facing),
            _ => piece.clip(),
        };
        let shown = if matches!(piece, Piece::Tail(_)) && pose == "hurt" {
            crate::spawning::clip_cell(sheet, clip, 0.)
        } else {
            frame_for(clip)
        };
        let Some(frame) = shown else { continue };
        let offset = IVec2::new(cell.x - start.x, end.y - cell.y).as_vec2() * pitch;
        ui.image_region(
            Rect::from_pos_size(origin + offset, Vec2::splat(pitch)),
            sheet.texture.id,
            Color::WHITE,
            sheet.grid.uv_rect(frame),
        );
    }
}

impl SnakeGame {
    pub(crate) fn human_seats(&self) -> [bool; 2] {
        [true, self.mode == GameMode::TwoPlayerVersus]
    }

    pub(crate) fn open_players(&mut self, ctx: &mut GameContext, entry: Entry) {
        if let Some(players) = &mut self.wardrobe {
            players.open(ctx, entry);
        }
    }

    pub(crate) fn update_players(&mut self, ctx: &mut GameContext) -> bool {
        let local = self.human_seats();
        let Some(players) = &mut self.wardrobe else {
            return false;
        };
        let update = players.update(ctx, local);
        if update.refresh {
            self.sheets.frank.clone_from(players.equipped(0));
            self.sheets.frank_player_two.clone_from(players.equipped(1));
            for snake in &self.snakes {
                if let Some(map) = ctx.world.get_mut::<Tilemap>(snake.map) {
                    map.tileset = self.sheets.dog(snake.dog).texture.id;
                }
            }
        }
        update.consumed
    }
}

#[test]
fn all_coats_and_collars_keep_the_same_tiles_and_required_fallback() {
    use crate::constants::KITCHEN_FLOOR;
    use crate::test_support::sidecar;
    let baseline = sidecar(&FRANK);
    for spec in [&FRANK, &KITCHEN_FLOOR] {
        assert!(!optional_asset(spec.path));
        assert!(!optional_asset(&spec.path.replace(".png", ".sheet.ron")));
    }
    for coat in COATS {
        for spec in std::iter::once(&coat.bare).chain(coat.gear.iter().map(|(_, piece)| piece)) {
            let candidate = sidecar(spec);
            assert_eq!(baseline.sheet.grid, candidate.sheet.grid);
            assert_eq!(baseline.sheet.clips, candidate.sheet.clips);
            assert_eq!(baseline.filter, candidate.filter);
            let optional = spec.path != FRANK.path;
            assert_eq!(optional_asset(spec.path), optional);
            assert_eq!(
                optional_asset(&spec.path.replace(".png", ".sheet.ron")),
                optional
            );
        }
    }
}

#[test]
fn each_preview_pose_draws_the_same_three_cells_as_the_moving_dog() {
    use crate::{
        body::retile_dog,
        constants::{GRID_COLS, GRID_ROWS},
        test_support::harness,
    };
    use engine_core::{players::Outfit, test_support::DrawCommand};
    let run = harness(GameMode::TwoPlayerVersus, ChaosMode::Normal);
    let mut map = Tilemap::new(GRID_COLS as u32, GRID_ROWS as u32, CELL_PX);
    let look = Outfit::new("grill", None);
    for (seat, dog) in [Seat::One, Seat::Two].into_iter().zip(&run.game().snakes) {
        let sheet = run.game().sheets.dog(dog.dog);
        for pose in POSES {
            let cells = sample(seat, pose.id).map(|cell| cell + IVec2::splat(5));
            let body = cells.into();
            let death = (pose.id == "hurt").then_some(0.);
            for seconds in [0., 0.13, 0.24] {
                retile_dog(Board::CLASSIC, &mut map, sheet, &body, seconds, death, &[]);
                let mut ui = UIContext::new();
                ui.set_pixels_per_point(1.25);
                preview(
                    &mut ui,
                    Preview {
                        seat,
                        look: &look,
                        pose,
                        seconds,
                        frame_offset: 0,
                        bounds: Rect::new(7., 11., 212., 201.),
                    },
                    sheet,
                );
                let commands = ui.draw_list().commands();
                assert_eq!(commands.len(), cells.len());
                let mut middle = Vec2::ZERO;
                for (item, cell) in [1, 0, 2].map(|index| (&commands[index], cells[index])) {
                    let DrawCommand::Image {
                        bounds,
                        texture_id,
                        texture_region,
                        ..
                    } = item
                    else {
                        panic!()
                    };
                    let tile = map.tiles[Board::CLASSIC.tile_slot(cell)];
                    assert_eq!(*texture_id, sheet.texture.id);
                    assert_eq!(*texture_region, sheet.grid.uv_rect(tile - 1));
                    if cell == cells[1] {
                        middle = bounds.center();
                    }
                    let direction = (cell - cells[1]).as_vec2() * Vec2::new(1., -1.);
                    assert_eq!(bounds.center(), middle + direction * bounds.size());
                }
            }
        }
    }
}
