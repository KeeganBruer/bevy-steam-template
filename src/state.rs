use bevy::prelude::*;

use crate::{interior::InteriorPlugin, world::WorldPlugin};

/// Top-level game flow. Add gameplay states here as your game grows.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GameState {
    /// Place to load assets before showing the menu.
    #[default]
    Loading,
    MainMenu,
    Playing,
    Paused,
}

/// Which scene the player is in. Exists only while playing or paused, so pausing
/// doesn't rebuild the scene.
#[derive(SubStates, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[source(GameState = GameState::Playing | GameState::Paused)]
pub enum Location {
    #[default]
    Outdoors,
    Interior,
}

/// Marks everything that belongs to the current scene. Despawned when the location changes.
#[derive(Component)]
pub struct SceneEntity;

/// Despawns every entity carrying marker component `T`. Use with `OnExit(...)`.
pub fn despawn_all<T: Component>(mut commands: Commands, query: Query<Entity, With<T>>) {
    for entity in &query {
        commands.entity(entity).despawn();
    }
}

pub struct StatePlugin;

impl Plugin for StatePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<GameState>()
            .add_sub_state::<Location>()
            .add_systems(
                Update,
                advance_from_loading.run_if(in_state(GameState::Loading)),
            )
            .add_systems(OnExit(Location::Outdoors), despawn_all::<SceneEntity>)
            .add_systems(OnExit(Location::Interior), despawn_all::<SceneEntity>)
            .add_plugins((WorldPlugin, InteriorPlugin));
    }
}

/// Replace this with real asset loading (e.g. wait for `AssetServer` handles).
fn advance_from_loading(mut next: ResMut<NextState<GameState>>) {
    next.set(GameState::MainMenu);
}
