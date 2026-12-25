mod body;
mod live;
mod tools;
mod ui;

use enchant_core::safety::policy::Mode;
use std::process::ExitCode;
use tools::{
    act::act, page::page, pick::pick, pointer, press::press, sample::sample, shape::shape, stop::test_stop,
};

const MODEL_PORT: u16 = 18080;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        [] | ["--window", ..] => {
            let (only, more) = windows(&args);
            // Only for tests, which may not work anywhere else.
            let sounds = match more {
                ["--sounds", list] if !only.is_empty() => Some(*list),
                _ => None,
            };
            // Nobody reads the error output of an app.
            live::live(&only, sounds).inspect_err(|why| ui::notice(why))
        }
        ["do", ref rest @ ..] if !rest.is_empty() => {
            let (only, requests) = windows(rest);
            act(requests, Mode::Auto, &only)
        }
        ["pick", ref requests @ ..] if !requests.is_empty() => pick(requests),
        ["page", ref rest @ ..] => page(&windows(rest).0),
        ["sample", app, file] => sample(app, file),
        ["shape", website] => shape(website),
        ["test-stop"] => test_stop(),
        ["press", ref what @ ..] if !what.is_empty() => press(what),
        ["pointer"] => pointer::tour(),
        ["pointer", "--frames", file] => pointer::frames(file),
        _ => Err(
            "Usage: veronica [--window <title>... [--sounds <list>]]\n       veronica do [--window <title>]... \"<request>\"...\n       veronica pick \"<request>\"...\n       veronica page [--window <title>]...\n       veronica sample <app> <picture.png>\n       veronica shape <website>\n       veronica pointer [--frames picture.png]\n       veronica press open|stop|return|escape|wait|<text>...\n       veronica test-stop"
                .into(),
        ),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// The windows it may work in, and what comes after them.
fn windows<'a, 'b>(mut args: &'b [&'a str]) -> (Vec<&'a str>, &'b [&'a str]) {
    let mut only = vec![];
    while let ["--window", title, more @ ..] = args {
        only.push(*title);
        args = more;
    }
    (only, args)
}
