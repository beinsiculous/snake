//! The party's rules, with no engine in them: up to eight dogs, and the last one running wins.
//!
//! Every tick resolves all dogs at once from the board as it stood ([`resolve_step`]), so no
//! dog is moved, or saved, for having a lower number.

use std::collections::VecDeque;

use engine_core::prelude::{ChaosMode, MAX_PARTY_SEATS};
use glam::IVec2;

use crate::board::Board;
use crate::constants::{INPUT_QUEUE_CAP, START_LENGTH};
use crate::gameplay::{
    carry_gulps, next_direction, resolve_step_with_meatballs, snack_for, spawn_meatballs, starting_body,
    tick_interval, walls_wrap, Meatball, Mover, Snack, VersusStep, ACTIVE_MEATBALL_COUNT,
};
use crate::types::{Direction, Gulp};

pub(crate) const BOARD: Board = Board::PARTY;
/// The wait before the dogs run, to find your own.
pub(crate) const READY_SECONDS: f32 = 3.0;
/// The versus step, a little slower: a phone's picture arrives late.
const STEP_SLOWDOWN: f32 = 1.15;
/// From here on every dog grows, so the room runs out even for dogs who never eat or meet.
pub(crate) const PARTY_GROWTH_AFTER_SECONDS: f32 = 60.0;
const STEPS_PER_GROWTH: u32 = 5;

/// Where dogs start, in pairs half a turn apart so both of a pair have the same room. No two
/// share a row, so nobody starts head to head.
const START_ROWS: [i32; MAX_PARTY_SEATS / 2] = [6, 11, 1, 16];
const START_COL: i32 = 5;

/// The head and heading of start `slot`.
pub(crate) fn start(slot: usize) -> (IVec2, Direction) {
    let left = IVec2::new(START_COL, START_ROWS[slot / 2]);
    if slot.is_multiple_of(2) {
        (left, Direction::Right)
    } else {
        (IVec2::new(BOARD.cols - 1 - left.x, BOARD.rows - 1 - left.y), Direction::Left)
    }
}

/// The start of dog `index` of `count`. The seats turn by one each match and the starts by a
/// pair, so a small party sees them all and two dogs always have the same room.
fn start_slot(index: usize, count: usize, match_number: u32) -> usize {
    let turn = match_number as usize % (MAX_PARTY_SEATS * count);
    ((index + turn) % count + 2 * turn) % MAX_PARTY_SEATS
}

#[derive(Debug, Clone)]
pub(crate) struct PartyDog {
    pub(crate) seat: usize,
    /// Head first. Empty once the dog is out: it leaves the board to the others.
    pub(crate) cells: VecDeque<IVec2>,
    pub(crate) direction: Direction,
    pub(crate) turns: VecDeque<Direction>,
    /// How long it is, or was when it went out.
    pub(crate) length: usize,
    /// The bites still going down it.
    pub(crate) gulps: Vec<Gulp>,
}

impl PartyDog {
    pub(crate) fn is_running(&self) -> bool {
        !self.cells.is_empty()
    }

