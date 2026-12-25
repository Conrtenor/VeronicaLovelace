//! `veronica pick`: shows what Veronica would click in the front app. Never clicks.

use crate::MODEL_PORT;
use crate::body::capture;
use crate::body::controls::{self, App};
use crate::ui::pointer::Pointer;
use enchant_core::models::looker::{self, Place};
use enchant_core::models::picker::{self, Pick};
use enchant_core::models::server::LlamaServer;
use enchant_core::safety::control::Control;
use objc2::MainThreadMarker;
use std::time::{Duration, Instant};

pub fn pick(requests: &[&str]) -> Result<(), String> {
    controls::allowed()?;
    let model = LlamaServer::new(MODEL_PORT);
    if !model.ready() {
        return Err("The local model is not running. Start it with scripts/serve-model.sh".into());
    }
    let main = MainThreadMarker::new().ok_or("the pointer needs the main thread")?;
    let mut pointer = Pointer::new(main)?;
    let control = Control::new();
    let task = control.start();
    let begun = Instant::now();
    let app = App::front()?;
    let view = &app.view;
    println!("{}, window \"{}\"", view.app_name, view.window);
    println!(
        "read {} items in {} ms",
        view.items.len(),
        begun.elapsed().as_millis()
    );
    view.lines().iter().for_each(|line| println!("  {line}"));
    let begun = Instant::now();
    model.read(view, &control, task).map_err(|e| format!("{e:?}"))?;
    println!("model read the list in {} ms", begun.elapsed().as_millis());

    for request in requests {
        let begun = Instant::now();
        let choice =
            picker::decide(view, request, &mut model.during(&control, task)).map_err(|e| format!("{e:?}"))?;
        let from_list = begun.elapsed().as_millis();
        let (how, place) = match choice.pick {
            Pick::Click(i) | Pick::Open(i) | Pick::Type(i, _) => ("list", Some(view.items[i].frame.middle())),
            Pick::Already(i) => ("already so", Some(view.items[i].frame.middle())),
            Pick::Look => ("picture", look(&model, (&control, task), &app, request)?),
        };
        println!(
            "{} ms ({from_list} for the list)  {request}",
            begun.elapsed().as_millis()
        );
        println!("        {}, {:.0}% sure", choice.said, choice.sure * 100.0);
        match place {
            Some((x, y)) => {
                println!("        {how}: {x:.0},{y:.0}");
                pointer.show((x, y), Duration::from_millis(1500));
            }
            None => println!("        not found, so it would ask you"),
        }
    }
    pointer.go_home();
    Ok(())
}

/// Finds it in a picture of the front window. Returns the place on the screen.
fn look(
    model: &LlamaServer,
    (control, task): (&Control, u64),
    app: &App,
    request: &str,
) -> Result<Place, String> {
    let wanted = app.wanted(&[]);
    let mut model = model.during(control, task);
    let (png, window) = capture::whole(&wanted).map_err(|e| e.to_string())?;
    let rough = looker::point(&png, request, &mut model).map_err(|e| format!("{e:?}"))?;
    let Some(rough) = rough else {
        return Ok(None);
    };
    let part = looker::close_up(&window, window.spot(rough));
    let png = capture::close_up(&wanted, &part).map_err(|e| e.to_string())?;
    let place = looker::find(&png, request, &mut model).map_err(|e| format!("{e:?}"))?;
    Ok(place.map(|seen| app.view.aim(part.spot(seen.place))))
}
