//! Input actions. Gameplay and menus ask for an `Action` (e.g. "interact"), never for a key
//! or button. Bindings map actions to keyboard keys and gamepad inputs, can be changed in the
//! Controls screen, and are saved to disk.
//!
//! Reading state goes through `ActionState<Action>` (a global resource). Steam Input, when it
//! is active, writes into the same state (see `steam.rs`).

use std::{collections::HashMap, fs, path::PathBuf};

use bevy::prelude::*;
use leafwing_input_manager::{prelude::*, user_input::gamepad::GamepadControlDirection};
use serde::{Deserialize, Serialize};

/// How far a stick must be pushed before it counts as a direction.
pub const STICK_THRESHOLD: f32 = 0.5;

/// Every input the game responds to, independent of the device that triggers it.
#[derive(Actionlike, Clone, Copy, PartialEq, Eq, Hash, Debug, Reflect, Serialize, Deserialize)]
pub enum Action {
    MoveUp,
    MoveDown,
    MoveLeft,
    MoveRight,
    Interact,
    Pause,
}

impl Action {
    pub const ALL: [Action; 6] = [
        Action::MoveUp,
        Action::MoveDown,
        Action::MoveLeft,
        Action::MoveRight,
        Action::Interact,
        Action::Pause,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Action::MoveUp => "Move up",
            Action::MoveDown => "Move down",
            Action::MoveLeft => "Move left",
            Action::MoveRight => "Move right",
            Action::Interact => "Interact",
            Action::Pause => "Pause",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StickDirection {
    Up,
    Down,
    Left,
    Right,
}

impl StickDirection {
    fn control(self) -> GamepadControlDirection {
        match self {
            StickDirection::Up => GamepadControlDirection::LEFT_UP,
            StickDirection::Down => GamepadControlDirection::LEFT_DOWN,
            StickDirection::Left => GamepadControlDirection::LEFT_LEFT,
            StickDirection::Right => GamepadControlDirection::LEFT_RIGHT,
        }
        .threshold(STICK_THRESHOLD)
    }
}

/// A gamepad input that can be bound to an action.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PadInput {
    Button(GamepadButton),
    /// The left stick pushed in a direction.
    Stick(StickDirection),
}

/// All inputs bound to one action. Each device has a list so movement can use several keys.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct ActionBinding {
    pub keys: Vec<KeyCode>,
    pub pad: Vec<PadInput>,
}

/// The player's bindings. This is the saved data; leafwing's `InputMap` is built from it.
#[derive(Resource, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct InputBindings {
    actions: HashMap<Action, ActionBinding>,
}

impl Default for InputBindings {
    fn default() -> Self {
        use GamepadButton as Pad;
        use KeyCode as Key;
        use StickDirection as Stick;

        let mut actions = HashMap::new();
        let mut set = |action, keys: &[KeyCode], pad: &[PadInput]| {
            actions.insert(
                action,
                ActionBinding {
                    keys: keys.to_vec(),
                    pad: pad.to_vec(),
                },
            );
        };
        set(
            Action::MoveUp,
            &[Key::KeyW, Key::ArrowUp],
            &[PadInput::Button(Pad::DPadUp), PadInput::Stick(Stick::Up)],
        );
        set(
            Action::MoveDown,
            &[Key::KeyS, Key::ArrowDown],
            &[PadInput::Button(Pad::DPadDown), PadInput::Stick(Stick::Down)],
        );
        set(
            Action::MoveLeft,
            &[Key::KeyA, Key::ArrowLeft],
            &[PadInput::Button(Pad::DPadLeft), PadInput::Stick(Stick::Left)],
        );
        set(
            Action::MoveRight,
            &[Key::KeyD, Key::ArrowRight],
            &[PadInput::Button(Pad::DPadRight), PadInput::Stick(Stick::Right)],
        );
        set(Action::Interact, &[Key::KeyE], &[PadInput::Button(Pad::South)]);
        set(Action::Pause, &[Key::Escape], &[PadInput::Button(Pad::Start)]);

        Self { actions }
    }
}

impl InputBindings {
    pub fn get(&self, action: Action) -> &ActionBinding {
        // Every action is always present: `load` fills in anything missing.
        &self.actions[&action]
    }

    /// Makes `key` the only keyboard binding for `action`. If another action used the key,
    /// that action loses it.
    pub fn bind_key(&mut self, action: Action, key: KeyCode) {
        for (other, binding) in self.actions.iter_mut() {
            if *other != action {
                binding.keys.retain(|&k| k != key);
            }
        }
        self.actions.get_mut(&action).unwrap().keys = vec![key];
    }

