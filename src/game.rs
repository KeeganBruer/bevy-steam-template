//! Pause handling and the pause overlay. Gameplay lives in `world` and `player`.

use bevy::prelude::*;
use leafwing_input_manager::prelude::ActionState;

use crate::{
    controls::{ControlsButton, ControlsScreen, handle_controls_input},
    input::Action,
    state::{GameState, despawn_all},
};

pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            toggle_pause
                .run_if(in_state(GameState::Playing).or(in_state(GameState::Paused)))
                // Runs before the Controls screen reads Esc, so the same press can't both
                // close the screen and pause the game.
                .before(handle_controls_input),
        )
        .add_systems(OnEnter(GameState::Paused), spawn_pause_menu)
        .add_systems(OnExit(GameState::Paused), despawn_all::<PauseRoot>);
    }
}

#[derive(Component)]
struct PauseRoot;

fn toggle_pause(
    input: Res<ActionState<Action>>,
    screen: Res<ControlsScreen>,
    state: Res<State<GameState>>,
    mut next: ResMut<NextState<GameState>>,
) {
    // While the Controls screen is open, Pause belongs to it.
    if screen.open || !input.just_pressed(&Action::Pause) {
        return;
    }
    match state.get() {
        GameState::Playing => next.set(GameState::Paused),
        GameState::Paused => next.set(GameState::Playing),
        _ => {}
    }
}

fn spawn_pause_menu(mut commands: Commands) {
    commands
        .spawn((
            PauseRoot,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(16.0),
                ..default()
            },
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("PAUSED"),
                TextFont {
                    font_size: 64.0,
                    ..default()
                },
            ));
            parent
                .spawn((
                    ControlsButton::Open,
                    Button,
                    Node {
                        width: Val::Px(260.0),
                        height: Val::Px(50.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
                ))
                .with_child((
                    Text::new("Controls"),
                    TextFont {
                        font_size: 28.0,
                        ..default()
                    },
                ));
        });
}
