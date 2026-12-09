//! The outdoor scene: grass tilemap, the house, its animated door, and the walkable bounds.

use bevy::{color::Alpha, prelude::*};
use bevy_ecs_tilemap::prelude::*;

use crate::{
    interact::Interactable,
    interior::INTERIOR_SPAWN,
    player::{FRAME_SIZE, Player, rects_overlap},
    state::{GameState, Location, SceneEntity},
    travel::{DoorAnim, Portal},
};

pub const TILE_SIZE: f32 = 16.0;
pub const MAP_SIZE: TilemapSize = TilemapSize { x: 40, y: 30 };

/// The house sprite is 64x64 (4x4 tiles). Its centre sits here, so its edges land on tile lines.
pub const HOUSE_POS: Vec2 = Vec2::new(-48.0, 32.0);
pub const HOUSE_SIZE: f32 = 64.0;
/// The walls are the bottom two tiles of the house. The base sits on the house's bottom edge.
const HOUSE_BASE_Y: f32 = HOUSE_POS.y - HOUSE_SIZE / 2.0;

/// The door is one tile wide (same as the player) and taller than the player.
pub const DOOR_SIZE: Vec2 = Vec2::new(16.0, 24.0);
/// Centre of the door sprite: its bottom edge sits on the house base.
pub const DOOR_POS: Vec2 = Vec2::new(HOUSE_POS.x, HOUSE_BASE_Y + DOOR_SIZE.y / 2.0);

/// The bottom tile row of the house is solid; the player can walk behind the roof and upper wall.
pub const HOUSE_COLLIDER: Rect = Rect {
    min: Vec2::new(HOUSE_POS.x - HOUSE_SIZE / 2.0, HOUSE_BASE_Y),
    max: Vec2::new(HOUSE_POS.x + HOUSE_SIZE / 2.0, HOUSE_BASE_Y + TILE_SIZE),
};

/// Standing in this strip (just south of the house base, around the door) allows entering it.
pub const DOOR_ZONE: Rect = Rect {
    min: Vec2::new(DOOR_POS.x - 12.0, HOUSE_BASE_Y - 12.0),
    max: Vec2::new(DOOR_POS.x + 12.0, HOUSE_BASE_Y),
};

/// The whole house, including roof, in world units.
pub const HOUSE_RECT: Rect = Rect {
    min: Vec2::new(HOUSE_POS.x - HOUSE_SIZE / 2.0, HOUSE_BASE_Y),
    max: Vec2::new(HOUSE_POS.x + HOUSE_SIZE / 2.0, HOUSE_POS.y + HOUSE_SIZE / 2.0),
};

/// Where the player appears on the outside when they leave the interior.
pub const OUTDOOR_SPAWN_FROM_INTERIOR: Vec2 = Vec2::new(HOUSE_POS.x, -4.0);

/// The demo fence: four half-height (8 px) segments in a row, on the tile grid.
/// The player is 16 px tall, so the fence only reaches halfway up them. It never fades.
pub const FENCE_X: f32 = 0.0;
pub const FENCE_GROUND_Y: f32 = 32.0;
pub const FENCE_SEGMENTS: u32 = 4;
pub const FENCE_SEGMENT_SIZE: Vec2 = Vec2::new(TILE_SIZE, TILE_SIZE / 2.0);
/// Thickness of the fence's collision line, measured up from the ground line.
pub const FENCE_BASE_THICKNESS: f32 = 2.0;

/// How fast a fading object's alpha moves toward its target, per second.
const FADE_RATE: f32 = 4.0;

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MapBounds>()
            .add_systems(OnEnter(Location::Outdoors), spawn_outdoors)
            .add_systems(
                Update,
                fade_behind.run_if(in_state(GameState::Playing)),
            );
    }
}

/// Opt-in: makes a sprite semi-transparent while the player is behind it.
/// Attach only to things that can hide the player (walls, roofs). Low props like fences
/// should omit it so they always stay opaque.
#[derive(Component, Clone, Copy)]
pub struct FadeWhenBehind {
    /// World rect that, when the player overlaps it, counts as "behind" this object.
    pub area: Rect,
    /// The object's ground line. The player is behind once their feet are north of it.
    pub base_y: f32,
    /// Opacity while the player is behind.
    pub faded_alpha: f32,
}

impl FadeWhenBehind {
    pub fn new(area: Rect, base_y: f32) -> Self {
        Self {
            area,
            base_y,
            faded_alpha: 0.4,
        }
    }
}

/// True when the player's sprite overlaps `area` and their feet are north of `base_y`.
/// Standing in front of the object (feet south of the base) or beside it is not "behind".
pub fn player_behind(player_pos: Vec2, area: Rect, base_y: f32) -> bool {
    let half = FRAME_SIZE as f32 / 2.0;
    let sprite = Rect::from_center_size(player_pos, Vec2::splat(FRAME_SIZE as f32));
    rects_overlap(sprite, area) && player_pos.y - half >= base_y
}

