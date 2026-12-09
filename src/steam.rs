//! Steamworks integration: client init, callback pumping, the Steam overlay, achievements,
//! and Steam Input. Everything degrades gracefully when Steam isn't running.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use bevy::prelude::*;
#[cfg(feature = "steam")]
use leafwing_input_manager::prelude::ActionState;

#[cfg(feature = "steam")]
use crate::input::Action;
use crate::state::GameState;

/// `true` while the Steam overlay is open. Written by a Steam callback, read by systems.
#[derive(Resource, Clone, Default)]
pub struct OverlayOpen(pub Arc<AtomicBool>);

/// The Steam Input controller in use, if any. Always present so UI code doesn't need to know
/// whether the `steam` feature is built in. Stays `None` without Steam.
#[derive(Resource, Default)]
pub struct SteamPad {
    pub controller: Option<u64>,
}

/// Handle to the Steam API. Only present when Steam initialised successfully.
#[cfg(feature = "steam")]
#[derive(Resource, Clone)]
pub struct SteamClient(steamworks::Client);

/// Without the `steam` feature this is an empty stub, so game code compiles either way.
#[cfg(not(feature = "steam"))]
#[derive(Resource, Clone)]
pub struct SteamClient;

#[cfg(feature = "steam")]
impl SteamClient {
    /// Opens an overlay dialog, e.g. "Friends", "Achievements", "Settings".
    #[allow(dead_code)]
    pub fn activate_overlay(&self, dialog: &str) {
        self.0.friends().activate_game_overlay(dialog);
    }

    /// Opens a web page inside the overlay.
    pub fn open_web_page(&self, url: &str) {
        self.0.friends().activate_game_overlay_to_web_page(url);
    }

    #[allow(dead_code)]
    pub fn persona_name(&self) -> String {
        self.0.friends().name()
    }

    /// Marks an achievement (defined in the Steamworks partner site) as unlocked and uploads it.
    #[allow(dead_code)]
    pub fn unlock_achievement(&self, name: &str) {
        let stats = self.0.user_stats();
        if stats.achievement(name).set().is_ok() {
            let _ = stats.store_stats();
        }
    }

    /// Opens Steam's own binding editor for a controller.
    pub fn show_binding_panel(&self, controller: u64) {
        self.0.input().show_binding_panel(controller);
    }

    fn run_callbacks(&self) {
        self.0.run_callbacks();
    }
}

#[cfg(not(feature = "steam"))]
impl SteamClient {
    #[allow(dead_code)]
    pub fn activate_overlay(&self, _dialog: &str) {}
    pub fn open_web_page(&self, _url: &str) {}
    #[allow(dead_code)]
    pub fn persona_name(&self) -> String {
        String::new()
    }
    #[allow(dead_code)]
    pub fn unlock_achievement(&self, _name: &str) {}
    pub fn show_binding_panel(&self, _controller: u64) {}
}

