use std::path::Path;
use std::sync::Arc;

use image::RgbImage;
use image::imageops::{self, FilterType};
use rten::{Model, RunOptions, ThreadPool};
use rten_tensor::NdTensor;
use rten_tensor::prelude::*;

use crate::ocr::to_tensor;

const LINE_HEIGHT: u32 = 48;
const NOTHING: usize = 0;
const WIDEST_SPACE: f32 = 1.3;
const SURE: f32 = 0.6;

/// A language pack: reads one line of text.
pub struct Recognizer {
    model: Model,
    letters: Vec<&'static str>,
}

/// `left` and `right` are places in the line, from 0 to 1, in the spaces around the word.
#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub text: String,
    pub left: f32,
    pub right: f32,
    /// How sure the model is of the least certain letter, from 0 to 1.
    pub score: f32,
}

/// What a pack made of a line.
pub struct Line {
    pub words: Vec<Word>,
    /// The widest place without letters, compared to the height of the line.
    pub widest_gap: f32,
}

impl Line {
    pub fn text(&self) -> String {
        let words: Vec<&str> = self.words.iter().map(|word| word.text.as_str()).collect();
        words.join(" ")
    }

    /// Packs skip letters that they do not know, or are unsure about them.
    pub fn is_complete(&self) -> bool {
        self.widest_gap < WIDEST_SPACE && self.words.iter().all(|word| word.score > SURE)
    }

    /// Whether a part of a line is in the alphabet of the pack. Its first and last words can be cut.
    pub fn is_likely(&self) -> bool {
        let words = match self.words.as_slice() {
            [_, inner @ .., _] if !inner.is_empty() => inner,
            words => words,
        };
        let sure = words.iter().filter(|word| word.score > SURE).count();
        self.widest_gap < WIDEST_SPACE && sure * 2 > words.len()
    }
}

impl Word {
    fn starting_at(left: f32) -> Self {
        Self {
            text: String::new(),
            left,
            right: 1.0,
            score: 1.0,
        }
    }
}

impl Recognizer {
    /// `letters` has everything that the model knows, one on each line.
    pub fn load(model: &Path, letters: &'static str) -> Result<Self, String> {
        Ok(Self {
            model: Model::load_file(model)
                .map_err(|e| format!("Failed to load {}: {e}", model.display()))?,
            letters: letters.lines().collect(),
        })
    }

    pub fn read(&self, line: &RgbImage, threads: &Arc<ThreadPool>) -> Result<Line, String> {
        let width = (LINE_HEIGHT as f32 * line.width() as f32 / line.height() as f32).ceil();
        let width = (width as u32).max(LINE_HEIGHT);
        let line = imageops::resize(line, width, LINE_HEIGHT, FilterType::Triangle);
        let input = to_tensor(&line, [0.5; 3], [0.5; 3]);
        let output = {
            let options = RunOptions::default().with_thread_pool(Some(threads.clone()));
            self.model.run_one(input.into(), Some(options))
        };
        let scores: NdTensor<f32, 3> = output
            .map_err(|e| format!("Failed to read text: {e}"))?
            .try_into()
            .map_err(|e| format!("Unexpected text scores: {e}"))?;

        let [_, steps, classes] = scores.shape();
        let scores = scores.to_vec();
        let best = |step: &[f32]| (0..classes).max_by(|a, b| step[*a].total_cmp(&step[*b]));
        let best: Vec<usize> = scores.chunks(classes).filter_map(best).collect();
        let place = |step: usize| step as f32 / steps as f32;

        let mut words = Vec::new();
        let mut word = Word::starting_at(0.0);
        let mut widest_gap = 0;
        let mut last_letter = 0;
        for (step, &class) in best.iter().enumerate() {
            let is_repeated = step > 0 && best[step - 1] == class;
            if class == NOTHING || is_repeated {
                continue;
            }
            // The class after the last letter is a space.
            match self.letters.get(class - 1) {
                Some(&letter) if letter != " " => {
                    widest_gap = widest_gap.max(step - last_letter);
                    last_letter = step;
                    word.text.push_str(letter);
                    let repeats = best[step..].iter().take_while(|next| **next == class);
                    let score = |step: usize| scores[step * classes + class];
                    let sure = (step..step + repeats.count())
                        .map(score)
                        .fold(0.0, f32::max);
                    word.score = word.score.min(sure);
                }
                _ => {
                    word.right = place(step + 1);
                    words.push(std::mem::replace(&mut word, Word::starting_at(place(step))));
                }
            }
        }
        words.push(word);
        words.retain(|word| !word.text.is_empty());
        widest_gap = widest_gap.max(steps - last_letter);
        Ok(Line {
            words,
            widest_gap: place(widest_gap) * width as f32 / LINE_HEIGHT as f32,
        })
    }
}
