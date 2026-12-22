//! `--offscreen` draws the game into a picture instead of its window. A window behind
//! others, or on a screen that is asleep or locked, is not drawn at all on macOS, and its
//! screenshots come out black. Only for unattended runs: the window itself stays empty.

use bevy::{
    camera::RenderTarget, prelude::*,
    render::{render_resource::TextureFormat, view::screenshot::Screenshot},
};

use crate::scene::Eye;

/// Where the game is drawn, if that is not its window.
#[derive(Resource)]
pub struct Canvas(Option<Handle<Image>>);

impl Canvas {
    /// A picture of the whole game.
    pub fn shot(&self) -> Screenshot {
        self.0.clone().map_or_else(Screenshot::primary_window, Screenshot::image)
    }
}

/// Without a size the game is drawn in its window as usual.
pub fn plugin(app: &mut App, size: Option<(u32, u32)>) {
    let image = size.map(|(w, h)| {
        let image = Image::new_target_texture(w, h, TextureFormat::Rgba8UnormSrgb, None);
        app.world_mut().resource_mut::<Assets<Image>>().add(image)
    });
    app.insert_resource(Canvas(image)).add_systems(PostStartup, aim);
}

/// Points the game's camera, and the menus drawn over it, at the picture.
fn aim(mut commands: Commands, canvas: Res<Canvas>, eye: Single<Entity, With<Eye>>) {
    if let Some(image) = &canvas.0 {
        commands.entity(*eye).insert((RenderTarget::Image(image.clone().into()), IsDefaultUiCamera));
    }
}
