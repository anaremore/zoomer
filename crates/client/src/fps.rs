//! How many pictures a second there are, in the corner, for whoever has asked for it in the settings.

use bevy::{prelude::*, text::FontSize};

use crate::{
    clips::Told,
    hud::{CREAM, PANEL},
    settings::Settings,
};

/// The number is an average over this many seconds, or nobody could read it.
const EVERY: f32 = 0.5;

#[derive(Component)]
struct Counter;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, count.in_set(Told));
}

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    let font: Handle<Font> = assets.load("embedded://zoomer/fonts/Kanit-BoldItalic.ttf");
    commands.spawn((
        Counter,
        Visibility::Hidden,
        // In front of every page.
        GlobalZIndex(50),
        Node { position_type: PositionType::Absolute, left: px(8), bottom: px(6), padding: UiRect::axes(px(6), px(0)), ..default() },
        BackgroundColor(PANEL),
        children![(Text::new(""), TextFont { font: font.into(), font_size: FontSize::Px(18.0), ..default() }, TextColor(CREAM), TextLayout::no_wrap())],
    ));
}

fn count(
    settings: Res<Settings>,
    time: Res<Time<Real>>,
    counter: Single<(&mut Visibility, &Children), With<Counter>>,
    mut texts: Query<&mut Text>,
    mut so_far: Local<(u32, f32)>,
) {
    let (mut visible, inside) = counter.into_inner();
    let (pictures, seconds) = &mut *so_far;
    if !settings.fps {
        visible.set_if_neq(Visibility::Hidden);
        (*pictures, *seconds) = (0, 0.0);
        return;
    }
    *pictures += 1;
    *seconds += time.delta_secs();
    if *seconds < EVERY {
        return;
    }
    if let Some(mut text) = inside.first().and_then(|t| texts.get_mut(*t).ok()) {
        text.0 = format!("{:.0} fps", *pictures as f32 / *seconds);
    }
    // Only once there is a number.
    visible.set_if_neq(Visibility::Visible);
    (*pictures, *seconds) = (0, 0.0);
}
