//! What each dog wears: a costume on the body, a collar round the neck and something on the head,
//! each its own sheet with the coat's own cells. On the floor each is a map over the dog's that
//! copies its tiles, so it turns, wags and swallows on the same animation clock.
use crate::{
    board::Board,
    constants::{CELL_PX, FRANK, FRANK_PLAYER_TWO},
    gameplay::{hurt_clip, piece_on, Piece},
    types::{GameMode, GameState, SnakeGame},
};
use engine_core::{
    players::{GearSlot, Outfit, Roster, Seat},
    players_menu::{matching_sheet, Base, Choice, Entry, GearRules, ListedCell, ListedGear, ListedLayer, ListedLook, Preview, Slot, Wardrobe, WardrobeListing},
    prelude::*,
};
use glam::IVec2;

/// A dog's coat and what is worn over it, innermost first.
#[derive(Clone)]
pub(crate) struct DogLook {
    pub(crate) coat: SpriteSheet,
    pub(crate) worn: Vec<SpriteSheet>,
}

impl DogLook {
    pub(crate) fn bare(coat: SpriteSheet) -> Self {
        Self { coat, worn: Vec::new() }
    }
}

/// Each coat's saved name, which its sheets are named by too, and its bare sheet.
const COATS: [(Choice, &SheetSpec); 2] = [
    (Choice::new("grill", "players.look.grill", "Grill marks"), &FRANK),
    (Choice::new("smoked", "players.look.smoked", "Smoke spots"), &FRANK_PLAYER_TWO),
];

const GEAR: [Choice; 6] = [
    Choice::new("chili", "players.gear.chili", "Chili dog"),
    Choice::new("corn", "players.gear.corn", "Corn dog"),
    Choice::new("blanket", "players.gear.blanket", "Pig in a blanket"),
    Choice::new("bow", "players.gear.bow", "Picnic bow"),
    Choice::new("spikes", "players.gear.spikes", "Spiked collar"),
    Choice::new("pig", "players.gear.pig", "Pig ears"),
];
const SLOTS: [Slot; 3] = [
    Slot { worn_on: GearSlot::Body, name: Choice::new("body", "players.slot.body", "Costume"), gear: &["chili", "corn", "blanket"] },
    Slot { worn_on: GearSlot::Neck, name: Choice::new("neck", "players.slot.neck", "Collar"), gear: &["bow", "spikes"] },
    Slot { worn_on: GearSlot::Head, name: Choice::new("head", "players.slot.head", "Ears"), gear: &["pig"] },
];
const RULES: GearRules = GearRules { slots: &SLOTS, clashes: &[] };
/// The most a dog can wear at once.
pub(crate) const WORN_LAYERS: usize = SLOTS.len();
/// Innermost first, whatever order the menu lists them in.
const LAID: [GearSlot; WORN_LAYERS] = [GearSlot::Body, GearSlot::Neck, GearSlot::Head];

const POSES: [Choice; 6] = [
    // The player screens show the first: round a corner he fills a square box.
    Choice::new("turn", "players.pose.turn", "Turn"),
    Choice::new("wag", "players.pose.wag", "Wag"),
    Choice::new("up", "players.pose.up", "Run up"),
    Choice::new("down", "players.pose.down", "Run down"),
    Choice::new("back", "players.pose.back", "Run back"),
    Choice::new("hurt", "players.pose.hurt", "Ouch"),
];

fn gear_path(coat: &str, piece: &str) -> String {
    format!("sprites/ai_frank_{coat}_gear_{piece}_3d.png")
}

