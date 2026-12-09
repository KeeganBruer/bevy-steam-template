//! Generic "press E to interact" support. Anything with an `Interactable` zone can be used:
//! doors, mats, signs, chests, NPCs.

use bevy::prelude::*;
use leafwing_input_manager::prelude::ActionState;

use crate::{
    input::Action,
    player::{Player, feet_rect, rects_overlap},
    state::GameState,
    travel::{Travel, travel_idle},
    world::TILE_SIZE,
};

/// A world-space trigger area. The player must stand inside it (by their feet) and press E.
#[derive(Component, Clone, Copy)]
pub struct Interactable {
    pub zone: Rect,
}

/// Sent when the player presses E next to an interactable.
#[derive(Message, Clone, Copy)]
pub struct Interact(pub Entity);

/// The "E" prompt above the player. Spawned as a child of the player.
#[derive(Component)]
pub struct Prompt;

/// The interactable the player is currently standing in, if any.
#[derive(Resource, Default)]
struct Nearby(Option<Entity>);

pub struct InteractPlugin;

impl Plugin for InteractPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Interact>()
            .init_resource::<Nearby>()
            .add_systems(
                Update,
                (find_nearby, show_prompt, press_interact)
                    .chain()
                    .run_if(in_state(GameState::Playing)),
            );
    }
}

/// Picks the interactable whose zone contains the player's feet. Nothing is nearby mid-travel.
fn find_nearby(
    travel: Res<Travel>,
    players: Query<&Transform, With<Player>>,
    interactables: Query<(Entity, &Interactable)>,
    mut nearby: ResMut<Nearby>,
) {
    nearby.0 = None;
    if !travel_idle(&travel) {
        return;
    }
    let Ok(transform) = players.single() else {
        return;
    };
    let feet = feet_rect(transform.translation.xy());
    nearby.0 = interactables
        .iter()
        .find(|(_, interactable)| rects_overlap(feet, interactable.zone))
        .map(|(entity, _)| entity);
}

fn show_prompt(nearby: Res<Nearby>, mut prompts: Query<&mut Visibility, With<Prompt>>) {
    let visibility = if nearby.0.is_some() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut prompt in &mut prompts {
        if *prompt != visibility {
            *prompt = visibility;
        }
    }
}

fn press_interact(
    input: Res<ActionState<Action>>,
    travel: Res<Travel>,
    nearby: Res<Nearby>,
    mut writer: MessageWriter<Interact>,
) {
    if !travel_idle(&travel) || !input.just_pressed(&Action::Interact) {
        return;
    }
    if let Some(entity) = nearby.0 {
        writer.write(Interact(entity));
    }
}

/// Vertical offset of the prompt above the player's origin.
pub const PROMPT_OFFSET: Vec2 = Vec2::new(0.0, TILE_SIZE - 2.0);
