//! Draw the full coat beside its name. Seat numbers track heads on the grid.
use crate::{
    board::Board,
    constants::{CELL_PX, GRID_ROWS, PLAYFIELD_OFFSET_Y, WALL_TILE_PX, WIN_H, WIN_W},
    spawning::cell_to_world,
    types::*,
};
use engine_core::{
    players_menu::{markers, names::draw_name},
    prelude::*,
};
use glam::IVec2;

const BAR: f32 = 42.;
const INK: Color = Color::new(1., 0.97, 0.87, 1.);
const PANEL: Color = Color::new(0.08, 0.06, 0.12, 0.94);

const PLATE_SIZE: Vec2 = Vec2::new(26., 18.);

fn bar_height(view: Rect, camera: &Camera) -> f32 {
    let top = PLAYFIELD_OFFSET_Y + GRID_ROWS as f32 * CELL_PX * 0.5 + WALL_TILE_PX;
    let gap = camera.world_to_screen(Vec2::new(0., top)).y - view.top();
    gap.floor().clamp(0., BAR)
}

fn plate_size(camera: &Camera) -> Vec2 {
    let room = (CELL_PX * camera.zoom).floor();
    if room < PLATE_SIZE.x {
        Vec2::splat(room.min(PLATE_SIZE.y))
    } else {
        PLATE_SIZE
    }
}

fn plate(camera: &Camera, cell: IVec2) -> Rect {
    let mut world = cell_to_world(cell);
    let size = plate_size(camera);
    // At the first and last row the number can sit on the wall, flush
    // with the outside of the grid and still clear of both captions.
    let limit = (GRID_ROWS as f32 * CELL_PX + size.y / camera.zoom) * 0.5;
    world.y = world
        .y
        .clamp(PLAYFIELD_OFFSET_Y - limit, PLAYFIELD_OFFSET_Y + limit);
    Rect::centered(camera.world_to_screen(world).round(), size)
}

impl SnakeGame {
    /// Shrinking the window must not hide a row of snacks under the HUD.
    pub(crate) fn fit_kitchen(&self, ctx: &mut GameContext) {
        if let Some(camera) = self
            .backdrop
            .and_then(|entity| ctx.world.get_mut::<Camera>(entity))
        {
            let fit = ctx.window_size.max(Vec2::ONE) / Vec2::new(WIN_W, WIN_H);
            camera.zoom = fit.min_element().min(1.);
        }
    }

    /// Prefer an empty neighbour closer to this head than the other.
    /// A boxed-in dog wears its number behind the head until a space opens.
    fn head_markers(&self, view: Rect, camera: &Camera) -> [Option<IVec2>; 2] {
        let mut marks = [None; 2];
        if self.mode != GameMode::TwoPlayerVersus {
            return marks;
        }
        let margin = bar_height(view, camera);
        for index in 0..2 {
            let Some(&head) = self.snakes.get(index).and_then(|snake| snake.cells.front()) else {
                continue;
            };
            if !view.contains(camera.world_to_screen(cell_to_world(head))) {
                continue;
            }
            let other = self
                .snakes
                .get(1 - index)
                .and_then(|snake| snake.cells.front());
            let side = if index == 0 { IVec2::NEG_X } else { IVec2::X };
            let offsets = [
                IVec2::Y,
                IVec2::NEG_Y,
                side,
                -side,
                side + IVec2::Y,
                -side + IVec2::Y,
                side - IVec2::Y,
                -side - IVec2::Y,
            ];
            marks[index] = offsets
                .into_iter()
                .map(|offset| head + offset)
                .find(|cell| {
                    if (!Board::CLASSIC.contains(*cell) && cell.x != head.x)
                        || marks.contains(&Some(*cell))
                        || self.foods.iter().any(|food| food.cell == *cell)
                        || self.collects.iter().any(|collect| collect.cell == *cell)
                        || self.snakes.iter().any(|snake| snake.cells.contains(cell))
                    {
                        return false;
                    }
                    let area = plate(camera, *cell);
                    area.top() >= view.top() + margin
                        && area.bottom() <= view.bottom() - margin
                        && area.left() >= view.left()
                        && area.right() <= view.right()
                        && other.is_none_or(|partner| {
                            (*cell - head).length_squared() < (*cell - *partner).length_squared()
                        })
                })
                .or_else(|| {
                    self.snakes[index].cells.get(1).copied().filter(|cell| {
                        let area = plate(camera, *cell);
                        view.contains(area.min()) && view.contains(area.max())
                    })
                });
        }
        marks
    }

