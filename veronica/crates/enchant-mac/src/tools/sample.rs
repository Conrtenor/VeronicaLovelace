//! `veronica sample`: saves a picture of the front window, and next to it the name and position of
//! everything in it, and the icons in it as the model sees them. For testing models that find things in
//! pictures. Never acts.

use crate::body::capture;
use crate::body::controls::{self, App};
use enchant_core::view::{Item, Rect};
use serde_json::{Value, json};
use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

pub fn sample(app: &str, file: &str) -> Result<(), String> {
    controls::allowed()?;
    let mut front = App::front()?;
    while front.view.waking && front.view.app_name == app {
        sleep(Duration::from_millis(50));
        front = App::front()?;
    }
    let (view, wanted) = (&front.view, front.wanted(&[]));
    if view.app_name != app {
        return Err(format!("{app} is not in front. Nothing was saved."));
    }
    let (pixels, frame) = capture::window(&wanted, 2).map_err(|e| e.to_string())?;
    let (width, height) = (frame.width as u32 * 2, frame.height as u32 * 2);
    image::save_buffer(file, &pixels, width, height, image::ExtendedColorType::Rgba8)
        .map_err(|e| format!("could not save {file}: {e}"))?;
    let items: Vec<Value> = view
        .items
        .iter()
        .filter_map(|item| inside(item, &frame))
        .collect();
    println!(
        "{app}: {width}x{height} pixels, {} things, {} icons",
        items.len(),
        view.icons.len()
    );
    let places: Vec<Rect> = view.icons.iter().map(|icon| icon.frame).collect();
    let icons = capture::icons(&wanted, &places).map_err(|e| e.to_string())?;
    for (i, icon) in icons.iter().flatten().enumerate() {
        let png = icon.png().map_err(|e| e.to_string())?;
        let file = Path::new(file).with_extension(format!("icon{i}.png"));
        std::fs::write(file, png).map_err(|e| e.to_string())?;
    }
    let icons: Vec<_> = view
        .icons
        .iter()
        .filter_map(|icon| inside(icon, &frame))
        .collect();
    let list = json!({"width": frame.width, "height": frame.height, "items": items, "icons": icons});
    std::fs::write(Path::new(file).with_extension("json"), list.to_string()).map_err(|e| e.to_string())
}

/// Where an item is in the picture of its window, in points. Menus are outside of it.
fn inside(item: &Item, window: &Rect) -> Option<Value> {
    let Rect { x, y, width, height } = item.frame;
    let middle = item.frame.middle();
    let within = (window.x..window.x + window.width).contains(&middle.0)
        && (window.y..window.y + window.height).contains(&middle.1);
    within.then(|| {
        json!({"name": item.name, "kind": item.kind, "x": x - window.x, "y": y - window.y,
            "width": width, "height": height})
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_count_from_the_corner_of_the_window() {
        let window = Rect {
            x: 100.0,
            y: 50.0,
            width: 800.0,
            height: 600.0,
        };
        let item = |x, y| Item {
            id: 0,
            name: "Send".into(),
            kind: "button".into(),
            frame: Rect {
                x,
                y,
                width: 40.0,
                height: 20.0,
            },
            ..Item::default()
        };
        let want =
            json!({"name": "Send", "kind": "button", "x": 20.0, "y": 30.0, "width": 40.0, "height": 20.0});
        assert_eq!(inside(&item(120.0, 80.0), &window), Some(want));
        assert_eq!(inside(&item(120.0, 10.0), &window), None, "in the menu bar");
    }
}