    /// Keep a turn for a coming tick, unless it repeats the last one or too many wait.
    pub(crate) fn buffer(&mut self, turn: Direction) {
        if self.is_running() && self.turns.len() < INPUT_QUEUE_CAP && self.turns.back() != Some(&turn) {
            self.turns.push_back(turn);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PartySnack {
    pub(crate) cell: IVec2,
    pub(crate) snack: Snack,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum PartyEvent {
    Turned { dog: usize },
    Ate { dog: usize, snack: PartySnack },
    /// Out, with its head last seen here.
    Out { dog: usize, head: IVec2 },
}

/// One match.
#[derive(Debug, Clone)]
pub(crate) struct Party {
    pub(crate) dogs: Vec<PartyDog>,
    pub(crate) snacks: Vec<PartySnack>,
    pub(crate) meatballs: Vec<Meatball>,
    /// The seats that won, once the match is over: one, or none when the last dogs fell together.
    pub(crate) winners: Option<Vec<usize>>,
    chaos: ChaosMode,
    seconds: f32,
    until_step: f32,
    steps: u32,
    eaten: u32,
    seed: u32,
}

impl Party {
    /// A match between `seats`. `match_number` turns who starts where, and places the snacks.
    pub(crate) fn new(seats: &[usize], chaos: ChaosMode, match_number: u32) -> Self {
        let dogs: Vec<PartyDog> = seats
            .iter()
            .enumerate()
            .map(|(index, &seat)| {
                let (head, direction) = start(start_slot(index, seats.len(), match_number));
                let cells = starting_body(head, direction, START_LENGTH).into();
                PartyDog { seat, cells, direction, turns: VecDeque::new(), length: START_LENGTH, gulps: Vec::new() }
            })
            .collect();
        let occupied: Vec<IVec2> = dogs
            .iter()
            .flat_map(|dog| dog.cells.iter().copied())
            .collect();
        let meatballs = spawn_meatballs(BOARD, &occupied, ACTIVE_MEATBALL_COUNT);
        let mut party = Self {
            dogs,
            snacks: Vec::new(),
            meatballs,
            winners: None,
            chaos,
            seconds: 0.0,
            until_step: 0.0,
            steps: 0,
            eaten: 0,
            seed: match_number.wrapping_mul(7919),
        };
        party.lay_snacks();
        party
    }

    /// Seconds until the dogs run, or `None` once they do.
    pub(crate) fn ready_in(&self) -> Option<f32> {
        (self.seconds < READY_SECONDS).then_some(READY_SECONDS - self.seconds)
    }

    /// Play `seconds` on. `gone` are seats nobody holds any more: their dogs go out.
    pub(crate) fn step(&mut self, seconds: f32, gone: &[usize]) -> Vec<PartyEvent> {
        let mut events = Vec::new();
        if self.winners.is_some() {
            return events;
        }
        for index in 0..self.dogs.len() {
            if gone.contains(&self.dogs[index].seat) {
                self.send_out(index, &mut events);
            }
        }
        self.judge();
        let was_ready = self.seconds >= READY_SECONDS;
        self.seconds += seconds;
        if !was_ready {
            return events;
        }
        self.until_step -= seconds;
        while self.until_step <= 0.0 && self.winners.is_none() {
            let step_time = self.seconds + self.until_step;
            self.until_step += tick_interval(self.chaos, self.eaten) * STEP_SLOWDOWN;
            self.advance(step_time, &mut events);
            self.judge();
        }
        events
    }

    /// Whether every dog keeps its tail on the coming step.
    fn growing(&self) -> bool {
        self.seconds >= PARTY_GROWTH_AFTER_SECONDS + READY_SECONDS && self.steps.is_multiple_of(STEPS_PER_GROWTH)
    }

    /// One grid step, due at `step_time` on the match's clock.
    fn advance(&mut self, step_time: f32, events: &mut Vec<PartyEvent>) {
        self.steps += 1;
        let grows = self.growing();
        let running: Vec<usize> = (0..self.dogs.len()).filter(|&index| self.dogs[index].is_running()).collect();
        for &index in &running {
            let dog = &mut self.dogs[index];
            let before = dog.direction;
            dog.direction = next_direction(before, &mut dog.turns);
            if dog.direction != before {
                events.push(PartyEvent::Turned { dog: index });
            }
        }
        let food: Vec<IVec2> = self.snacks.iter().map(|snack| snack.cell).collect();
        let movers: Vec<Mover> = running
            .iter()
            .map(|&index| Mover { cells: &self.dogs[index].cells, direction: self.dogs[index].direction, grows })
            .collect();
        let (steps, next_meatballs) =
            resolve_step_with_meatballs(BOARD, &movers, &food, &self.meatballs, walls_wrap(self.chaos));
        self.meatballs = next_meatballs;

        for (&index, step) in running.iter().zip(steps) {
            match step {
                VersusStep::Moved(head) => {
                    self.dogs[index].cells.push_front(head);
                    if !grows {
                        self.dogs[index].cells.pop_back();
                    }
                }
                VersusStep::Ate(head) => {
                    self.dogs[index].cells.push_front(head);
                    self.eaten += 1;
                    if let Some(place) = self.snacks.iter().position(|snack| snack.cell == head) {
                        events.push(PartyEvent::Ate { dog: index, snack: self.snacks.swap_remove(place) });
                    }
                }
                VersusStep::Died(_) => self.send_out(index, events),
            }
            let dog = &mut self.dogs[index];
            if dog.is_running() {
                dog.length = dog.cells.len();
                carry_gulps(&mut dog.gulps, dog.length);
                if matches!(step, VersusStep::Ate(_)) {
                    dog.gulps.push(Gulp { start: 0, eaten_at: step_time });
                }
            }
        }
        self.lay_snacks();
    }

    fn send_out(&mut self, index: usize, events: &mut Vec<PartyEvent>) {
        if let Some(&head) = self.dogs[index].cells.front() {
            self.dogs[index].cells.clear();
            self.dogs[index].turns.clear();
            self.dogs[index].gulps.clear();
            events.push(PartyEvent::Out { dog: index, head });
        }
    }

    fn judge(&mut self) {
        let running: Vec<usize> = self.dogs.iter().filter(|dog| dog.is_running()).map(|dog| dog.seat).collect();
        if running.len() < 2 {
            self.winners = Some(running);
        }
    }

    /// A snack for every two dogs still running, and never fewer than two; the open-walled modes
    /// lay twice as many.
    fn snacks_wanted(&self) -> usize {
        let running = self.dogs.iter().filter(|dog| dog.is_running()).count();
        let wanted = (running / 2).max(2);
        if self.chaos.is_ridiculous() { wanted * 2 } else { wanted }
    }

    fn lay_snacks(&mut self) {
        while self.snacks.len() < self.snacks_wanted() {
            self.seed = self.seed.wrapping_add(1);
            let taken: Vec<IVec2> = self
                .dogs
                .iter()
                .flat_map(|dog| dog.cells.iter().copied())
                .chain(self.snacks.iter().map(|snack| snack.cell))
                .chain(self.meatballs.iter().map(|meatball| meatball.cell))
                .collect();
            let Some(cell) = BOARD.place_food(&taken, self.seed) else { return };
            self.snacks.push(PartySnack { cell, snack: snack_for(self.seed) });
        }
    }
}

#[cfg(test)]
#[path = "rules_tests.rs"]
mod tests;
