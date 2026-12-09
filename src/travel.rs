//! Moving between locations: portals, the door animation, and the fade in between.
//!
//! Sequence after pressing E on a portal: door opens (if it has `DoorAnim`) → fade to black →
//! switch location and move the player → fade back in. Input is locked until it finishes.

use bevy::prelude::*;

use crate::{
    interact::Interact,
    player::{Facing, Player},
    state::{GameState, Location},
    world::depth_for,
};

/// Seconds per door frame. The door has 4 frames, so the opening takes `OPEN_SECS`.
const DOOR_FRAME_SECS: f32 = 0.1;
const OPEN_SECS: f32 = 0.4;
const FADE_SECS: f32 = 0.35;

/// Where a portal sends the player and how they arrive.
#[derive(Component, Clone, Copy, Debug)]
pub struct Portal {
    pub to: Location,
    pub spawn: Vec2,
    pub facing: Facing,
}

/// Marks a portal whose entity has an animated door sprite (4 frames, closed to open).
#[derive(Component)]
pub struct DoorAnim;

#[derive(Resource, Clone, Copy, Debug, Default)]
pub enum Travel {
    #[default]
    Idle,
    Opening {
        door: Entity,
        portal: Portal,
        elapsed: f32,
    },
    /// `out` true: fading to black, then switching location. False: fading back in.
    Fading {
        portal: Portal,
        elapsed: f32,
        out: bool,
    },
}

/// True when no travel is in progress, so the player can act.
pub fn travel_idle(travel: &Travel) -> bool {
    matches!(travel, Travel::Idle)
}

/// Door sprite frame for a time since the door started opening. Stops on the last frame.
pub fn door_frame(elapsed: f32) -> usize {
    ((elapsed / DOOR_FRAME_SECS) as usize).min(3)
}

/// Black overlay opacity for a fade. `out` fades to black, otherwise fades back in.
pub fn fade_alpha(elapsed: f32, out: bool) -> f32 {
    let progress = (elapsed / FADE_SECS).clamp(0.0, 1.0);
    if out { progress } else { 1.0 - progress }
}

pub struct TravelPlugin;

impl Plugin for TravelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Travel>()
            .add_systems(Startup, spawn_fade_overlay)
            .add_systems(
                Update,
                (start_travel, advance_travel)
                    .chain()
                    .run_if(in_state(GameState::Playing)),
            );
    }
}

/// Full-screen black overlay used for fades. Hidden except during travel.
#[derive(Component)]
struct FadeOverlay;

fn spawn_fade_overlay(mut commands: Commands) {
    commands.spawn((
        FadeOverlay,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            top: Val::Px(0.0),
            bottom: Val::Px(0.0),
            ..default()
        },
        BackgroundColor(Color::NONE),
        GlobalZIndex(100),
        Visibility::Hidden,
    ));
}

fn start_travel(
    mut interactions: MessageReader<Interact>,
    mut travel: ResMut<Travel>,
    portals: Query<(&Portal, Has<DoorAnim>)>,
) {
    for Interact(entity) in interactions.read() {
        if !travel_idle(&travel) {
            break;
        }
        let Ok((portal, has_door)) = portals.get(*entity) else {
            continue;
        };
        *travel = if has_door {
            Travel::Opening {
                door: *entity,
                portal: *portal,
                elapsed: 0.0,
            }
        } else {
            Travel::Fading {
                portal: *portal,
                elapsed: 0.0,
                out: true,
            }
        };
    }
}

fn advance_travel(
    time: Res<Time>,
    mut travel: ResMut<Travel>,
    mut next_location: ResMut<NextState<Location>>,
    mut doors: Query<&mut Sprite>,
    mut players: Query<(&mut Transform, &mut Facing), With<Player>>,
    mut overlays: Query<(&mut Visibility, &mut BackgroundColor), With<FadeOverlay>>,
) {
    let dt = time.delta_secs();
    let mut alpha = None;

    *travel = match *travel {
        Travel::Idle => Travel::Idle,
        Travel::Opening {
            door,
            portal,
            elapsed,
        } => {
            let elapsed = elapsed + dt;
            if let Ok(mut sprite) = doors.get_mut(door)
                && let Some(atlas) = sprite.texture_atlas.as_mut()
            {
                atlas.index = door_frame(elapsed);
            }
            if elapsed >= OPEN_SECS {
                Travel::Fading {
                    portal,
                    elapsed: 0.0,
                    out: true,
                }
            } else {
                Travel::Opening {
                    door,
                    portal,
                    elapsed,
                }
            }
        }
        Travel::Fading {
            portal,
            elapsed,
            out,
        } => {
            let elapsed = elapsed + dt;
            alpha = Some(fade_alpha(elapsed, out));
            if elapsed < FADE_SECS {
                Travel::Fading {
                    portal,
                    elapsed,
                    out,
                }
            } else if out {
                // Screen is fully black: switch scene and place the player at the destination.
                next_location.set(portal.to);
                for (mut transform, mut facing) in &mut players {
                    transform.translation.x = portal.spawn.x.round();
                    transform.translation.y = portal.spawn.y.round();
                    transform.translation.z = depth_for(portal.spawn.y - 8.0);
                    *facing = portal.facing;
                }
                Travel::Fading {
                    portal,
                    elapsed: 0.0,
                    out: false,
                }
            } else {
                Travel::Idle
            }
        }
    };

    for (mut visibility, mut colour) in &mut overlays {
        match alpha {
            Some(a) => {
                *visibility = Visibility::Visible;
                colour.0 = Color::srgba(0.0, 0.0, 0.0, a);
            }
            None => *visibility = Visibility::Hidden,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn door_frames_advance_then_hold_on_the_last() {
        assert_eq!(door_frame(0.0), 0);
        assert_eq!(door_frame(0.15), 1);
        assert_eq!(door_frame(0.25), 2);
        assert_eq!(door_frame(0.35), 3);
        assert_eq!(door_frame(10.0), 3);
    }

    #[test]
    fn door_finishes_opening_within_open_time() {
        assert_eq!(door_frame(OPEN_SECS - 0.01), 3);
    }

    #[test]
    fn fade_goes_out_then_back_in() {
        assert_eq!(fade_alpha(0.0, true), 0.0);
        assert_eq!(fade_alpha(FADE_SECS, true), 1.0);
        assert_eq!(fade_alpha(0.0, false), 1.0);
        assert_eq!(fade_alpha(FADE_SECS, false), 0.0);
        assert_eq!(fade_alpha(99.0, true), 1.0, "alpha stays in range");
    }

    #[test]
    fn only_idle_allows_actions() {
        assert!(travel_idle(&Travel::Idle));
        let portal = Portal {
            to: Location::Interior,
            spawn: Vec2::ZERO,
            facing: Facing::Up,
        };
        assert!(!travel_idle(&Travel::Fading {
            portal,
            elapsed: 0.0,
            out: true,
        }));
    }
}
