//! Drawing a dog: the one writer of its body `Tilemap`.
//!
//! A dog's map is rewritten whole once per frame, after the frame's ticks, from its
//! cells, the match's play time and its death time. One writer means a tick that moves
//! the dog and the wag that animates its head can never race for the same tile.

use std::collections::VecDeque;

use engine_core::prelude::*;
use glam::IVec2;

use crate::board::Board;
use crate::constants::{GULP_CLIP_SECONDS, GULP_SECONDS_PER_PIECE};
use crate::gameplay::{gulp_clip, hurt_clip, piece_on, Piece};
use crate::spawning::clip_cell;
use crate::types::{Direction, Gulp};
use crate::wardrobe::{DogLook, WORN_LAYERS};

/// Rewrite `map` from `cells`, head first. A living dog's head and tail show their
/// clips' frames at `play_time`, so they wag; a dead dog's head plays its hurt from
/// `death_time`, facing the way its head piece faces, and holds the last frame, while
/// its tail and any bite going down it stop. A cell whose clip yields no frame keeps the tile it had
/// — unreachable with a sheet that declares every clip, which the tests hold. The map
/// is rewritten in place: a frame allocates nothing here.
pub(crate) fn retile_dog(
    board: Board,
    map: &mut Tilemap,
    sheet: &SpriteSheet,
    cells: &VecDeque<IVec2>,
    play_time: f32,
    death_time: Option<f32>,
    gulps: &[Gulp],
) {
    let slot_of = |cell: IVec2| board.tile_slot(cell);
    let shown = |index: usize| {
        let toward_head = index.checked_sub(1).map(|headward| cells[headward]);
        let piece = piece_on(board, toward_head, cells[index], cells.get(index + 1).copied())?;
        let gulp = toward_head.and_then(|headward| {
            let elapsed = seconds_into_gulp(index, death_time.unwrap_or(play_time), gulps)?;
            gulp_cell(sheet, piece, board.step_direction(cells[index], headward)?, elapsed)
        });
        if let Some(cell_index) = gulp {
            return Some(cell_index + 1);
        }
        let (clip, elapsed) = match (piece, death_time) {
            (Piece::Head(facing), Some(died)) => (hurt_clip(facing), play_time - died),
            (Piece::Tail(_), Some(_)) => (piece.clip(), 0.0),
            _ => (piece.clip(), play_time),
        };
        clip_cell(sheet, clip, elapsed).map(|cell_index| cell_index + 1)
    };

    // The fallbacks are read before the clear; empty, as they always are with a whole
    // sheet, the list never allocates.
    let kept: Vec<(usize, u32)> = (0..cells.len())
        .filter(|&index| shown(index).is_none())
        .filter_map(|index| {
            let slot = slot_of(cells[index]);
            map.tiles.get(slot).map(|&tile| (slot, tile))
        })
        .collect();
    map.tiles.fill(0);
    for (index, &cell) in cells.iter().enumerate() {
        if let (Some(tile), Some(slot)) = (shown(index), map.tiles.get_mut(slot_of(cell))) {
            *slot = tile;
        }
    }
    for (slot, tile) in kept {
        map.tiles[slot] = tile;
    }
}

/// Lay what a dog wears over its body: each of `maps` takes the body's tiles and one worn sheet, or
/// goes empty when there is none for it. Call it after the body's own tiles are written.
pub(crate) fn dress(world: &mut World, body: EntityId, maps: &[EntityId; WORN_LAYERS], look: &DogLook) {
    let Some(tiles) = world.get_mut::<Tilemap>(body).map(|map| std::mem::take(&mut map.tiles)) else {
        return;
    };
    for (index, &entity) in maps.iter().enumerate() {
        let Some(map) = world.get_mut::<Tilemap>(entity) else { continue };
        match look.worn.get(index) {
            Some(sheet) => {
                map.tileset = sheet.texture.id;
                map.tiles.clone_from(&tiles);
            }
            None => map.tiles.fill(0),
        }
    }
    if let Some(map) = world.get_mut::<Tilemap>(body) {
        map.tiles = tiles;
    }
}

/// How far into its `gulp_*` clip the piece at `index` is, or `None` while no bite is in it. The
/// piece a bite was eaten on starts at once, under the head until the dog moves on, and each piece
/// behind it a little later. The latest bite wins where two meet.
fn seconds_into_gulp(index: usize, now: f32, gulps: &[Gulp]) -> Option<f32> {
    gulps.iter().rev().find_map(|gulp| {
        let elapsed = now - gulp.eaten_at - index.checked_sub(gulp.start)? as f32 * GULP_SECONDS_PER_PIECE;
        (0.0..GULP_CLIP_SECONDS).contains(&elapsed).then_some(elapsed)
    })
}

/// The sheet cell `piece` shows `elapsed` seconds into a bite that comes from `toward_head`.
fn gulp_cell(sheet: &SpriteSheet, piece: Piece, toward_head: Direction, elapsed: f32) -> Option<u32> {
    let (name, forwards) = gulp_clip(piece, toward_head)?;
    let clip = sheet.clips.iter().find(|(clip, _)| clip == name).map(|(_, clip)| clip)?;
    let position = clip.position_at(elapsed)?;
    let shown = if forwards { position } else { clip.frame_indices.len() - 1 - position };
    clip.frame_indices.get(shown).copied()
}