    pub(crate) fn draw_hud(&self, ctx: &mut GameContext) {
        let view = ctx.game_ui_bounds();
        let camera = ctx.game_ui_camera();
        let width = view.width.min(WIN_W);
        let left = view.center().x - width * 0.5;
        let cells = self.head_markers(view, &camera);
        let marks = [0, 1].map(|index| {
            let cell = cells[index]?;
            ctx.world.get::<Tilemap>(self.snakes[index].map)?;
            Some(plate(&camera, cell))
        });
        if plate_size(&camera).x < PLATE_SIZE.x {
            for (number, area) in ["1", "2"].into_iter().zip(marks) {
                if let Some(bounds) = area {
                    ctx.ui.rect(bounds, PANEL);
                    ctx.ui.label_in_bounds_styled(
                        number,
                        bounds,
                        TextAlign::Center,
                        INK,
                        bounds.height.min(15.),
                        0.,
                    );
                }
            }
        } else {
            markers::draw(ctx.ui, marks);
        }
        let height = bar_height(view, &camera);
        ctx.ui.rect(Rect::new(left, view.y, width, height), PANEL);
        let column = if self.mode == GameMode::SinglePlayer {
            width
        } else {
            width * 0.5
        };
        if column < 120. {
            return;
        }
        let scaled = ctx.touch.menu_scale() > 1.0;
        let text_size = ctx.touch.hud_font_size(16., 12.);
        for (index, snake) in self.snakes.iter().enumerate() {
            let start = left + index as f32 * column;
            if scaled && height >= BAR {
                let row = Rect::new(start + 8., view.y, column - 16., height);
                let name = self
                    .wardrobe
                    .as_ref()
                    .and_then(|players| players.label(index));
                if self.mode == GameMode::SinglePlayer {
                    let score_text = format!("SCORE {}", snake.score);
                    let length_text = format!("LENGTH {}", snake.cells.len());
                    let half = row.width * 0.5 - 6.;
                    let score_w = ctx.ui.measure_text_styled(&score_text, text_size).x;
                    let length_w = ctx.ui.measure_text_styled(&length_text, text_size).x;
                    let score_fit = text_size * (half / score_w.max(1.)).min(1.);
                    let length_fit = text_size * (half / length_w.max(1.)).min(1.);
                    ctx.ui
                        .label_in_bounds_styled(&score_text, row, TextAlign::Left, INK, score_fit, 2.);
                    ctx.ui.label_in_bounds_styled(
                        &length_text,
                        row,
                        TextAlign::Right,
                        INK,
                        length_fit,
                        2.,
                    );
                    let middle_x = row.x + score_w.min(half) + 12.;
                    let middle_w = row.right() - length_w.min(half) - 12. - middle_x;
                    if let Some(name) = name.filter(|_| middle_w >= 60.) {
                        let middle = Rect::new(middle_x, row.y, middle_w, row.height);
                        draw_name(ctx.ui, &name, middle, TextAlign::Center, INK);
                    }
                } else {
                    let score_text =
                        format!("P{}  {}  LEN {}", index + 1, snake.score, snake.cells.len());
                    let score_w = ctx.ui.measure_text_styled(&score_text, text_size).x;
                    let fit = text_size * ((row.width - 4.) / score_w.max(1.)).min(1.);
                    ctx.ui
                        .label_in_bounds_styled(&score_text, row, TextAlign::Left, INK, fit, 2.);
                    let used = score_w.min(row.width - 4.) + 10.;
                    if let Some(name) = name.filter(|_| row.width - used >= 56.) {
                        let rest = Rect::new(row.x + used, row.y, row.width - used, row.height);
                        draw_name(ctx.ui, &name, rest, TextAlign::Right, INK);
                    }
                }
                continue;
            }
            let portrait = if column >= 198. && height >= BAR {
                (column - 150.).min(3. * CELL_PX)
            } else {
                0.
            };
            if portrait >= 48. {
                crate::wardrobe::portrait(
                    ctx.ui,
                    Rect::new(start + 4., view.y + 5., portrait, CELL_PX),
                    index,
                    self.sheets.dog(snake.dog),
                    self.play_time,
                    snake.death_time,
                );
            }
            let name = self
                .wardrobe
                .as_ref()
                .and_then(|players| players.label(index));
            let score = if self.mode == GameMode::SinglePlayer {
                if height < BAR {
                    format!("SCORE {}  LEN {}", snake.score, snake.cells.len())
                } else {
                    format!("SCORE {}", snake.score)
                }
            } else {
                format!("P{}  {}  LEN {}", index + 1, snake.score, snake.cells.len())
            };
            if height < BAR {
                let row = Rect::new(start + 4., view.y, column - 8., height.max(18.));
                let score_width = ctx.ui.measure_text_styled(&score, 14.).x.ceil() + 6.;
                ctx.ui
                    .label_in_bounds_styled(&score, row, TextAlign::Left, INK, 14., 0.);
                if let Some(name) = name.filter(|_| row.width > score_width) {
                    let rest = Rect::new(
                        row.x + score_width,
                        row.y,
                        row.width - score_width,
                        row.height,
                    );
                    draw_name(ctx.ui, &name, rest, TextAlign::Right, INK);
                }
                continue;
            }
            let top = view.y + if name.is_some() { 2. } else { 11. };
            let row = Rect::new(start + portrait + 8., top, column - portrait - 16., 19.);
            ctx.ui
                .label_in_bounds_styled(&score, row, TextAlign::Left, INK, 16., 2.);
            if self.mode == GameMode::SinglePlayer {
                ctx.ui.label_in_bounds_styled(
                    &format!("LENGTH {}", snake.cells.len()),
                    row,
                    TextAlign::Right,
                    INK,
                    16.,
                    2.,
                );
            }
            if let Some(name) = name {
                draw_name(
                    ctx.ui,
                    &name,
                    row.translate(Vec2::new(0., 19.)),
                    TextAlign::Left,
                    INK,
                );
            }
        }
    }
}

