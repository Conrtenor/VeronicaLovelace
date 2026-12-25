//! Everything the assistant can do. All systems share this list.

/// A spot on the screen, in points from the top left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Button {
    Left,
    Right,
    Middle,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Way {
    Up,
    Down,
    Left,
    Right,
}

impl Way {
    pub fn back(self) -> Self {
        match self {
            Self::Up => Self::Down,
            Self::Down => Self::Up,
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// How fast to scroll.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Pace {
    Slowest,
    /// Slow enough to read along.
    Slow,
    #[default]
    Usual,
    Fast,
}

/// Which part of the window to scroll, if it has several.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Part {
    /// The largest one.
    #[default]
    Main,
    /// The chat that is open.
    Chat,
    /// What there is to open beside it, like the list of all chats.
    List,
    Left,
    Right,
}

/// How to be done with an app.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Leaving {
    /// It asks you itself about what is not saved.
    Quit,
    /// Only the window that you used last.
    Close,
    Hide,
    Minimise,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Click {
        at: Point,
        button: Button,
        count: u8,
    },
    Move {
        at: Point,
    },
    Drag {
        from: Point,
        to: Point,
    },
    /// Opens this app, or switches to it.
    OpenApp(String),
    /// Quits this app, or puts it away. It does not have to be in front.
    Leave {
        app: String,
        how: Leaving,
    },
    /// Opens this address in the browser.
    OpenSite(String),
    Type(String),
    /// Sets the slider or the counter at this place to a number, or a part of its way up or down, like "+10%".
    Set {
        at: Point,
        value: String,
    },
    Keypress(Vec<String>),
    /// Turns the wheel over this place until the page went so many points to the right and down, or until it ends.
    Scroll {
        at: Point,
        dx: f64,
        dy: f64,
        /// How long that takes, if it goes all the way.
        seconds: f64,
    },
    /// Brings something that is out of sight to where you can see it. This is its number in `Body::whole`.
    Show {
        id: usize,
    },
    Wait(f64),
    Screenshot,
    Terminate {
        success: bool,
        message: Option<String>,
    },
    Bash(String),
}
