//! Pure grid rules for Bratdog's roaming angry meatball hazard.
//!
//! No entities or `GameContext` live here: every patrol step, safe-lane spawn,
//! and simultaneous snake-vs-meatball collision stays headless-testable.

use std::collections::VecDeque;

use glam::IVec2;

use crate::board::Board;
use crate::gameplay::rules::{Mover, StepOutcome, VersusStep};
use crate::types::{DeathCause, Direction};

/// The angry meatball moves one cell on every second snake tick.
pub(crate) const MEATBALL_TICK_STRIDE: u32 = 2;

/// Number of patrolling meatballs spawned on a new match. Stays zero until the
/// top-down angry meatball sprite lands so live play never runs an invisible hazard.
pub(crate) const ACTIVE_MEATBALL_COUNT: usize = 0;

/// One patrolling angry meatball on the kitchen grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Meatball {
    pub(crate) cell: IVec2,
    pub(crate) direction: Direction,
    /// Snake ticks elapsed since this meatball spawned.
    pub(crate) tick_counter: u32,
}

impl Meatball {
    pub(crate) fn new(cell: IVec2, direction: Direction) -> Self {
        Self { cell, direction, tick_counter: 0 }
    }

    /// Compute the meatball's state after one snake tick without mutating `self`.
    /// Moves on every `MEATBALL_TICK_STRIDE`-th tick: wraps across open kitchen
    /// walls when `wrap` is true, and reverses + steps on closed walls.
    pub(crate) fn next_state(&self, board: Board, wrap: bool) -> Self {
        let next_tick = self.tick_counter.wrapping_add(1);
        if !next_tick.is_multiple_of(MEATBALL_TICK_STRIDE) {
            return Self { tick_counter: next_tick, ..*self };
        }
        if wrap {
            let next_cell = board.step(self.cell, self.direction, true).unwrap_or(self.cell);
            return Self { cell: next_cell, direction: self.direction, tick_counter: next_tick };
        }
        if let Some(forward) = board.step(self.cell, self.direction, false) {
            return Self { cell: forward, direction: self.direction, tick_counter: next_tick };
        }
        let reversed = self.direction.opposite();
        let bounced = board.step(self.cell, reversed, false).unwrap_or(self.cell);
        Self { cell: bounced, direction: reversed, tick_counter: next_tick }
    }
}

/// Deterministically place `count` horizontal-patrolling meatballs on lanes clear
/// of `occupied`. Prefers rows nearest `(board.rows - 1) / 2` with at least two
/// rows of vertical clearance, falls back to any empty row, then to any free cell.
pub(crate) fn spawn_meatballs(board: Board, occupied: &[IVec2], count: usize) -> Vec<Meatball> {
    if count == 0 || board.cols <= 0 || board.rows <= 0 {
        return Vec::new();
    }
    let center_row = (board.rows - 1) / 2;
    let start_col = (board.cols - 1) / 2;
    let mut candidate_rows: Vec<i32> = (0..board.rows).collect();
    candidate_rows.sort_by_key(|&row| ((row - center_row).abs(), row));

    let mut taken: Vec<IVec2> = occupied.to_vec();
    let mut used_rows: Vec<i32> = Vec::new();
    let mut spawned: Vec<Meatball> = Vec::with_capacity(count);

    for spawn_index in 0..count {
        let direction = if spawn_index.is_multiple_of(2) {
            Direction::Right
        } else {
            Direction::Left
        };
        let wide_clear_row = candidate_rows.iter().copied().find(|&row| {
            !used_rows.contains(&row)
                && taken.iter().all(|cell| (cell.y - row).abs() >= 2)
        });
        let clear_row = wide_clear_row.or_else(|| {
            candidate_rows.iter().copied().find(|&row| {
                !used_rows.contains(&row) && taken.iter().all(|cell| cell.y != row)
            })
        });
        let cell = clear_row
            .map(|row| IVec2::new(start_col, row))
            .or_else(|| board.place_food(&taken, spawn_index as u32));
        let Some(cell) = cell else { break };
        used_rows.push(cell.y);
        taken.push(cell);
        spawned.push(Meatball::new(cell, direction));
    }
    spawned
}

