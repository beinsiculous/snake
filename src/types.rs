use std::collections::VecDeque;

use engine_core::prelude::*;
use glam::IVec2;

use crate::wardrobe::{DogLook, WORN_LAYERS};
use crate::gameplay::Snack;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum GameState {
    TitleScreen { selection: u8 },
    ModeSelect { selection: u8 },
    Achievements,
    Playing,
    GameOver { result: GameResult },
    /// The party, from its first step to its result.
    Party,
}

/// How many snakes share the grid and where their input comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GameMode {
    /// One snake driven by both players' controls (WASD + arrows + either pad).
    SinglePlayer,
    /// Two snakes on one grid; first death ends the round.
    TwoPlayerVersus,
    /// Two to eight dogs, one to a seat; the last one running wins.
    Party,
}

/// What killed a snake — the game-over overlay names the culprit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeathCause {
    Wall,
    SelfBite,
    /// Ran into the other snake's body.
    OtherSnake,
    /// Both heads targeted the same cell — a mutual head-on.
    HeadOn,
    /// Struck by a patrolling angry meatball.
    Meatball,
}

/// The outcome of a finished round. Single-player rounds are always `Solo`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GameResult {
    /// A single-player death by the given cause.
    Solo(DeathCause),
    /// A versus round won by `player` (1-based); the loser died by `loser_cause`.
    Winner { player: u8, loser_cause: DeathCause },
    /// A versus round where both snakes died on the same tick.
    Draw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Direction {
    /// Grid delta for one step. Row 0 is the bottom row, so `Up` is +y in
    /// both grid and world space.
    pub(crate) fn delta(self) -> IVec2 {
        match self {
            Direction::Up => IVec2::new(0, 1),
            Direction::Down => IVec2::new(0, -1),
            Direction::Left => IVec2::new(-1, 0),
            Direction::Right => IVec2::new(1, 0),
        }
    }

    pub(crate) fn opposite(self) -> Direction {
        match self {
            Direction::Up => Direction::Down,
            Direction::Down => Direction::Up,
            Direction::Left => Direction::Right,
            Direction::Right => Direction::Left,
        }
    }
}

/// A dog's seat determines its depth and death burst. Both wear the same
/// range of outfits, independently of which player owns the longer trail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dog {
    Frank,
    PlayerTwo,
}

impl Dog {
    /// What the editor hierarchy calls this dog's body.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Dog::Frank => "Frank",
            Dog::PlayerTwo => "Frank (player 2)",
        }
    }
}

/// A live food pellet: its grid cell, which snack it is, and the sprite showing it.
pub(crate) struct Food {
    pub(crate) cell: IVec2,
    pub(crate) snack: Snack,
    pub(crate) entity: EntityId,
}

/// One snake's complete state. Single-player uses `snakes[0]`; versus adds a
/// second. `cells` is the source of truth — the dog's `Tilemap` is rewritten from it
/// every frame.
pub(crate) struct SnakeState {
    /// Snake body cells, head at the front.
    pub(crate) cells: VecDeque<IVec2>,
    /// The entity carrying this dog's body `Tilemap`.
    pub(crate) map: EntityId,
    /// The maps over it for what the dog wears, which `body::dress` keeps on the same tiles.
    pub(crate) worn_maps: [EntityId; WORN_LAYERS],
    pub(crate) dog: Dog,
    pub(crate) direction: Direction,
    /// Turns waiting to apply, one per tick (capped at `INPUT_QUEUE_CAP`).
    pub(crate) input_queue: VecDeque<Direction>,
    pub(crate) score: u32,
    pub(crate) foods_eaten: u32,
    /// Seconds since this snake last ate (QUICK_SNACK tracking).
    pub(crate) since_last_eat: f32,
    /// Cleared the tick this snake dies; a dead snake's cells stay on screen.
    pub(crate) alive: bool,
    /// The match's play time when this dog died: its hurt clip plays from here.
    pub(crate) death_time: Option<f32>,
    /// The bites still going down.
    pub(crate) gulps: Vec<Gulp>,
}

impl SnakeState {
    pub(crate) fn new(dog: Dog, map: EntityId, worn_maps: [EntityId; WORN_LAYERS]) -> Self {
        Self {
            cells: VecDeque::new(),
            map,
            worn_maps,
            dog,
            direction: Direction::Right,
            input_queue: VecDeque::new(),
            score: 0,
            foods_eaten: 0,
            since_last_eat: 0.0,
            alive: true,
            death_time: None,
            gulps: Vec::new(),
        }
    }
}

/// A bite going down a dog. It starts on the cell it was eaten on, which stays where it is while
/// the dog runs on, so the lump rolls back over the floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Gulp {
    /// Where in the body the cell it was eaten on is by now, the head being 0.
    pub(crate) start: usize,
    /// The match's play time at the step that ate it.
    pub(crate) eaten_at: f32,
}

/// An eaten snack's collect, still playing on the cell it was eaten from.
pub(crate) struct Collect {
    pub(crate) entity: EntityId,
    pub(crate) cell: IVec2,
}

