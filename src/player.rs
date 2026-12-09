//! The player character: movement, collision against the world, facing, and walk animation.

use bevy::prelude::*;
use leafwing_input_manager::prelude::ActionState;

use crate::{
    input::Action,
    interact::{PROMPT_OFFSET, Prompt},
    state::GameState,
    travel::{Travel, travel_idle},
    world::{Collider, MapBounds, depth_for},
};

const SPEED: f32 = 60.0; // world units per second (one tile is 16 units)
const WALK_FRAME_SECONDS: f32 = 0.15;
const SPAWN_POS: Vec2 = Vec2::new(0.0, -60.0);

/// The collision box sits at the character's feet, not its whole sprite.
const FEET_OFFSET: Vec2 = Vec2::new(0.0, -5.0);
const FEET_SIZE: Vec2 = Vec2::new(10.0, 6.0);

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::Playing), spawn_player)
            .add_systems(
                Update,
                (move_player, animate_player, sort_player)
                    .chain()
                    .run_if(in_state(GameState::Playing)),
            );
    }
}

#[derive(Component)]
pub struct Player;

#[derive(Component, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facing {
    #[default]
    Down,
    Up,
    Left,
    Right,
}

#[derive(Component)]
struct Walk {
    moving: bool,
    /// Toggles between walk frame A and B while moving.
    second_frame: bool,
    timer: Timer,
}

/// Columns in the player sheet: idle, walk A, walk B.
const COLUMNS: u32 = 3;
pub const FRAME_SIZE: u32 = 16;

fn spawn_player(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
    existing: Query<(), With<Player>>,
) {
    if !existing.is_empty() {
        return;
    }
    let layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::splat(FRAME_SIZE),
        COLUMNS,
        4,
        None,
        None,
    ));
    commands
        .spawn((
            Player,
            Facing::Down,
            Walk {
                moving: false,
                second_frame: false,
                timer: Timer::from_seconds(WALK_FRAME_SECONDS, TimerMode::Repeating),
            },
            Sprite::from_atlas_image(
                asset_server.load("sprites/player.png"),
                TextureAtlas { layout, index: 0 },
            ),
            Transform::from_xyz(SPAWN_POS.x, SPAWN_POS.y, depth_for(SPAWN_POS.y)),
        ))
        .with_child((
            Prompt,
            Text2d::new("E"),
            TextFont {
                font_size: 12.0,
                ..default()
            },
            Visibility::Hidden,
            Transform::from_xyz(PROMPT_OFFSET.x, PROMPT_OFFSET.y, 0.5),
        ));
}

/// Maps the held movement actions to a direction. Diagonals are not normalised here.
pub fn input_direction(input: &ActionState<Action>) -> Vec2 {
    let mut dir = Vec2::ZERO;
    if input.pressed(&Action::MoveUp) {
        dir.y += 1.0;
    }
    if input.pressed(&Action::MoveDown) {
        dir.y -= 1.0;
    }
    if input.pressed(&Action::MoveRight) {
        dir.x += 1.0;
    }
    if input.pressed(&Action::MoveLeft) {
        dir.x -= 1.0;
    }
    dir
}

/// Which way the character faces, taken from the dominant axis of the movement.
pub fn facing_for(dir: Vec2) -> Option<Facing> {
    if dir == Vec2::ZERO {
        None
    } else if dir.x.abs() > dir.y.abs() {
        Some(if dir.x > 0.0 { Facing::Right } else { Facing::Left })
    } else {
        Some(if dir.y > 0.0 { Facing::Up } else { Facing::Down })
    }
}

/// Row in the player sheet: down, up, left, right.
pub fn row_for(facing: Facing) -> u32 {
    match facing {
        Facing::Down => 0,
        Facing::Up => 1,
        Facing::Left => 2,
        Facing::Right => 3,
    }
}

/// Atlas index for a facing and walk state: idle when still, otherwise alternate A and B.
pub fn frame_index(facing: Facing, moving: bool, second_frame: bool) -> usize {
    let column = match (moving, second_frame) {
        (false, _) => 0,
        (true, false) => 1,
        (true, true) => 2,
    };
    (row_for(facing) * COLUMNS + column) as usize
}

/// True if two axis-aligned rectangles overlap. Touching edges do not count.
pub fn rects_overlap(a: Rect, b: Rect) -> bool {
    a.min.x < b.max.x && a.max.x > b.min.x && a.min.y < b.max.y && a.max.y > b.min.y
}

/// The feet box for a character whose origin is at `centre`.
pub fn feet_rect(centre: Vec2) -> Rect {
    Rect::from_center_size(centre + FEET_OFFSET, FEET_SIZE)
}

