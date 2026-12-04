//! Where a world position is in a view: the tile of the view's integer zoom
//! that holds it, and the position in that tile's units.

use mln_plugin::{TileId, View};

/// The size of a tile in its own units.
const EXTENT: f64 = 8192.0;

/// A world position in the tile of the view's integer zoom that holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Anchor {
    zoom: u32,
    column: u32,
    row: u32,
    /// The position, in the tile's units from its top left corner.
    pub(crate) origin: [f32; 2],
    /// The tile units of one world unit.
    pub(crate) scale: f32,
}

impl Anchor {
    /// The anchor of `world`, Web Mercator world units, at `integer_zoom`.
    pub(crate) fn new(integer_zoom: u8, world: [f64; 2]) -> Self {
        let zoom = u32::from(integer_zoom);
        let tiles = f64::from(1u32 << zoom);
        let (x, y) = (world[0] * tiles, world[1] * tiles);
        let last = tiles as u32 - 1;
        let (column, row) = ((x.max(0.0) as u32).min(last), (y.max(0.0) as u32).min(last));
        Self {
            zoom,
            column,
            row,
            origin: [
                ((x - f64::from(column)) * EXTENT) as f32,
                ((y - f64::from(row)) * EXTENT) as f32,
            ],
            scale: (tiles * EXTENT) as f32,
        }
    }

    /// The anchor's tile in the world copy `wrap`.
    pub(crate) fn tile(&self, wrap: i32) -> TileId {
        TileId::unwrapped(wrap, self.zoom, self.column, self.row)
    }
}

/// The world copies to draw in: those the view shows, and the next ones beyond
/// them.
pub(crate) fn wraps(view: View<'_>) -> Vec<i32> {
    if view.info().world_wraps
        && let Ok(copies) = view.world_copies()
        && let (Some(&first), Some(&last)) = (copies.iter().min(), copies.iter().max())
    {
        return (i32::from(first) - 1..=i32::from(last) + 1).collect();
    }
    vec![0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_anchor_is_the_position_in_the_tile_that_holds_it() {
        let anchor = Anchor::new(3, [0.3125, 0.5]);
        assert_eq!(TileId::unwrapped(0, 3, 2, 4), anchor.tile(0));
        assert_eq!([4096.0, 0.0], anchor.origin);
        assert_eq!(8.0 * 8192.0, anchor.scale);
    }

    #[test]
    fn the_anchor_of_a_wrap_is_in_that_world_copy() {
        assert_eq!(
            TileId::unwrapped(-1, 3, 2, 4),
            Anchor::new(3, [0.3125, 0.5]).tile(-1)
        );
    }

    #[test]
    fn the_far_edges_of_the_world_stay_in_the_last_tile() {
        let anchor = Anchor::new(2, [1.0, 1.0]);
        assert_eq!(TileId::unwrapped(0, 2, 3, 3), anchor.tile(0));
        assert_eq!([8192.0, 8192.0], anchor.origin);
    }
}
