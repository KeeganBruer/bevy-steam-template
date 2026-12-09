//! The Controls screen: shows each action's keyboard and gamepad binding and lets the player
//! change them. It is an overlay rather than a `GameState`, so opening it from the pause menu
//! doesn't tear down the scene (the scene lives as long as the game is playing or paused).

use bevy::prelude::*;
use leafwing_input_manager::prelude::*;

use crate::{
    input::{Action, InputBindings, PadInput, StickDirection, STICK_THRESHOLD},
    steam::{SteamClient, SteamPad},
};

pub struct ControlsPlugin;

impl Plugin for ControlsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ControlsScreen>()
            .add_systems(
                Update,
                (handle_controls_input, controls_buttons, sync_controls_ui).chain(),
            );
    }
}

/// Whether the Controls screen is open, and which binding (if any) is waiting for a press.
#[derive(Resource, Default)]
pub struct ControlsScreen {
    pub open: bool,
    capturing: Option<(Action, Slot)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Key,
    Pad,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum ControlsButton {
    /// Opens the Controls screen (used on the pause menu).
    Open,
    /// Starts waiting for a new binding in this slot.
    Rebind(Action, Slot),
    ResetDefaults,
    /// Opens Steam's own binding editor for the connected Steam controller.
    SteamLayout,
    Back,
}

#[derive(Component)]
struct ControlsRoot;

const PANEL_COLOR: Color = Color::srgba(0.05, 0.05, 0.08, 0.92);
const BUTTON_COLOR: Color = Color::srgb(0.2, 0.2, 0.3);
const BUTTON_HOVER: Color = Color::srgb(0.3, 0.3, 0.45);
const BUTTON_WAITING: Color = Color::srgb(0.45, 0.25, 0.1);

/// Esc: cancels a pending rebind, otherwise closes the screen.
///
/// The pause toggle is ordered after this system and skips frames while the screen is open,
/// so one Esc press never both closes the screen and pauses the game.
pub fn handle_controls_input(
    mut screen: ResMut<ControlsScreen>,
    input: Res<ActionState<Action>>,
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    mut bindings: ResMut<InputBindings>,
) {
    if !screen.open {
        return;
    }
    let Some((action, slot)) = screen.capturing else {
        if input.just_pressed(&Action::Pause) {
            screen.open = false;
        }
        return;
    };

    if keys.just_pressed(KeyCode::Escape) {
        screen.capturing = None;
        return;
    }

    match slot {
        Slot::Key => {
            if let Some(&key) = keys.get_just_pressed().next() {
                bindings.bind_key(action, key);
                bindings.save();
                screen.capturing = None;
            }
        }
        Slot::Pad => {
            if let Some(input) = gamepads.iter().find_map(pad_input_pressed) {
                bindings.bind_pad(action, input);
                bindings.save();
                screen.capturing = None;
            }
        }
    }
}

/// The first gamepad button pressed this frame, or the left stick pushed past the threshold.
fn pad_input_pressed(gamepad: &Gamepad) -> Option<PadInput> {
    if let Some(&button) = gamepad.get_just_pressed().next() {
        return Some(PadInput::Button(button));
    }
    let stick = gamepad.left_stick();
    if stick.length() < STICK_THRESHOLD {
        return None;
    }
    Some(PadInput::Stick(if stick.x.abs() > stick.y.abs() {
        if stick.x > 0.0 {
            StickDirection::Right
        } else {
            StickDirection::Left
        }
    } else if stick.y > 0.0 {
        StickDirection::Up
    } else {
        StickDirection::Down
    }))
}

fn controls_buttons(
    mut buttons: Query<
        (&Interaction, &ControlsButton, &mut BackgroundColor),
        Changed<Interaction>,
    >,
    mut screen: ResMut<ControlsScreen>,
    mut bindings: ResMut<InputBindings>,
    steam: Option<Res<SteamClient>>,
    pad: Res<SteamPad>,
) {
    for (interaction, button, mut color) in &mut buttons {
        match interaction {
            Interaction::Hovered => *color = BUTTON_HOVER.into(),
            Interaction::None => *color = BUTTON_COLOR.into(),
            Interaction::Pressed => match *button {
                ControlsButton::Open => {
                    screen.open = true;
                    screen.capturing = None;
                }
                ControlsButton::Rebind(action, slot) => screen.capturing = Some((action, slot)),
                ControlsButton::ResetDefaults => {
                    *bindings = InputBindings::default();
                    bindings.save();
                    screen.capturing = None;
                }
                ControlsButton::SteamLayout => {
                    if let (Some(steam), Some(handle)) = (&steam, pad.controller) {
                        steam.show_binding_panel(handle);
                    }
                }
                ControlsButton::Back => {
                    screen.open = false;
                    screen.capturing = None;
                }
            },
        }
    }
}

/// Builds or removes the overlay so it matches the screen state. Rebuilt whenever a binding,
/// the capture target, or the Steam controller changes.
fn sync_controls_ui(
    mut commands: Commands,
    screen: Res<ControlsScreen>,
    bindings: Res<InputBindings>,
    pad: Res<SteamPad>,
    roots: Query<Entity, With<ControlsRoot>>,
) {
    let stale = screen.is_changed() || bindings.is_changed() || pad.is_changed();
    if !stale {
        return;
    }
    for root in &roots {
        commands.entity(root).despawn();
    }
    if screen.open {
        spawn_controls_ui(&mut commands, &screen, &bindings, pad.controller.is_some());
    }
}

fn spawn_controls_ui(
    commands: &mut Commands,
    screen: &ControlsScreen,
    bindings: &InputBindings,
    steam_controller: bool,
) {
    commands
        .spawn((
            ControlsRoot,
            GlobalZIndex(100),
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(10.0),
                ..default()
            },
            BackgroundColor(PANEL_COLOR),
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("Controls"),
                TextFont {
                    font_size: 40.0,
                    ..default()
                },
            ));