    /// Makes `input` the only gamepad binding for `action`, taking it from any other action.
    pub fn bind_pad(&mut self, action: Action, input: PadInput) {
        for (other, binding) in self.actions.iter_mut() {
            if *other != action {
                binding.pad.retain(|&p| p != input);
            }
        }
        self.actions.get_mut(&action).unwrap().pad = vec![input];
    }

    /// Reads the bindings file. Missing or broken files fall back to defaults, and any action
    /// missing from the file gets its default binding.
    pub fn load() -> Self {
        let mut loaded = bindings_path()
            .and_then(|path| fs::read_to_string(path).ok())
            .and_then(|text| serde_json::from_str::<InputBindings>(&text).ok())
            .unwrap_or_default();

        let defaults = InputBindings::default();
        for action in Action::ALL {
            loaded
                .actions
                .entry(action)
                .or_insert_with(|| defaults.get(action).clone());
        }
        loaded
    }

    /// Writes the bindings file. Failure is logged, not fatal: the game keeps working.
    pub fn save(&self) {
        let Some(path) = bindings_path() else {
            warn!("No config folder found; bindings were not saved.");
            return;
        };
        let result = (|| -> std::io::Result<()> {
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir)?;
            }
            let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
            fs::write(&path, text)
        })();
        if let Err(err) = result {
            warn!("Could not save bindings to {}: {err}", path.display());
        }
    }

    /// Builds the leafwing map that the rest of the game reads through `ActionState`.
    pub fn to_input_map(&self) -> InputMap<Action> {
        let mut map = InputMap::default();
        for action in Action::ALL {
            let binding = self.get(action);
            for &key in &binding.keys {
                map.insert(action, key);
            }
            for &pad in &binding.pad {
                match pad {
                    PadInput::Button(button) => {
                        map.insert(action, button);
                    }
                    PadInput::Stick(direction) => {
                        map.insert(action, direction.control());
                    }
                }
            }
        }
        map
    }
}

/// `<config dir>/steam_game/bindings.json`, e.g. `%APPDATA%\steam_game\bindings.json` on Windows.
pub fn bindings_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join(env!("CARGO_PKG_NAME")).join("bindings.json"))
}

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        let bindings = InputBindings::load();
        app.add_plugins(InputManagerPlugin::<Action>::default())
            .init_resource::<ActionState<Action>>()
            .insert_resource(bindings.to_input_map())
            .insert_resource(bindings)
            .add_systems(
                PreUpdate,
                rebuild_input_map.run_if(resource_changed::<InputBindings>),
            );
    }
}

/// Keeps the leafwing map in step with the bindings whenever they are edited.
fn rebuild_input_map(bindings: Res<InputBindings>, mut map: ResMut<InputMap<Action>>) {
    *map = bindings.to_input_map();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_cover_every_action() {
        let bindings = InputBindings::default();
        for action in Action::ALL {
            let binding = bindings.get(action);
            assert!(!binding.keys.is_empty(), "{action:?} has no keyboard key");
            assert!(!binding.pad.is_empty(), "{action:?} has no gamepad input");
        }
        assert!(bindings.get(Action::Interact).keys.contains(&KeyCode::KeyE));
        assert!(bindings.get(Action::Pause).keys.contains(&KeyCode::Escape));
    }

    #[test]
    fn binding_a_key_takes_it_from_the_other_action() {
        let mut bindings = InputBindings::default();
        bindings.bind_key(Action::Interact, KeyCode::KeyW);
        assert_eq!(bindings.get(Action::Interact).keys, vec![KeyCode::KeyW]);
        assert!(!bindings.get(Action::MoveUp).keys.contains(&KeyCode::KeyW));
        // Keys that were not contested stay bound.
        assert!(bindings.get(Action::MoveUp).keys.contains(&KeyCode::ArrowUp));
    }

    #[test]
    fn binding_a_pad_input_takes_it_from_the_other_action() {
        let mut bindings = InputBindings::default();
        let south = PadInput::Button(GamepadButton::South);
        bindings.bind_pad(Action::Pause, south);
        assert_eq!(bindings.get(Action::Pause).pad, vec![south]);
        assert!(!bindings.get(Action::Interact).pad.contains(&south));
    }

    #[test]
    fn bindings_round_trip_through_json() {
        let mut bindings = InputBindings::default();
        bindings.bind_key(Action::Interact, KeyCode::Space);
        bindings.bind_pad(Action::Pause, PadInput::Stick(StickDirection::Up));
        let text = serde_json::to_string(&bindings).unwrap();
        let back: InputBindings = serde_json::from_str(&text).unwrap();
        assert_eq!(back, bindings);
    }

    #[test]
    fn every_action_has_a_map_entry() {
        let map = InputBindings::default().to_input_map();
        for action in Action::ALL {
            assert!(map.get(&action).is_some(), "{action:?} missing from map");
        }
    }
}
