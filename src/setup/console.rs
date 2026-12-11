//! The first run at a terminal: numbered questions on standard output, answers typed back,
//! and the progress bars `opentank unpack` draws.

use std::error::Error;
use std::path::{Path, PathBuf};

use super::Asker;
use super::plan::{self, Answer, Question};
use super::search::Source;
use crate::movies::{self, read_answer};

/// What the player is asked for when choosing an image.
const PATH_QUESTION: &str = "The image's .mds or .cue, or the folder of a mounted CD: ";

/// The first run's front at a terminal.
#[derive(Debug)]
pub struct Console;

impl Asker for Console {
    fn ask(&mut self, question: &Question<Answer>) -> Result<Answer, Box<dyn Error>> {
        println!("\n{}\n", question.text);
        for (number, (label, _)) in (1..).zip(&question.answers) {
            println!("  {number}. {label}");
        }
        let prompt = format!("\nChoose 1 to {}: ", question.answers.len());
        loop {
            let Some(line) = read_answer(&prompt)? else {
                return Ok(question.dismissed().unwrap_or(Answer::Quit));
            };
            if let Some(answer) = plan::numbered(question, &line) {
                return Ok(answer);
            }
        }
    }

    fn choose(&mut self) -> Result<Option<PathBuf>, Box<dyn Error>> {
        Ok(read_answer(PATH_QUESTION)?.and_then(|line| plan::typed_path(&line)))
    }

    fn tell(&mut self, message: &str) {
        println!("\n{message}");
    }

    fn unpack(&mut self, source: &Source, output: &Path) -> Result<(), Box<dyn Error>> {
        println!("\nUnpacking {}", source.path().display());
        super::unpack(source, output, &crate::unpack::Bar::new())
    }

    fn movies(&mut self, output: &Path) -> Result<(), Box<dyn Error>> {
        movies::transcode(output, &movies::Options::default())
    }
}