            let status = match screen.capturing {
                Some((_, Slot::Key)) => "Press a key (Esc to cancel)",
                Some((_, Slot::Pad)) => "Press a gamepad button or push the left stick (Esc to cancel)",
                None => "Click a binding to change it. Esc closes this screen.",
            };
            parent.spawn((
                Text::new(status),
                TextFont {
                    font_size: 16.0,
                    ..default()
                },
            ));

            // Column headers.
            parent
                .spawn(row_node())
                .with_children(|row| {
                    row.spawn(label_node(200.0)).with_child(header_text("Action"));
                    row.spawn(label_node(180.0)).with_child(header_text("Keyboard"));
                    row.spawn(label_node(220.0)).with_child(header_text("Gamepad"));
                });

            for action in Action::ALL {
                let binding = bindings.get(action);
                let key_text = binding
                    .keys
                    .first()
                    .map(|&key| key_label(key))
                    .unwrap_or_else(|| "None".into());
                let pad_text = binding
                    .pad
                    .first()
                    .map(|&pad| pad_label(pad))
                    .unwrap_or_else(|| "None".into());

                parent.spawn(row_node()).with_children(|row| {
                    row.spawn(label_node(200.0))
                        .with_child(header_text(action.label()));
                    row.spawn(rebind_button(
                        ControlsButton::Rebind(action, Slot::Key),
                        key_text,
                        screen.capturing == Some((action, Slot::Key)),
                    ));
                    row.spawn(rebind_button(
                        ControlsButton::Rebind(action, Slot::Pad),
                        pad_text,
                        screen.capturing == Some((action, Slot::Pad)),
                    ));
                });
            }

            parent.spawn(row_node()).with_children(|row| {
                if steam_controller {
                    row.spawn(action_button(ControlsButton::SteamLayout, "Steam controller layout", 260.0));
                }
                row.spawn(action_button(ControlsButton::ResetDefaults, "Reset to defaults", 200.0));
                row.spawn(action_button(ControlsButton::Back, "Back", 140.0));
            });
        });
}

fn row_node() -> Node {
    Node {
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        column_gap: Val::Px(12.0),
        ..default()
    }
}

fn label_node(width: f32) -> Node {
    Node {
        width: Val::Px(width),
        justify_content: JustifyContent::Start,
        ..default()
    }
}

fn header_text(text: &str) -> impl Bundle {
    (
        Text::new(text),
        TextFont {
            font_size: 20.0,
            ..default()
        },
    )
}

fn rebind_button(button: ControlsButton, text: String, waiting: bool) -> impl Bundle {
    (
        button,
        Button,
        Node {
            width: Val::Px(200.0),
            height: Val::Px(36.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(if waiting { BUTTON_WAITING } else { BUTTON_COLOR }),
        children![(
            Text::new(if waiting { "...".to_string() } else { text }),
            TextFont {
                font_size: 18.0,
                ..default()
            },
        )],
    )
}

fn action_button(button: ControlsButton, label: &str, width: f32) -> impl Bundle {
    (
        button,
        Button,
        Node {
            width: Val::Px(width),
            height: Val::Px(40.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(BUTTON_COLOR),
        children![(
            Text::new(label),
            TextFont {
                font_size: 20.0,
                ..default()
            },
        )],
    )
}

/// `KeyW` → `W`, `Digit1` → `1`, `ArrowUp` stays as is.
pub fn key_label(key: KeyCode) -> String {
    let name = format!("{key:?}");
    name.strip_prefix("Key")
        .or_else(|| name.strip_prefix("Digit"))
        .unwrap_or(&name)
        .to_string()
}

pub fn pad_label(input: PadInput) -> String {
    match input {
        PadInput::Button(button) => format!("{button:?}"),
        PadInput::Stick(direction) => format!("Left stick {direction:?}"),
    }
}