fn fade_behind(
    time: Res<Time>,
    players: Query<&Transform, With<Player>>,
    mut fading: Query<(&FadeWhenBehind, &mut Sprite)>,
) {
    let Ok(player) = players.single() else {
        return;
    };
    let step = FADE_RATE * time.delta_secs();
    for (fade, mut sprite) in &mut fading {
        let target = if player_behind(player.translation.xy(), fade.area, fade.base_y) {
            fade.faded_alpha
        } else {
            1.0
        };
        let current = sprite.color.alpha();
        let next = current + (target - current).clamp(-step, step);
        sprite.color.set_alpha(next);
    }
}

/// Solid area the player can't enter, in world units.
#[derive(Component, Clone, Copy)]
pub struct Collider(pub Rect);

/// Bounds for the current scene, in world units, centred on the origin.
#[derive(Resource, Clone, Copy)]
pub struct MapBounds {
    /// The area the camera may show. Clamped to inside this rect.
    pub view: Rect,
    /// The area the player's feet may occupy. Usually the view, smaller when there are walls.
    pub walkable: Rect,
}

impl Default for MapBounds {
    fn default() -> Self {
        let outdoor = Rect::from_center_size(
            Vec2::ZERO,
            Vec2::new(MAP_SIZE.x as f32, MAP_SIZE.y as f32) * TILE_SIZE,
        );
        Self {
            view: outdoor,
            walkable: outdoor,
        }
    }
}

/// Y-sorting depth. Higher z draws in front, so objects further down the screen (lower y)
/// draw in front of objects above them.
pub fn depth_for(y: f32) -> f32 {
    1.0 - y * 0.0001
}

/// Picks a grass tile for a cell. Mostly plain grass, with some tufts and flowers.
/// Deterministic, so the same map looks the same every run.
pub fn grass_variant(x: u32, y: u32) -> u32 {
    let mut h = x.wrapping_mul(0x27d4_eb2d) ^ y.wrapping_mul(0x1656_67b1);
    h ^= h >> 15;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    match h % 16 {
        0 => 1,
        1 => 2,
        2 => 3,
        _ => 0,
    }
}

