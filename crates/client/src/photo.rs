//! F12, or what the player chose instead, saves a picture of the game, in the folder "Zoomer" among the player's own pictures.

use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    sync::{
        Mutex,
        mpsc::{Receiver, Sender, channel},
    },
};

use bevy::{prelude::*, render::view::screenshot::ScreenshotCaptured};

use crate::{
    audio::UiSound,
    binds::Action,
    chat::Chat,
    hud::{ACCENT, CREAM, PANEL},
    input::Controls,
    menu::Menu,
    offscreen::Canvas,
};

const FUNCTION_KEYS: [KeyCode; 12] = {
    use KeyCode::*;
    [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12]
};
/// How long the note about it stays.
const SHOWN_FOR: f32 = 2.5;

/// Where the pictures go. Without a folder there are none.
#[derive(Resource)]
struct Album {
    folder: Option<PathBuf>,
    done: Sender<Result<PathBuf, String>>,
    saved: Mutex<Receiver<Result<PathBuf, String>>>,
}

#[derive(Component)]
struct Note(f32);

pub fn usual_folder() -> Option<PathBuf> {
    dirs::picture_dir().or_else(dirs::home_dir).map(|p| p.join("Zoomer"))
}

/// A letter may be meant for what somebody is writing. F12 never is.
pub fn is_for_text(writes: bool, typed: &ButtonInput<KeyCode>) -> bool {
    writes && typed.get_just_pressed().any(|k| !FUNCTION_KEYS.contains(k))
}

/// `folder` is for automated runs, which leave the player's pictures alone.
pub fn plugin(app: &mut App, automated: bool, folder: Option<PathBuf>) {
    let folder = if automated { folder } else { usual_folder() };
    let (done, saved) = channel();
    app.insert_resource(Album { folder, done, saved: Mutex::new(saved) }).add_systems(Update, (tell, take).chain().after(crate::input::read));
}

fn take(
    mut commands: Commands,
    (controls, menu, chat): (Res<Controls>, Res<Menu>, Res<Chat>),
    typed: Res<ButtonInput<KeyCode>>,
    canvas: Res<Canvas>,
    album: Res<Album>,
    notes: Query<Entity, With<Note>>,
    mut sounds: MessageWriter<UiSound>,
) {
    if !controls.newly(Action::Picture) || menu.asks() {
        return;
    }
    if is_for_text(chat.busy || menu.typing().is_some(), &typed) {
        return;
    }
    let Some(folder) = album.folder.clone() else { return };
    // The note about the last picture isn't in this one.
    notes.iter().for_each(|note| commands.entity(note).despawn());
    sounds.write(UiSound::Confirm);
    let done = album.done.clone();
    commands.spawn(canvas.shot()).observe(move |shot: On<ScreenshotCaptured>| {
        let (image, folder, done) = (shot.image.clone(), folder.clone(), done.clone());
        // Packing a picture takes long enough to be felt on the road.
        std::thread::spawn(move || {
            let saved = save(image, &folder).map_err(|e| {
                eprintln!("Could not save a picture in {}: {e}", folder.display());
                e
            });
            let _ = done.send(saved);
        });
    });
}

fn save(image: Image, folder: &Path) -> Result<PathBuf, String> {
    let picture = image.try_into_dynamic().map_err(|e| e.to_string())?.to_rgb8();
    fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let path = free_name(folder)?;
    picture.save(&path).map_err(|e| {
        // Else half a picture stays behind.
        let _ = fs::remove_file(&path);
        e.to_string()
    })?;
    Ok(path)
}

/// The number after the highest one there, so pictures are in order and none is ever lost.
fn free_name(folder: &Path) -> Result<PathBuf, String> {
    let number = |name: &str| name.strip_prefix("Zoomer ")?.strip_suffix(".png")?.parse::<u32>().ok();
    let there = fs::read_dir(folder).map_err(|e| e.to_string())?;
    let last = there.flatten().filter_map(|f| number(f.file_name().to_str()?)).max().unwrap_or(0);
    for n in last.saturating_add(1)..=last.saturating_add(100) {
        let path = folder.join(format!("Zoomer {n}.png"));
        match File::create_new(&path) {
            Ok(_) => return Ok(path),
            // Another picture was quicker.
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("No name is free".into())
}

fn tell(
    mut commands: Commands,
    time: Res<Time<Real>>,
    assets: Res<AssetServer>,
    album: Res<Album>,
    mut notes: Query<(Entity, &mut Note)>,
) {
    for (entity, mut note) in &mut notes {
        note.0 -= time.delta_secs();
        if note.0 <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
    let Some(last) = album.saved.lock().ok().and_then(|saved| saved.try_iter().last()) else { return };
    notes.iter().for_each(|(entity, _)| commands.entity(entity).try_despawn());
    let text = match last {
        Ok(path) => format!("Picture saved: {}", short(&path)),
        Err(_) => "The picture could not be saved".into(),
    };
    commands.spawn((Note(SHOWN_FOR), note(&assets, text)));
}

/// Where a file is, without all that comes before.
pub fn short(path: &Path) -> String {
    let name = |p: Option<&Path>| p.and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned())).unwrap_or_default();
    let folder = path.parent();
    format!("{} / {} / {}", name(folder.and_then(Path::parent)), name(folder), name(Some(path)))
}

/// A line at the top of the screen.
pub fn note(assets: &AssetServer, text: String) -> impl Bundle {
    (
        GlobalZIndex(6),
        Node { position_type: PositionType::Absolute, width: percent(100), top: px(6), justify_content: JustifyContent::Center, ..default() },
        children![(
            Node { padding: UiRect::axes(px(14), px(2)), border: UiRect::left(px(5)), ..default() },
            BackgroundColor(PANEL.with_alpha(1.0)),
            BorderColor::all(ACCENT),
            children![(
                Text::new(text),
                TextFont { font: assets.load("embedded://zoomer/fonts/Kanit-MediumItalic.ttf").into(), font_size: FontSize::Px(20.0), ..default() },
                TextLayout::no_wrap(),
                TextColor(CREAM),
            )],
        )],
    )
}