/// Keeps the overlay-state callback registered for the life of the app.
#[cfg(feature = "steam")]
#[derive(Resource)]
struct OverlayCallback(#[allow(dead_code)] steamworks::CallbackHandle);

/// Steam Input handles, resolved once from the action manifest.
#[cfg(feature = "steam")]
#[derive(Resource)]
struct SteamActions {
    set: u64,
    digital: Vec<(Action, u64)>,
}

/// Name of the action set in `assets/steam_input/game_actions.vdf`.
#[cfg(feature = "steam")]
const ACTION_SET: &str = "Gameplay";

/// Result of [`init`]. Add it to the app *after* `DefaultPlugins`.
pub struct SteamPlugin {
    #[cfg(feature = "steam")]
    client: Option<steamworks::Client>,
}

/// Initialises Steam. Call this in `main()` **before** building the Bevy app:
/// the overlay hooks the graphics API when the renderer is created.
pub fn init() -> SteamPlugin {
    #[cfg(feature = "steam")]
    {
        let client = match steamworks::Client::init() {
            Ok(client) => Some(client),
            Err(err) => {
                eprintln!("Steam not available ({err}). Running without Steam features.");
                None
            }
        };
        SteamPlugin { client }
    }
    #[cfg(not(feature = "steam"))]
    {
        SteamPlugin {}
    }
}

impl Plugin for SteamPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<OverlayOpen>()
            .init_resource::<SteamPad>()
            .add_systems(
                Update,
                pause_while_overlay_open.run_if(in_state(GameState::Playing)),
            );

        #[cfg(feature = "steam")]
        if let Some(client) = &self.client {
            let overlay = app.world().resource::<OverlayOpen>().0.clone();
            let handle = client.register_callback(move |event: steamworks::GameOverlayActivated| {
                overlay.store(event.active, Ordering::Relaxed);
            });

            let actions = init_steam_input(client);

            app.insert_resource(OverlayCallback(handle))
                .insert_resource(SteamClient(client.clone()))
                .add_systems(PreUpdate, pump_callbacks);

            if let Some(actions) = actions {
                app.insert_resource(actions).add_systems(
                    PreUpdate,
                    // After leafwing has rebuilt this frame's state, so Steam's presses are added to it.
                    sync_steam_input
                        .after(leafwing_input_manager::plugin::InputManagerSystem::Update),
                );
            }

            info!("Steam ready. Logged in as {}", client.friends().name());
        }

        #[cfg(not(feature = "steam"))]
        info!("Built without the `steam` feature.");

        #[cfg(feature = "steam")]
        if self.client.is_none() {
            warn!("Steam is not running; Steam features are disabled.");
        }
    }
}

/// Turns on Steam Input and loads the action manifest that ships next to the exe.
#[cfg(feature = "steam")]
fn init_steam_input(client: &steamworks::Client) -> Option<SteamActions> {
    let manifest = std::env::current_exe()
        .ok()?
        .parent()?
        .join("assets")
        .join("steam_input")
        .join("game_actions.vdf");
    if !manifest.exists() {
        warn!("Steam Input manifest missing at {}; Steam Input is off.", manifest.display());
        return None;
    }

    let input = client.input();
    // `true`: we call run_frame ourselves each frame, in `sync_steam_input`.
    input.init(true);
    // A game launched through Steam already has its bundled manifest loaded, so a rejection
    // here isn't fatal. The action set handle below shows whether Steam knows our actions.
    if !input.set_input_action_manifest_file_path(&manifest.to_string_lossy()) {
        warn!("Steam rejected the Steam Input manifest at {}.", manifest.display());
    }

    let set = input.get_action_set_handle(ACTION_SET);
    if set == 0 {
        warn!("Steam Input action set '{ACTION_SET}' not found; Steam Input is off.");
        return None;
    }
    info!("Steam Input action set '{ACTION_SET}' loaded.");

    let digital = Action::ALL
        .into_iter()
        .map(|action| (action, input.get_digital_action_handle(&format!("{action:?}"))))
        .collect();
    Some(SteamActions { set, digital })
}

#[cfg(feature = "steam")]
fn pump_callbacks(client: Res<SteamClient>) {
    client.run_callbacks();
}

/// Reads the first connected Steam controller and presses the actions it is holding.
/// Keyboard and Bevy gamepad input keep working alongside it.
#[cfg(feature = "steam")]
fn sync_steam_input(
    client: Res<SteamClient>,
    actions: Res<SteamActions>,
    mut pad: ResMut<SteamPad>,
    mut input_state: ResMut<ActionState<Action>>,
) {
    let input = client.0.input();
    input.run_frame();

    let controller = input.get_connected_controllers().first().copied();
    if pad.controller != controller {
        pad.controller = controller;
    }
    let Some(controller) = controller else {
        return;
    };

    input.activate_action_set_handle(controller, actions.set);
    for &(action, handle) in &actions.digital {
        let data = input.get_digital_action_data(controller, handle);
        if data.bActive && data.bState {
            input_state.press(&action);
        }
    }
}

/// Pauses gameplay when the overlay opens. Resuming is left to the player (Esc).
fn pause_while_overlay_open(
    overlay: Res<OverlayOpen>,
    mut next: ResMut<NextState<GameState>>,
) {
    if overlay.0.load(Ordering::Relaxed) {
        next.set(GameState::Paused);
    }
}
