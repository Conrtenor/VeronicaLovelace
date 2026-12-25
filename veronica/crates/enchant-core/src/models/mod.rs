//! Talking to the local model.

pub mod amounts;
pub mod answerer;
pub mod beyond;
pub mod calendar;
pub mod form;
mod icons;
pub mod leaving;
pub mod legs;
pub mod listener;
pub mod looker;
pub mod matcher;
pub mod meaning;
pub mod messages;
pub mod moments;
pub mod order;
pub mod orders;
pub mod page;
pub mod picker;
pub mod places;
pub mod planner;
pub mod reader;
pub mod rows;
pub mod scrolling;
pub mod server;
pub mod sites;
pub mod sorter;
pub mod splitter;
pub mod spots;
pub mod symbols;
pub mod topics;
pub mod typos;
pub mod wording;

/// Lower case, without punctuation.
fn words(text: &str) -> Vec<String> {
    let text = text.to_lowercase();
    let words = text.split(|c: char| !c.is_alphanumeric());
    words.filter(|w| !w.is_empty()).map(str::to_owned).collect()
}

/// What the model is told before a conversation.
fn system(text: &str) -> String {
    format!("<|im_start|>system\n{text}<|im_end|>\n")
}

/// Something said to the model. Its answer comes next.
fn asked(text: &str) -> String {
    format!("<|im_start|>user\n{text}<|im_end|>\n<|im_start|>assistant\n")
}

/// Words the way people type names: "lambalar krali" for "Lambalar Kralı".
pub(crate) fn fold(text: &str) -> Vec<String> {
    let plain = |c: char| match c {
        'ı' | 'İ' | 'î' | 'í' | 'ì' | 'ï' => 'i',
        'ş' | 'Ş' => 's',
        'ğ' | 'Ğ' => 'g',
        'ç' | 'Ç' => 'c',
        'ü' | 'Ü' | 'ú' | 'ù' | 'û' | 'Ú' => 'u',
        'ö' | 'Ö' | 'ó' | 'ò' | 'ô' | 'õ' | 'Ó' => 'o',
        'ä' | 'Ä' | 'á' | 'à' | 'â' | 'ã' | 'å' | 'Á' | 'Å' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'É' => 'e',
        'ñ' | 'Ñ' => 'n',
        other => other,
    };
    words(&text.chars().map(plain).collect::<String>())
}