/// True if `cell` is part of a snake's live body on this tick, excluding its
/// vacating tail when it is not growing.
pub(crate) fn occupies_body(cells: &VecDeque<IVec2>, growing: bool, cell: IVec2) -> bool {
    let body_len = if growing { cells.len() } else { cells.len().saturating_sub(1) };
    cells.iter().take(body_len).any(|&body_cell| body_cell == cell)
}

/// True if a snake moving from `old_cells` into `new_head` collides with a
/// meatball stepping from `before` to `after` (head hit, head-on swap, or the
/// meatball landing on any surviving body segment).
pub(crate) fn collides_with_meatball(
    before: &Meatball,
    after: &Meatball,
    old_cells: &VecDeque<IVec2>,
    new_head: IVec2,
    growing: bool,
) -> bool {
    if new_head == after.cell {
        return true;
    }
    let old_head = old_cells.front().copied();
    if after.cell != before.cell && new_head == before.cell && old_head == Some(after.cell) {
        return true;
    }
    occupies_body(old_cells, growing, after.cell)
}

/// Resolve one simultaneous tick for any number of snakes alongside patrolling
/// meatballs. Death-cause precedence is Wall, HeadOn, SelfBite, OtherSnake, then
/// Meatball (avoid-only: hazard contact overrides eating a snack on the same cell).
pub(crate) fn resolve_step_with_meatballs(
    board: Board,
    movers: &[Mover],
    foods: &[IVec2],
    meatballs: &[Meatball],
    wrap: bool,
) -> (Vec<VersusStep>, Vec<Meatball>) {
    let next_meatballs: Vec<Meatball> = meatballs
        .iter()
        .map(|meatball| meatball.next_state(board, wrap))
        .collect();
    let heads: Vec<Option<IVec2>> = movers
        .iter()
        .map(|mover| {
            mover
                .cells
                .front()
                .and_then(|&old_head| board.step(old_head, mover.direction, wrap))
        })
        .collect();
    let eating: Vec<bool> = heads
        .iter()
        .map(|head| head.is_some_and(|cell| foods.contains(&cell)))
        .collect();
    let is_body = |index: usize, cell: IVec2| {
        occupies_body(movers[index].cells, eating[index] || movers[index].grows, cell)
    };

    let steps = (0..movers.len())
        .map(|index| {
            let others = || (0..movers.len()).filter(move |&other| other != index);
            let Some(head) = heads[index] else {
                return VersusStep::Died(DeathCause::Wall);
            };
            if others().any(|other| heads[other] == Some(head)) {
                VersusStep::Died(DeathCause::HeadOn)
            } else if is_body(index, head) {
                VersusStep::Died(DeathCause::SelfBite)
            } else if others().any(|other| is_body(other, head)) {
                VersusStep::Died(DeathCause::OtherSnake)
            } else if meatballs.iter().zip(next_meatballs.iter()).any(|(before, after)| {
                collides_with_meatball(
                    before,
                    after,
                    movers[index].cells,
                    head,
                    eating[index] || movers[index].grows,
                )
            }) {
                VersusStep::Died(DeathCause::Meatball)
            } else if eating[index] {
                VersusStep::Ate(head)
            } else {
                VersusStep::Moved(head)
            }
        })
        .collect();

    (steps, next_meatballs)
}

/// Advance one solo snake alongside patrolling `meatballs`. Mutates `cells` only
/// on a survivable step while always committing `meatballs`' post-tick state.
pub(crate) fn step_snake_with_meatballs(
    board: Board,
    cells: &mut VecDeque<IVec2>,
    direction: Direction,
    foods: &[IVec2],
    meatballs: &mut [Meatball],
    wrap: bool,
) -> StepOutcome {
    let mover = [Mover { cells, direction, grows: false }];
    let (steps, next_meatballs) = resolve_step_with_meatballs(board, &mover, foods, meatballs, wrap);
    meatballs.copy_from_slice(&next_meatballs);
    match steps[0] {
        VersusStep::Moved(head) => {
            cells.push_front(head);
            cells.pop_back();
            StepOutcome::Moved
        }
        VersusStep::Ate(head) => {
            cells.push_front(head);
            StepOutcome::Ate(head)
        }
        VersusStep::Died(cause) => StepOutcome::Died(cause),
    }
}

#[cfg(test)]
#[path = "meatball_tests.rs"]
mod tests;
