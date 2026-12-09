//! Top-down camera: a fixed-height view that follows the player and stops at the map edges.

use bevy::{camera::ScalingMode, prelude::*, window::PrimaryWindow};

use crate::{player::Player, state::GameState, world::MapBounds};

/// World units visible from top to bottom. At 720p this is 4 screen pixels per unit.
const VIEW_HEIGHT: f32 = 180.0;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_camera).add_systems(
            Update,
            follow_player.run_if(in_state(GameState::Playing)),
        );
    }
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical {
                viewport_height: VIEW_HEIGHT,
            },
            ..OrthographicProjection::default_2d()
        }),
    ));
}

/// Keeps `target` within the map when the map is larger than the view.
/// If the view is at least as big as the map on this axis, the camera stays centred.
pub fn clamp_axis(target: f32, map_half: f32, view_half: f32) -> f32 {
    if view_half >= map_half {
        0.0
    } else {
        target.clamp(-(map_half - view_half), map_half - view_half)
    }
}

fn follow_player(
    bounds: Res<MapBounds>,
    windows: Query<&Window, With<PrimaryWindow>>,
    players: Query<&Transform, (With<Player>, Without<Camera2d>)>,
    mut cameras: Query<&mut Transform, With<Camera2d>>,
) {
    let (Ok(window), Ok(player)) = (windows.single(), players.single()) else {
        return;
    };
    let Ok(mut camera) = cameras.single_mut() else {
        return;
    };

    let view_half_h = VIEW_HEIGHT / 2.0;
    let aspect = window.width() / window.height().max(1.0);
    let view_half_w = view_half_h * aspect;
    let map_half = bounds.view.half_size();

    let x = clamp_axis(player.translation.x, map_half.x, view_half_w);
    let y = clamp_axis(player.translation.y, map_half.y, view_half_h);

    // Snap to whole world units so the pixel art stays crisp.
    camera.translation.x = x.round();
    camera.translation.y = y.round();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_inside_the_map() {
        assert_eq!(clamp_axis(50.0, 320.0, 160.0), 50.0);
    }

    #[test]
    fn stops_at_map_edges() {
        assert_eq!(clamp_axis(300.0, 320.0, 160.0), 160.0);
        assert_eq!(clamp_axis(-300.0, 320.0, 160.0), -160.0);
    }

    #[test]
    fn centres_when_view_covers_map() {
        assert_eq!(clamp_axis(50.0, 80.0, 160.0), 0.0);
    }
}
