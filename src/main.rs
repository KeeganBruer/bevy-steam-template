//! Bevy + Steam game template entry point.

// Release builds run as a windowed app with no console window. Debug builds keep the console
// so logs stay visible during development.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod camera;
mod controls;
mod game;
mod input;
mod interact;
mod interior;
mod menu;
mod player;
mod state;
mod steam;
mod travel;
mod world;

use bevy::prelude::*;
use bevy_ecs_tilemap::TilemapPlugin;

fn main() {
    // Steam must initialise before the renderer (DefaultPlugins) is created,
    // otherwise the overlay can't hook into the graphics API.
    let steam = steam::init();

    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "My Bevy Game".into(),
                        resolution: (1280, 720).into(),
                        ..default()
                    }),
                    ..default()
                })
                // Nearest-neighbour sampling keeps pixel art crisp.
                .set(ImagePlugin::default_nearest()),
        )
        .add_plugins(TilemapPlugin)
        .add_plugins(steam)
        .add_plugins(input::InputPlugin)
        // StatePlugin also adds the world and interior scenes.
        .add_plugins((
            state::StatePlugin,
            menu::MenuPlugin,
            controls::ControlsPlugin,
            player::PlayerPlugin,
            camera::CameraPlugin,
            interact::InteractPlugin,
            travel::TravelPlugin,
            game::GamePlugin,
        ))
        .run();
}
