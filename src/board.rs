//! The grids Bratdog is played on: how many cells, how large they draw, and where they stand.
//!
//! The classic board and the party's are the same rectangle of kitchen floor, cut finer for more
//! dogs, so the wall around it fits both.

use engine_core::prelude::*;
use glam::IVec2;

use crate::constants::{CELL_PX, GRID_COLS, GRID_ROWS, PLAYFIELD_OFFSET_Y};
use crate::types::Direction;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Board {
    pub(crate) cols: i32,
    pub(crate) rows: i32,
    pub(crate) cell_px: f32,
}

impl Board {
    /// One and two dogs.
    pub(crate) const CLASSIC: Board = Board { cols: GRID_COLS, rows: GRID_ROWS, cell_px: CELL_PX };
    /// Up to eight dogs.
    pub(crate) const PARTY: Board = Board { cols: 32, rows: 20, cell_px: 24.0 };

    /// World position of the center of `cell`. Column 0 is the left edge, row 0 the bottom; the
    /// grid is centered on x = 0 with the whole playfield shifted by `PLAYFIELD_OFFSET_Y`.
    pub(crate) fn cell_to_world(&self, cell: IVec2) -> Vec2 {
        Vec2::new(
            (cell.x as f32 - (self.cols as f32 - 1.0) / 2.0) * self.cell_px,
            (cell.y as f32 - (self.rows as f32 - 1.0) / 2.0) * self.cell_px + PLAYFIELD_OFFSET_Y,
        )
    }

    /// True if `cell` lies inside the playfield.
    pub(crate) fn contains(&self, cell: IVec2) -> bool {
        (0..self.cols).contains(&cell.x) && (0..self.rows).contains(&cell.y)
    }

    /// The cell a head at `head` moves into, or `None` when it leaves the field and walls
    /// don't wrap.
    pub(crate) fn step(&self, head: IVec2, direction: Direction, wrap: bool) -> Option<IVec2> {
        let next = head + direction.delta();
        if wrap {
            return Some(IVec2::new(next.x.rem_euclid(self.cols), next.y.rem_euclid(self.rows)));
        }
        self.contains(next).then_some(next)
    }

    /// The direction of one grid step from `from` to `to`, the short way round: a step
    /// across a wrap seam — the last column to column 0 — is one cell, so a body that wraps
    /// still draws its connectors toward the edge it left by. `None` for two cells that are
    /// not neighbours.
    pub(crate) fn step_direction(&self, from: IVec2, to: IVec2) -> Option<Direction> {
        let mut delta = to - from;
        if delta.x.abs() == self.cols - 1 {
            delta.x = -delta.x.signum();
        }
        if delta.y.abs() == self.rows - 1 {
            delta.y = -delta.y.signum();
        }
        match (delta.x, delta.y) {
            (1, 0) => Some(Direction::Right),
            (-1, 0) => Some(Direction::Left),
            (0, 1) => Some(Direction::Up),
            (0, -1) => Some(Direction::Down),
            _ => None,
        }
    }

    /// The `Tilemap` row a grid row draws on. The game counts rows up from the bottom and a
    /// map counts them down from the top; this is the one place the two meet.
    pub(crate) fn map_row(&self, row: i32) -> u32 {
        (self.rows - 1 - row) as u32
    }

    /// Where `cell`'s tile is in the tiles of a map this size.
    pub(crate) fn tile_slot(&self, cell: IVec2) -> usize {
        (self.map_row(cell.y) * self.cols as u32) as usize + cell.x as usize
    }

    /// Deterministic food placement: hash the seed to a starting cell, then
    /// linear-probe forward to the first free cell. Returns `None` only when the
    /// board is completely occupied.
    pub(crate) fn place_food(&self, occupied: &[IVec2], seed: u32) -> Option<IVec2> {
        let total = (self.cols * self.rows) as u32;
        let start = hash_u32(seed) % total;
        (0..total).map(|i| (start + i) % total).find_map(|idx| {
            let cell = IVec2::new((idx % self.cols as u32) as i32, (idx / self.cols as u32) as i32);
            (!occupied.contains(&cell)).then_some(cell)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_party_board_covers_the_classic_one_exactly_on_whole_pixels() {
        let size = |board: Board| Vec2::new(board.cols as f32, board.rows as f32) * board.cell_px;
        assert_eq!(size(Board::PARTY), size(Board::CLASSIC));
        for cell in [IVec2::ZERO, IVec2::new(31, 19)] {
            let center = Board::PARTY.cell_to_world(cell);
            assert_eq!(center, center.round());
        }
    }
}