#[test]
fn head_numbers_stay_with_their_dogs_and_leave_the_food_visible() {
    use crate::{gameplay::Snack, test_support::*};
    let mut game = harness(GameMode::TwoPlayerVersus, ChaosMode::Normal);
    let view = Rect::new(0., 0., 800., 600.);
    let camera = Camera::new(Vec2::ZERO, view.size());
    for first in [IVec2::new(0, 0), IVec2::new(11, 7), IVec2::new(20, 14)] {
        let second = first + IVec2::X;
        place_dog(&mut game, 0, &[first], Direction::Right);
        place_dog(&mut game, 1, &[second], Direction::Left);
        lay_snack(
            &mut game,
            first + if first.y > 0 { IVec2::NEG_Y } else { IVec2::Y },
            Snack::Pretzel,
        );
        let marks = game.game().head_markers(view, &camera).map(Option::unwrap);
        assert_ne!(marks[0], marks[1]);
        for (index, mark) in marks.into_iter().enumerate() {
            let heads = [first, second];
            assert!(
                (mark - heads[index]).length_squared() < (mark - heads[1 - index]).length_squared()
            );
            assert!(!heads.contains(&mark));
            assert!(game.game().foods.iter().all(|food| food.cell != mark));
        }
    }
    let camera = Camera::new(Vec2::new(240., 155.), view.size()).with_zoom(1.5);
    for cell in game.game().head_markers(view, &camera).map(Option::unwrap) {
        let marker = plate(&camera, cell);
        let projected = camera.world_to_screen(cell_to_world(cell)).round();
        assert_eq!(marker.center().x, projected.x);
        if cell.y == GRID_ROWS {
            let edge = cell_to_world(cell) - Vec2::Y * CELL_PX * 0.5;
            assert_eq!(marker.bottom(), camera.world_to_screen(edge).y.round());
        } else {
            assert_eq!(marker.center(), projected);
        }
    }
    for zoom in [0.81, 0.5] {
        let small = Camera::new(Vec2::ZERO, view.size() * zoom).with_zoom(zoom);
        let view = Rect::from_pos_size(Vec2::ZERO, small.viewport_size);
        let [first, second] = game.game().head_markers(view, &small).map(Option::unwrap);
        assert_ne!(first, second);
        assert!(plate(&small, first).width <= CELL_PX * zoom);
        let ring_top = 0.5 * (WIN_H - GRID_ROWS as f32 * CELL_PX) - WALL_TILE_PX;
        assert!(bar_height(view, &small) <= ring_top * zoom);
    }
}