/// A position is free if the feet box is inside the map and touches no collider.
pub fn is_free(centre: Vec2, bounds: Rect, colliders: &[Rect]) -> bool {
    let feet = feet_rect(centre);
    let inside = feet.min.x >= bounds.min.x
        && feet.max.x <= bounds.max.x
        && feet.min.y >= bounds.min.y
        && feet.max.y <= bounds.max.y;
    inside && !colliders.iter().any(|&c| rects_overlap(feet, c))
}

fn move_player(
    time: Res<Time>,
    input: Res<ActionState<Action>>,
    travel: Res<Travel>,
    bounds: Res<MapBounds>,
    colliders: Query<&Collider>,
    mut players: Query<(&mut Transform, &mut Facing, &mut Walk), With<Player>>,
) {
    // Input is locked while a door opens or the screen fades.
    if !travel_idle(&travel) {
        for (_, _, mut walk) in &mut players {
            walk.moving = false;
        }
        return;
    }

    let blocked: Vec<Rect> = colliders.iter().map(|c| c.0).collect();
    let dir = input_direction(&input);
    let step = dir.normalize_or_zero() * SPEED * time.delta_secs();

    for (mut transform, mut facing, mut walk) in &mut players {
        if let Some(new_facing) = facing_for(dir) {
            *facing = new_facing;
        }

        // Move each axis separately so the player slides along walls.
        let start = transform.translation.xy();
        let mut pos = start;
        let try_x = pos + Vec2::new(step.x, 0.0);
        if is_free(try_x, bounds.walkable, &blocked) {
            pos = try_x;
        }
        let try_y = pos + Vec2::new(0.0, step.y);
        if is_free(try_y, bounds.walkable, &blocked) {
            pos = try_y;
        }

        // Snap to whole world units: one unit is one pixel at the camera's zoom.
        pos = pos.round();
        transform.translation.x = pos.x;
        transform.translation.y = pos.y;
        walk.moving = pos != start;
    }
}

fn animate_player(
    time: Res<Time>,
    mut players: Query<(&Facing, &mut Walk, &mut Sprite), With<Player>>,
) {
    for (facing, mut walk, mut sprite) in &mut players {
        if walk.moving {
            walk.timer.tick(time.delta());
            if walk.timer.just_finished() {
                walk.second_frame = !walk.second_frame;
            }
        } else {
            walk.timer.reset();
            walk.second_frame = false;
        }
        if let Some(atlas) = sprite.texture_atlas.as_mut() {
            atlas.index = frame_index(*facing, walk.moving, walk.second_frame);
        }
    }
}

/// Keeps the player's draw order correct relative to the house and other objects.
fn sort_player(mut players: Query<&mut Transform, With<Player>>) {
    for mut transform in &mut players {
        transform.translation.z = depth_for(transform.translation.y - 8.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facing_follows_dominant_axis() {
        assert_eq!(facing_for(Vec2::new(1.0, 0.2)), Some(Facing::Right));
        assert_eq!(facing_for(Vec2::new(-1.0, 0.0)), Some(Facing::Left));
        assert_eq!(facing_for(Vec2::new(0.0, 1.0)), Some(Facing::Up));
        assert_eq!(facing_for(Vec2::new(0.0, -1.0)), Some(Facing::Down));
        assert_eq!(facing_for(Vec2::ZERO), None);
    }

    #[test]
    fn frame_index_selects_row_and_column() {
        assert_eq!(frame_index(Facing::Down, false, false), 0);
        assert_eq!(frame_index(Facing::Down, true, false), 1);
        assert_eq!(frame_index(Facing::Down, true, true), 2);
        assert_eq!(frame_index(Facing::Right, false, true), 9); // row 3, idle column
        assert_eq!(frame_index(Facing::Left, true, true), 8); // row 2, walk B
    }

    #[test]
    fn overlap_ignores_touching_edges() {
        let a = Rect::new(0.0, 0.0, 10.0, 10.0);
        assert!(rects_overlap(a, Rect::new(5.0, 5.0, 15.0, 15.0)));
        assert!(!rects_overlap(a, Rect::new(10.0, 0.0, 20.0, 10.0)));
        assert!(!rects_overlap(a, Rect::new(20.0, 20.0, 30.0, 30.0)));
    }

    #[test]
    fn blocked_by_collider_and_map_edge() {
        let bounds = Rect::new(-100.0, -100.0, 100.0, 100.0);
        let wall = Rect::new(0.0, -50.0, 20.0, 50.0);
        // Standing well clear of everything is free.
        assert!(is_free(Vec2::new(-50.0, 0.0), bounds, &[wall]));
        // Feet inside the wall are blocked.
        assert!(!is_free(Vec2::new(10.0, 0.0), bounds, &[wall]));
        // Feet past the map edge (feet top sits 2 units below the origin) are blocked.
        assert!(!is_free(Vec2::new(0.0, 103.0), bounds, &[wall]));
        assert!(is_free(Vec2::new(0.0, 99.0), bounds, &[wall]));
    }
}