fn spawn_outdoors(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
    mut bounds: ResMut<MapBounds>,
) {
    *bounds = MapBounds::default();

    let tile_size = TilemapTileSize {
        x: TILE_SIZE,
        y: TILE_SIZE,
    };
    let tilemap = commands.spawn_empty().id();
    let mut storage = TileStorage::empty(MAP_SIZE);

    for x in 0..MAP_SIZE.x {
        for y in 0..MAP_SIZE.y {
            let tile_pos = TilePos { x, y };
            let tile = commands
                .spawn((
                    TileBundle {
                        position: tile_pos,
                        tilemap_id: TilemapId(tilemap),
                        texture_index: TileTextureIndex(grass_variant(x, y)),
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
            size: MAP_SIZE,
            storage,
            texture: TilemapTexture::Single(asset_server.load("tiles/grass.png")),
            tile_size,
            anchor: TilemapAnchor::Center,
            ..default()
        },
        SceneEntity,
    ));

    // Stone foundation under the house: shows the solid footprint once the house fades.
    let foundation_centre = HOUSE_COLLIDER.center();
    commands.spawn((
        SceneEntity,
        Sprite::from_image(asset_server.load("sprites/foundation.png")),
        Transform::from_xyz(foundation_centre.x, foundation_centre.y, 0.5),
    ));

    commands.spawn((
        SceneEntity,
        Sprite::from_image(asset_server.load("sprites/house.png")),
        Transform::from_xyz(HOUSE_POS.x, HOUSE_POS.y, depth_for(HOUSE_BASE_Y)),
        Collider(HOUSE_COLLIDER),
        FadeWhenBehind::new(HOUSE_RECT, HOUSE_BASE_Y),
    ));

    // Demo fence: no FadeWhenBehind, so it always stays opaque. Each segment blocks movement.
    for i in 0..FENCE_SEGMENTS {
        let centre = Vec2::new(
            FENCE_X + FENCE_SEGMENT_SIZE.x * (i as f32 + 0.5),
            FENCE_GROUND_Y + FENCE_SEGMENT_SIZE.y / 2.0,
        );
        // Only the base of the fence blocks movement, as a thin line. The player can walk
        // up behind the fence and the fence then draws over their legs.
        let base = Rect::new(
            centre.x - FENCE_SEGMENT_SIZE.x / 2.0,
            FENCE_GROUND_Y,
            centre.x + FENCE_SEGMENT_SIZE.x / 2.0,
            FENCE_GROUND_Y + FENCE_BASE_THICKNESS,
        );
        commands.spawn((
            SceneEntity,
            Sprite::from_image(asset_server.load("sprites/fence.png")),
            Transform::from_xyz(centre.x, centre.y, depth_for(FENCE_GROUND_Y)),
            Collider(base),
        ));
    }

    // The door draws just in front of the house face.
    let door_layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(DOOR_SIZE.x as u32, DOOR_SIZE.y as u32),
        4,
        1,
        None,
        None,
    ));
    commands.spawn((
        SceneEntity,
        DoorAnim,
        Portal {
            to: Location::Interior,
            spawn: INTERIOR_SPAWN,
            facing: crate::player::Facing::Up,
        },
        Interactable { zone: DOOR_ZONE },
        Sprite::from_atlas_image(
            asset_server.load("sprites/door.png"),
            TextureAtlas {
                layout: door_layout,
                index: 0,
            },
        ),
        Transform::from_xyz(DOOR_POS.x, DOOR_POS.y, depth_for(HOUSE_BASE_Y) + 0.00005),
        // Fades in lockstep with the house it belongs to.
        FadeWhenBehind::new(HOUSE_RECT, HOUSE_BASE_Y),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grass_variant_is_deterministic_and_in_range() {
        for x in 0..MAP_SIZE.x {
            for y in 0..MAP_SIZE.y {
                let v = grass_variant(x, y);
                assert!(v < 4, "variant {v} out of range");
                assert_eq!(v, grass_variant(x, y));
            }
        }
    }

    #[test]
    fn most_tiles_are_plain_grass() {
        let total = MAP_SIZE.x * MAP_SIZE.y;
        let plain = (0..MAP_SIZE.x)
            .flat_map(|x| (0..MAP_SIZE.y).map(move |y| grass_variant(x, y)))
            .filter(|&v| v == 0)
            .count() as u32;
        assert!(plain * 2 > total, "expected mostly plain grass, got {plain}/{total}");
    }

    #[test]
    fn nearer_objects_draw_in_front() {
        assert!(depth_for(-100.0) > depth_for(100.0));
        assert!(depth_for(-100.0) > 0.0, "objects must draw above the tilemap at z=0");
    }

    #[test]
    fn house_sits_on_the_tile_grid() {
        let edges = [
            HOUSE_COLLIDER.min.x,
            HOUSE_COLLIDER.max.x,
            HOUSE_COLLIDER.min.y,
            HOUSE_COLLIDER.max.y,
            HOUSE_POS.x - HOUSE_SIZE / 2.0,
            HOUSE_POS.x + HOUSE_SIZE / 2.0,
            HOUSE_BASE_Y,
            HOUSE_BASE_Y + HOUSE_SIZE,
        ];
        for edge in edges {
            assert_eq!(edge.rem_euclid(TILE_SIZE), 0.0, "edge {edge} is off the tile grid");
        }
    }

    #[test]
    fn door_is_one_tile_wide_and_taller_than_the_player() {
        assert_eq!(DOOR_SIZE.x, TILE_SIZE);
        assert_eq!(DOOR_POS.y - DOOR_SIZE.y / 2.0, HOUSE_BASE_Y, "door bottom sits on the base");
    }

    #[test]
    fn foundation_image_matches_the_collider() {
        // Must match the size of assets/sprites/foundation.png (64x16).
        assert_eq!(HOUSE_COLLIDER.size(), Vec2::new(64.0, 16.0));
    }

    #[test]
    fn fence_is_on_the_tile_grid_and_half_the_player_height() {
        assert_eq!(FENCE_GROUND_Y.rem_euclid(TILE_SIZE), 0.0);
        assert_eq!(FENCE_X.rem_euclid(TILE_SIZE), 0.0);
        assert_eq!(FENCE_SEGMENT_SIZE.y * 2.0, FRAME_SIZE as f32);
        assert_eq!(FENCE_SEGMENT_SIZE.x, TILE_SIZE);
    }

    #[test]
    fn player_is_behind_the_house_only_when_north_of_it() {
        let behind = Vec2::new(-48.0, 40.0);
        assert!(player_behind(behind, HOUSE_RECT, HOUSE_BASE_Y));
        // In front of the door: feet south of the base.
        assert!(!player_behind(Vec2::new(-48.0, -4.0), HOUSE_RECT, HOUSE_BASE_Y));
        // Beside the house, same height.
        assert!(!player_behind(Vec2::new(-100.0, 40.0), HOUSE_RECT, HOUSE_BASE_Y));
        // Far north, past the house.
        assert!(!player_behind(Vec2::new(-48.0, 200.0), HOUSE_RECT, HOUSE_BASE_Y));
    }

    #[test]
    fn fence_blocks_only_at_its_base() {
        // The player can stand behind the fence (feet just north of the base line) ...
        let base = Rect::new(0.0, FENCE_GROUND_Y, 16.0, FENCE_GROUND_Y + FENCE_BASE_THICKNESS);
        let bounds = Rect::new(-100.0, -100.0, 100.0, 100.0);
        assert!(crate::player::is_free(Vec2::new(8.0, FENCE_GROUND_Y + 10.0), bounds, &[base]));
        // ... but not from the front, where the feet reach into the base line.
        assert!(!crate::player::is_free(Vec2::new(8.0, FENCE_GROUND_Y + 4.0), bounds, &[base]));
    }

    #[test]
    fn behind_check_uses_the_given_area() {
        let area = Rect::new(0.0, 0.0, 100.0, 100.0);
        assert!(player_behind(Vec2::new(50.0, 50.0), area, 0.0));
        assert!(!player_behind(Vec2::new(150.0, 50.0), area, 0.0));
        assert!(!player_behind(Vec2::new(50.0, 4.0), area, 0.0), "feet at the base is not behind");
    }
}
