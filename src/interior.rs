//! The interior room: a small tiled room with walls and a doormat that leads back outside.

use bevy::prelude::*;
use bevy_ecs_tilemap::prelude::*;

use crate::{
    interact::Interactable,
    state::{Location, SceneEntity},
    travel::Portal,
    world::{MapBounds, OUTDOOR_SPAWN_FROM_INTERIOR, TILE_SIZE},
};

pub const ROOM_SIZE: TilemapSize = TilemapSize { x: 14, y: 10 };
/// Where the player appears when they walk in through the door.
pub const INTERIOR_SPAWN: Vec2 = Vec2::new(0.0, -40.0);

/// Floor area the player may walk on: inside the walls, in world units.
const WALKABLE: Rect = Rect {
    min: Vec2::new(-96.0, -64.0),
    max: Vec2::new(96.0, 48.0),
};

/// The whole room in world units, used for camera limits.
const ROOM_RECT: Rect = Rect {
    min: Vec2::new(-112.0, -80.0),
    max: Vec2::new(112.0, 80.0),
};

/// Doormat sits on the bottom floor row, centred.
const MAT_POS: Vec2 = Vec2::new(0.0, -56.0);
/// Standing in front of the mat (on the floor row above it) lets the player leave.
const MAT_ZONE: Rect = Rect {
    min: Vec2::new(-16.0, -64.0),
    max: Vec2::new(16.0, -48.0),
};

/// Atlas indices in `tiles/interior.png`.
const FLOOR_A: u32 = 0;
const FLOOR_B: u32 = 1;
const WALL_TOP: u32 = 2;
const WALL_BASE: u32 = 3;

pub struct InteriorPlugin;

impl Plugin for InteriorPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(Location::Interior), spawn_interior)
            .add_systems(OnExit(Location::Interior), reset_clear_colour);
    }
}

/// Tile for a room cell: solid walls around the edge, a wall block along the top,
/// and two floor variants inside.
pub fn room_tile(x: u32, y: u32) -> u32 {
    let (w, h) = (ROOM_SIZE.x, ROOM_SIZE.y);
    if y == h - 1 {
        WALL_TOP
    } else if y == h - 2 || x == 0 || x == w - 1 || y == 0 {
        WALL_BASE
    } else if (x + y).is_multiple_of(2) {
        FLOOR_A
    } else {
        FLOOR_B
    }
}

fn spawn_interior(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut bounds: ResMut<MapBounds>,
    mut clear: ResMut<ClearColor>,
) {
    bounds.view = ROOM_RECT;
    bounds.walkable = WALKABLE;
    *clear = ClearColor(Color::srgb(0.05, 0.04, 0.06));

    let tile_size = TilemapTileSize {
        x: TILE_SIZE,
        y: TILE_SIZE,
    };
    let tilemap = commands.spawn_empty().id();
    let mut storage = TileStorage::empty(ROOM_SIZE);

    for x in 0..ROOM_SIZE.x {
        for y in 0..ROOM_SIZE.y {
            let tile_pos = TilePos { x, y };
            let tile = commands
                .spawn((
                    TileBundle {
                        position: tile_pos,
                        tilemap_id: TilemapId(tilemap),
                        texture_index: TileTextureIndex(room_tile(x, y)),
                        ..default()
                    },
                    SceneEntity,
                ))
                .id();
            storage.set(&tile_pos, tile);
        }
    }

    commands.entity(tilemap).insert((
        TilemapBundle {
            grid_size: tile_size.into(),
            map_type: TilemapType::default(),
            size: ROOM_SIZE,
            storage,
            texture: TilemapTexture::Single(asset_server.load("tiles/interior.png")),
            tile_size,
            anchor: TilemapAnchor::Center,
            ..default()
        },
        SceneEntity,
    ));

    commands.spawn((
        SceneEntity,
        Sprite::from_image(asset_server.load("sprites/mat.png")),
        Transform::from_xyz(MAT_POS.x, MAT_POS.y, 0.5),
        Portal {
            to: Location::Outdoors,
            spawn: OUTDOOR_SPAWN_FROM_INTERIOR,
            facing: crate::player::Facing::Down,
        },
        Interactable { zone: MAT_ZONE },
    ));
}

fn reset_clear_colour(mut clear: ResMut<ClearColor>) {
    *clear = ClearColor::default();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::is_free;

    #[test]
    fn walls_surround_the_floor() {
        for x in 0..ROOM_SIZE.x {
            assert_ne!(room_tile(x, 0), FLOOR_A);
            assert_ne!(room_tile(x, ROOM_SIZE.y - 1), FLOOR_A);
        }
        for y in 0..ROOM_SIZE.y {
            assert_ne!(room_tile(0, y), FLOOR_A);
            assert_ne!(room_tile(ROOM_SIZE.x - 1, y), FLOOR_A);
        }
        assert!(matches!(room_tile(5, 5), FLOOR_A | FLOOR_B));
    }

    #[test]
    fn walkable_area_excludes_walls() {
        // Feet on the wall base row (just below the walkable floor) must be refused.
        assert!(!is_free(Vec2::new(0.0, -66.0), WALKABLE, &[]));
        // Feet on the top wall are refused too.
        assert!(!is_free(Vec2::new(0.0, 56.0), WALKABLE, &[]));
        // The spawn point is free.
        assert!(is_free(INTERIOR_SPAWN, WALKABLE, &[]));
    }

    #[test]
    fn mat_is_reachable_from_the_floor() {
        let feet = crate::player::feet_rect(Vec2::new(0.0, MAT_ZONE.min.y + 8.0));
        assert!(crate::player::rects_overlap(feet, MAT_ZONE));
        assert!(is_free(Vec2::new(0.0, MAT_ZONE.min.y + 8.0), WALKABLE, &[]));
    }
}
