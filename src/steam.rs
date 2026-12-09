//! Steamworks integration: client init, callback pumping, the Steam overlay,
//! and achievements. Everything degrades gracefully when Steam isn't running.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use bevy::prelude::*;

use crate::state::GameState;

/// `true` while the Steam overlay is open. Written by a Steam callback, read by systems.
#[derive(Resource, Clone, Default)]
pub struct OverlayOpen(pub Arc<AtomicBool>);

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
}

/// Keeps the overlay-state callback registered for the life of the app.
#[cfg(feature = "steam")]
#[derive(Resource)]
struct OverlayCallback(#[allow(dead_code)] steamworks::CallbackHandle);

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

            app.insert_resource(OverlayCallback(handle))
                .insert_resource(SteamClient(client.clone()))
                .add_systems(PreUpdate, pump_callbacks);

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

#[cfg(feature = "steam")]
fn pump_callbacks(client: Res<SteamClient>) {
    client.run_callbacks();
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