/// Every coat and piece, pictured on a dog who turns a corner: head, middle and tail.
pub(crate) fn listing() -> WardrobeListing {
    let looks = COATS.iter().map(|(choice, spec)| {
        let layer = |piece| ListedLayer { sheet: gear_path(choice.id, piece), corner: [0, 0], dyes: Vec::new() };
        ListedLook {
            choice: *choice,
            sheet: spec.path.to_owned(),
            bare: None,
            usual: Vec::new(),
            gear: GEAR.iter().map(|gear| (*gear, ListedGear::Layer(layer(gear.id)))).collect(),
        }
    });
    let cells = sample(Seat::One, "turn");
    let (left, top) = (cells.map(|cell| cell.x).into_iter().min(), cells.map(|cell| cell.y).into_iter().max());
    let cells = cells.into_iter().zip(sample_pieces(&cells)).filter_map(|(cell, piece)| {
        Some(ListedCell { clip: piece?.clip().to_owned(), place: [(cell.x - left?) as u32, (top? - cell.y) as u32] })
    });
    WardrobeListing { looks: looks.collect(), cells: cells.collect(), rules: RULES }
}

/// Whether the game still starts without `path`: the first bare coat is all it needs.
#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) fn optional_asset(path: &str) -> bool {
    let needed = FRANK.path.trim_end_matches("png");
    path.starts_with("sprites/ai_frank_") && !path.starts_with(needed)
}

fn matching(assets: &mut AssetManager, reference: &SpriteSheet, path: &str) -> Option<SpriteSheet> {
    match assets.load_sprite_sheet(path) {
        Ok(sheet) if matching_sheet(assets, reference, &sheet) => Some(sheet),
        Ok(_) => {
            log::warn!("Incompatible dog sheet {path}");
            None
        }
        Err(error) => {
            log::warn!("Cannot load optional dog sheet {path}: {error}");
            None
        }
    }
}

/// The dog `outfit` describes, or nothing if any of its sheets is missing.
fn dressed(assets: &mut AssetManager, reference: &SpriteSheet, outfit: &Outfit) -> Option<DogLook> {
    let (choice, spec) = COATS.iter().find(|(choice, _)| choice.id == outfit.base)?;
    let coat = matching(assets, reference, spec.path)?;
    let pieces = LAID.into_iter().filter_map(|slot| outfit.piece(slot));
    let worn = pieces.map(|piece| matching(assets, reference, &gear_path(choice.id, piece))).collect::<Option<_>>()?;
    Some(DogLook { coat, worn })
}

pub(crate) fn load(ctx: &mut GameContext, reference: &SpriteSheet) -> Wardrobe<DogLook> {
    let roster = if cfg!(any(test, feature = "editor")) || !ctx.settings.has_game_slot() {
        Roster::default()
    } else {
        Roster::for_player_profiles("bratdog")
    };
    load_coats(ctx, reference, roster)
}

