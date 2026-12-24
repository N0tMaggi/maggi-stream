use std::thread;

use transcribe_cpp::{
    Error as Engine, LangIdOptions, LangIdSession, LangIdSessionOptions, RunOptions, Session,
    SessionOptions, Task, VadOptions, VadSession,
};

use crate::error::{Error, Result};
use crate::model::Model;
use crate::phrases::Span;
use crate::protocol::Language;

/// Samples per second of everything the models listen to.
pub const RATE: usize = 16_000;

/// Finds speech rather too often than too rarely: a missing sentence is worse than a
/// phrase in which nothing is understood. Measured with two films.
const SPEECH: VadOptions = VadOptions {
    threshold: 0.25,
    neg_threshold: -1.0,
    min_speech_ms: 150,
    min_silence_ms: 300,
    speech_pad_ms: 300,
    max_speech_ms: 12_000,
};
/// Too little to tell a language.
const TOO_SHORT: usize = RATE * 3 / 2;

pub struct Listener {
    speech: VadSession,
    words: Session,
    language: Option<LanguageGuess>,
    spoken: Option<Language>,
    target: Language,
}

/// Which of the two languages it is, more certain with every phrase.
struct LanguageGuess {
    session: LangIdSession,
    german: f32,
    english: f32,
}

impl Listener {
    pub fn load(model: &Model, spoken: Option<Language>, target: Language) -> Result<Self> {
        let n_threads = threads();
        let load = |path| transcribe_cpp::Model::load(path);
        let language = match spoken {
            Some(_) => None,
            None => Some(LanguageGuess {
                session: load(model.language())?
                    .langid_session_with(&LangIdSessionOptions { n_threads })?,
                german: 0.0,
                english: 0.0,
            }),
        };
        Ok(Self {
            speech: load(model.speech())?.vad_session()?,
            words: load(model.words())?.session_with(&SessionOptions {
                n_threads,
                ..SessionOptions::default()
            })?,
            language,
            spoken,
            target,
        })
    }

    /// Where somebody speaks.
    pub fn speech(&mut self, sound: &[f32]) -> Result<Vec<Span>> {
        let found = self.speech.run(sound, &SPEECH)?;
        Ok(found
            .segments
            .iter()
            .map(|s| (s.start_sample.max(0) as usize, s.end_sample.max(0) as usize))
            .map(|(from, to)| (from, to.min(sound.len())))
            .filter(|(from, to)| from < to)
            .collect())
    }

    /// What is said, in the target language. Empty when nothing was understood.
    pub fn words(&mut self, sound: &[f32]) -> Result<String> {
        let spoken = match (&mut self.language, self.spoken) {
            (Some(guess), _) => guess.listen(sound)?,
            (None, spoken) => spoken.unwrap_or(Language::En),
        };
        let translates = spoken != self.target;
        let options = RunOptions {
            task: if translates {
                Task::Translate
            } else {
                Task::Transcribe
            },
            language: Some(spoken.code().into()),
            target_language: translates.then(|| self.target.code().into()),
            ..RunOptions::default()
        };
        match self.words.run(sound, &options) {
            Ok(result) => Ok(result.text),
            // Typical for shouting and music: the model repeats itself without end.
            Err(Engine::OutputRepetition { .. } | Engine::OutputTruncated { .. }) => {
                Ok(String::new())
            }
            Err(Engine::InputTooShort(_)) => Ok(String::new()),
            Err(error) => Err(Error::Engine(error)),
        }
    }
}

impl LanguageGuess {
    fn listen(&mut self, sound: &[f32]) -> Result<Language> {
        if sound.len() >= TOO_SHORT {
            let allowed = Some(vec!["de".into(), "en".into()]);
            let result = self.session.run(sound, &LangIdOptions { allowed })?;
            for candidate in &result.candidates {
                match candidate.code.as_str() {
                    "de" => self.german += candidate.p,
                    "en" => self.english += candidate.p,
                    _ => {}
                }
            }
        }
        Ok(if self.german > self.english {
            Language::De
        } else {
            Language::En
        })
    }
}

/// Leaves half of the processor to the film and everything else.
fn threads() -> i32 {
    let all = thread::available_parallelism().map_or(4, usize::from);
    (all / 2).clamp(2, 8) as i32
}
