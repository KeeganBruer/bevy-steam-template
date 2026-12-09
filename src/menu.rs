use bevy::{app::AppExit, prelude::*};

use crate::{
    controls::ControlsScreen,
    state::{GameState, despawn_all},
    steam::SteamClient,
};

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::MainMenu), spawn_menu)
            .add_systems(OnExit(GameState::MainMenu), despawn_all::<MenuRoot>)
            .add_systems(
                Update,
                button_system.run_if(in_state(GameState::MainMenu)),
            );
    }
}

#[derive(Component)]
struct MenuRoot;

#[derive(Component, Clone, Copy)]
enum MenuButton {
    Play,
    Controls,
    Overlay,
    Quit,
}

const BUTTON_COLOR: Color = Color::srgb(0.2, 0.2, 0.3);
const BUTTON_HOVER: Color = Color::srgb(0.3, 0.3, 0.45);

fn spawn_menu(mut commands: Commands, steam: Option<Res<SteamClient>>) {
    let mut buttons = vec![(MenuButton::Play, "Play"), (MenuButton::Controls, "Controls")];
    if steam.is_some() {
        buttons.push((MenuButton::Overlay, "Steam Overlay"));
    }
    buttons.push((MenuButton::Quit, "Quit"));

    commands
        .spawn((
            MenuRoot,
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
                Text::new("My Bevy Game"),
                TextFont {
                    font_size: 48.0,
                    ..default()
                },
            ));

            for (button, label) in buttons {
                parent
                    .spawn((
                        button,
                        Button,
                        Node {
                            width: Val::Px(260.0),
                            height: Val::Px(50.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(BUTTON_COLOR),
                    ))
                    .with_child((
                        Text::new(label),
                        TextFont {
                            font_size: 28.0,
                            ..default()
                        },
                    ));
            }

            parent.spawn((
                Text::new("Shift+Tab opens the Steam overlay (requires Steam)"),
                TextFont {
                    font_size: 16.0,
                    ..default()
                },
            ));
        });
}

fn button_system(
    mut buttons: Query<
        (&Interaction, &MenuButton, &mut BackgroundColor),
        Changed<Interaction>,
    >,
    mut next: ResMut<NextState<GameState>>,
    mut exit: MessageWriter<AppExit>,
    mut controls: ResMut<ControlsScreen>,
    steam: Option<Res<SteamClient>>,
) {
    for (interaction, button, mut color) in &mut buttons {
        match interaction {
            Interaction::Hovered => *color = BUTTON_HOVER.into(),
            Interaction::None => *color = BUTTON_COLOR.into(),
            Interaction::Pressed => match button {
                MenuButton::Play => next.set(GameState::Playing),
                MenuButton::Controls => controls.open = true,
                MenuButton::Overlay => {
                    if let Some(steam) = &steam {
                        steam.open_web_page("https://store.steampowered.com/");
                    }
                }
                MenuButton::Quit => {
                    exit.write(AppExit::Success);
                }
            },
        }
    }
}