pub(crate) fn load_coats(
    ctx: &mut GameContext,
    reference: &SpriteSheet,
    roster: Roster,
) -> Wardrobe<DogLook> {
    let bases = COATS.map(|(choice, _)| Base { choice, gear: GEAR.to_vec() });
    Wardrobe::load_with_rules(roster, bases, &POSES, RULES, |outfit| dressed(ctx.assets, reference, outfit))
        .expect("the default grill coat")
        .with_guest_base(Seat::Two, COATS[1].0)
        .with_codes()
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

/// The piece each cell of a sample dog shows, head first.
fn sample_pieces(cells: &[IVec2; 3]) -> [Option<Piece>; 3] {
    [0, 1, 2].map(|index: usize| {
        let neck = index.checked_sub(1).map(|other| cells[other]);
        piece_on(Board::CLASSIC, neck, cells[index], cells.get(index + 1).copied())
    })
}

pub(crate) fn preview(ui: &mut UIContext, preview: Preview<'_>, look: &DogLook) {
    draw_dog(
        ui,
        preview.bounds,
        preview.seat,
        preview.pose.id,
        look,
        |clip| preview.cell(&look.coat, clip),
    );
}

pub(crate) fn portrait(
    ui: &mut UIContext,
    bounds: Rect,
    index: usize,
    look: &DogLook,
    elapsed: f32,
    death_time: Option<f32>,
) {
    let seat = if index == 0 { Seat::One } else { Seat::Two };
    let pose = if death_time.is_some() { "hurt" } else { "wag" };
    draw_dog(ui, bounds, seat, pose, look, |clip| {
        crate::spawning::clip_cell(&look.coat, clip, elapsed - death_time.unwrap_or_default())
    });
}

/// A hair inside a cell. His art runs to the cell's edge, and where the picture is scaled by a
/// fraction the edge of a tile can fall between two pixels and show a row of the next cell.
fn inside([left, top, width, height]: [f32; 4]) -> [f32; 4] {
    const HAIR: f32 = 1.0 / 1024.0;
    [left + width * HAIR, top + height * HAIR, width * (1.0 - 2.0 * HAIR), height * (1.0 - 2.0 * HAIR)]
}

fn draw_dog(
    ui: &mut UIContext,
    bounds: Rect,
    seat: Seat,
    pose: &str,
    look: &DogLook,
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
    let pieces = sample_pieces(&cells);
    let drawn = [0, 1, 2].map(|index: usize| {
        let cell = cells[index];
        let piece = pieces[index]?;
        let clip = match piece {
            Piece::Head(facing) if pose == "hurt" => hurt_clip(facing),
            _ => piece.clip(),
        };
        let frame = if matches!(piece, Piece::Tail(_)) && pose == "hurt" {
            crate::spawning::clip_cell(&look.coat, clip, 0.)
        } else {
            frame_for(clip)
        };
        let offset = IVec2::new(cell.x - start.x, end.y - cell.y).as_vec2() * pitch;
        Some((frame?, Rect::from_pos_size(origin + offset, Vec2::splat(pitch))))
    });
    // One sheet at a time, as the maps are laid.
    for sheet in std::iter::once(&look.coat).chain(&look.worn) {
        for (frame, bounds) in drawn.into_iter().flatten() {
            ui.image_region(bounds, sheet.texture.id, Color::WHITE, inside(sheet.grid.uv_rect(frame)));
        }
    }
}

impl SnakeGame {
    pub(crate) fn human_seats(&self) -> [bool; 2] {
        match self.mode {
            GameMode::Party => self.party.seats.local_humans(),
            _ => [true, self.mode == GameMode::TwoPlayerVersus],
        }
    }

    pub(crate) fn open_players(&mut self, ctx: &mut GameContext, entry: Entry) {
        if let Some(players) = &mut self.wardrobe {
            players.open(ctx, entry);
        }
    }

    /// Start the chosen mode, first asking whoever is at this machine and has no code or color yet.
    pub(crate) fn start_when_players_are_ready(&mut self, ctx: &mut GameContext) {
        let humans = self.human_seats();
        if self.wardrobe.as_mut().is_none_or(|players| players.ready_to_play(ctx, humans)) {
            self.start_game(ctx);
        }
    }

    /// Seat the players of the match that is starting, as their own dogs.
    pub(crate) fn seat_players(&mut self, ctx: &mut GameContext) {
        let humans = self.human_seats();
        if let Some(players) = &mut self.wardrobe {
            players.begin_match(ctx, humans);
            for (index, look) in self.sheets.dogs.iter_mut().enumerate() {
                look.clone_from(players.equipped(index));
            }
        }
    }

    pub(crate) fn update_players(&mut self, ctx: &mut GameContext) -> bool {
        let local = self.human_seats();
        let Some(players) = &mut self.wardrobe else {
            return false;
        };
        let update = players.update(ctx, local);
        if update.refresh {
            for (index, look) in self.sheets.dogs.iter_mut().enumerate() {
                look.clone_from(players.equipped(index));
            }
            for snake in &self.snakes {
                let look = self.sheets.look(snake.dog);
                if let Some(map) = ctx.world.get_mut::<Tilemap>(snake.map) {
                    map.tileset = look.coat.texture.id;
                }
                crate::body::dress(ctx.world, snake.map, &snake.worn_maps, look);
            }
            self.show_party(ctx);
        }
        if update.begin {
            self.start_game(ctx);
        }
        // The match waits while someone changes, but the room does not: whoever leaves now has left.
        if update.consumed && self.state == GameState::Party {
            self.party.seats.update(ctx.input, ctx.players, false);
        }
        update.consumed
    }
}

#[test]
fn every_coat_and_piece_keeps_the_same_tiles_and_only_the_first_coat_is_needed() {
    use crate::constants::KITCHEN_FLOOR;
    use crate::test_support::sidecar;
    let baseline = sidecar(&FRANK);
    // Every other sheet is measured against this one, so this one is measured against the picture.
    let (width, height) = image::image_dimensions(crate::test_support::asset_base().join(FRANK.path)).unwrap();
    assert_eq!(baseline.sheet.grid, SheetGrid::from_cell_size(width, height, FRANK.cell.x as u32, FRANK.cell.y as u32));
    for spec in [&FRANK, &KITCHEN_FLOOR] {
        assert!(!optional_asset(spec.path));
        assert!(!optional_asset(&spec.path.replace(".png", ".sheet.ron")));
    }
    for (coat, bare) in COATS {
        let pieces = GEAR.iter().map(|piece| gear_path(coat.id, piece.id));
        for path in pieces.chain([bare.path.to_owned()]) {
            let candidate = sidecar(&SheetSpec { path: path.clone().leak(), ..FRANK });
            assert_eq!((&baseline.sheet.grid, &baseline.sheet.clips), (&candidate.sheet.grid, &candidate.sheet.clips), "{path}");
            assert_eq!(baseline.filter, candidate.filter);
            let optional = path != FRANK.path;
            assert_eq!(optional_asset(&path), optional, "{path}");
            assert_eq!(optional_asset(&path.replace(".png", ".sheet.ron")), optional, "{path}");
        }
    }
    for piece in GEAR {
        assert_eq!(SLOTS.iter().filter(|slot| slot.gear.contains(&piece.id)).count(), 1, "{}", piece.id);
    }
}

#[test]
fn each_preview_pose_draws_the_same_three_cells_as_the_moving_dog() {
    use crate::{
        body::retile_dog,
        constants::{GRID_COLS, GRID_ROWS},
        test_support::harness,
    };
    use crate::types::Dog;
    use engine_core::test_support::DrawCommand;
    let run = harness(GameMode::TwoPlayerVersus, ChaosMode::Normal);
    let mut map = Tilemap::new(GRID_COLS as u32, GRID_ROWS as u32, CELL_PX);
    let look = Outfit::new("grill", None);
    for (seat, dog) in [Seat::One, Seat::Two].into_iter().zip(&run.game().snakes) {
        let bare = run.game().sheets.look(dog.dog);
        let sheet = &bare.coat;
        let mut worn = bare.clone();
        // The other dog's coat stands in for a piece: only its texture has to be told apart.
        worn.worn.push(run.game().sheets.look(if dog.dog == Dog::Frank { Dog::PlayerTwo } else { Dog::Frank }).coat.clone());
        for (dressed, pose) in [bare, &worn].into_iter().flat_map(|dressed| POSES.map(|pose| (dressed, pose))) {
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
                    dressed,
                );
                let commands = ui.draw_list().commands();
                assert_eq!(commands.len(), cells.len() * (1 + dressed.worn.len()));
                for (under, over) in commands.iter().zip(&commands[cells.len()..]) {
                    let (DrawCommand::Image { bounds, texture_region, .. }, DrawCommand::Image { bounds: worn_bounds, texture_id, texture_region: worn_region, .. }) = (under, over) else {
                        panic!()
                    };
                    assert_eq!((bounds, texture_region, *texture_id), (worn_bounds, worn_region, dressed.worn[0].texture.id));
                }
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
                    assert_eq!(*texture_region, inside(sheet.grid.uv_rect(tile - 1)));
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
