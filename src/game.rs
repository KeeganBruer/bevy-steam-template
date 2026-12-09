//! Pause handling and the pause overlay. Gameplay lives in `world` and `player`.

use bevy::prelude::*;

use crate::state::{GameState, despawn_all};

pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            toggle_pause.run_if(in_state(GameState::Playing).or(in_state(GameState::Paused))),
        )
        .add_systems(OnEnter(GameState::Paused), spawn_pause_text)
        .add_systems(OnExit(GameState::Paused), despawn_all::<PauseText>);
    }
}

#[derive(Component)]
struct PauseText;

fn toggle_pause(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<GameState>>,
    mut next: ResMut<NextState<GameState>>,
) {
    if !keys.just_pressed(KeyCode::Escape) {
        return;
    }
    match state.get() {
        GameState::Playing => next.set(GameState::Paused),
        GameState::Paused => next.set(GameState::Playing),
        _ => {}
    }
}

fn spawn_pause_text(mut commands: Commands) {
    commands.spawn((
        PauseText,
        Text::new("PAUSED"),
        TextFont {
            font_size: 64.0,
            ..default()
        },
    ));
}