/// Every loaded sheet, plus the white texture the particles use.
pub(crate) struct Sheets {
    pub(crate) white: u32,
    /// A 1x1 texture of each color a player can have, for the ground under a party's dogs.
    pub(crate) player_colors: Vec<(PlayerColor, u32)>,
    /// Each player's dog in what it wears.
    pub(crate) dogs: [DogLook; 2],
    /// The two dogs as drawn, for those in a party who asked for no outfit.
    pub(crate) plain_dogs: [DogLook; 2],
    pub(crate) pretzel: SpriteSheet,
    pub(crate) cheese_bite: SpriteSheet,
    pub(crate) bacon_bone: SpriteSheet,
    pub(crate) kitchen_floor: SpriteSheet,
    pub(crate) kitchen_wall: SpriteSheet,
}

impl Sheets {
    pub(crate) fn look(&self, dog: Dog) -> &DogLook {
        match dog {
            Dog::Frank => &self.dogs[0],
            Dog::PlayerTwo => &self.dogs[1],
        }
    }

    pub(crate) fn dog(&self, dog: Dog) -> &SpriteSheet {
        &self.look(dog).coat
    }

    /// The texture that is all `color`.
    pub(crate) fn player_color(&self, color: PlayerColor) -> u32 {
        self.player_colors.iter().find(|(known, _)| *known == color).map_or(self.white, |(_, texture)| *texture)
    }

    pub(crate) fn snack(&self, snack: Snack) -> &SpriteSheet {
        match snack {
            Snack::Pretzel => &self.pretzel,
            Snack::CheeseBite => &self.cheese_bite,
            Snack::BaconBone => &self.bacon_bone,
        }
    }
}

impl Default for Sheets {
    fn default() -> Self {
        Self {
            white: 0,
            player_colors: Vec::new(),
            dogs: std::array::from_fn(|_| DogLook::bare(SpriteSheet::placeholder())),
            plain_dogs: std::array::from_fn(|_| DogLook::bare(SpriteSheet::placeholder())),
            pretzel: SpriteSheet::placeholder(),
            cheese_bite: SpriteSheet::placeholder(),
            bacon_bone: SpriteSheet::placeholder(),
            kitchen_floor: SpriteSheet::placeholder(),
            kitchen_wall: SpriteSheet::placeholder(),
        }
    }
}

pub struct SnakeGame {
    /// One or two snakes sharing the grid (length depends on `mode`).
    pub(crate) snakes: Vec<SnakeState>,
    pub(crate) mode: GameMode,
    /// Food pellets shared by every snake on the board.
    pub(crate) foods: Vec<Food>,
    /// Patrolling angry meatballs active on the kitchen floor.
    pub(crate) meatballs: Vec<crate::gameplay::Meatball>,
    pub(crate) sheets: Sheets,
    /// Bratdog's title art over the title menu; `None` keeps the plain centred menu.
    pub(crate) title_art: Option<TitleArt>,
    /// The kitchen floor's `Tilemap`, under everything.
    pub(crate) floor: Option<EntityId>,
    /// The kitchen wall's `Tilemap`: the ring around the floor, open in the wrap modes.
    pub(crate) wall: Option<EntityId>,
    /// The camera on the kitchen, unless an editor brings its own.
    pub(crate) view: Option<EntityId>,
    /// Collects still playing: a restart or a quit ends them, and a fresh pellet never
    /// lands on one's cell.
    pub(crate) collects: Vec<Collect>,

    /// Seconds until the next grid step.
    pub(crate) tick_timer: f32,
    /// Seconds of match played, frozen only by the pause: it drives the wag and the hurt.
    pub(crate) play_time: f32,
    /// The play time the running grid step was due at. A slow frame runs several, all before now.
    pub(crate) step_time: f32,

    pub(crate) state: GameState,
    pub(crate) chaos_mode: ChaosMode,
    pub(crate) frame_count: u32,

    /// Pause state + menu, driven from the `Playing` state.
    pub(crate) pause: PauseMenu,
    pub(crate) wardrobe: Option<engine_core::players_menu::Wardrobe<DogLook>>,
    /// The Settings menu the pause menu also carries, opened from the title screen.
    pub(crate) settings_menu: SettingsMenu,

    /// F1 toggles magenta collider outlines over the sprites.
    pub(crate) debug_colliders: bool,

    /// The song and its bindings.
    pub(crate) music: crate::music::Music,
    /// Who is in the party, and its match while one is on.
    pub(crate) party: crate::party::PartyMode,
}

impl Default for SnakeGame {
    fn default() -> Self {
        Self {
            snakes: Vec::new(),
            mode: GameMode::SinglePlayer,
            foods: Vec::new(),
            meatballs: Vec::new(),
            sheets: Sheets::default(),
            title_art: None,
            floor: None,
            wall: None,
            view: None,
            collects: Vec::new(),
            tick_timer: 0.0,
            play_time: 0.0,
            step_time: 0.0,
            state: GameState::TitleScreen { selection: 0 },
            chaos_mode: ChaosMode::Normal,
            frame_count: 0,
            pause: PauseMenu::with_settings(crate::menu::settings_descriptor()).with_profile(),
            wardrobe: None,
            settings_menu: SettingsMenu::new(crate::menu::settings_descriptor()),
            debug_colliders: false,
            music: crate::music::Music::default(),
            party: crate::party::PartyMode::default(),
        }
    }
}
