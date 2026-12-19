//! Output writers, and the registry they are derived from.

pub mod cues;
pub mod srt;
pub mod txt;

/// One timed line, produced either by the ASR or by a YouTube caption track.
///
/// `chunk` is the 240-second ASR block that produced the cue (0 for a caption track). It is what
/// makes a run resumable: a block only appears in the registry once it was transcribed whole, so
/// the next run starts at `max(chunk) + 1` instead of redoing the file.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Cue {
    pub start: f32,
    pub end: f32,
    pub text: String,
    #[serde(default)]
    pub chunk: usize,
}

impl Cue {
    /// A cue built directly from one ASR token.
    ///
    /// Kept for the caption path, where a token already is a whole subtitle line. The ASR path
    /// does not use it: it groups word tokens with [`cues_from_words`], because one word is not a
    /// cue.
    #[allow(dead_code)]
    pub fn from_token(t: &parakeet_rs::TimedToken, chunk: usize) -> Self {
        Cue {
            start: t.start,
            end: t.end,
            text: t.text.clone(),
            chunk,
        }
    }
}

/// Longest a cue's text may be, in characters.
///
/// A subtitle line is ~42 characters; 84 is two full lines, which is the most a viewer can read
/// at once. The cap is what stops one cue from swallowing a minute of speech.
pub const MAX_CUE_CHARS: usize = 84;

/// Shortest a cue's text should be before a pause is allowed to close it, in characters.
///
/// Without this floor every hesitation became a cue of its own -- "a", "nunca é" -- which reads
/// worse than a slightly longer line. A pause only ends a cue once there is something to read.
const MIN_CUE_CHARS: usize = 24;

/// Longest a cue may last, in seconds.
///
/// Above ~7 s the line changes while the eye is still on the previous one. When the speech has
/// no pause to break at, the length is what has to break it. 8.5 rather than 7 because a cut at
/// 7 s kept landing in the middle of a clause ("a coletividade da sala" / "deles e como").
pub const MAX_CUE_SECONDS: f32 = 8.5;

/// Tokens that attach to the previous word instead of starting a new one.
///
/// The model emits punctuation as its own token, so joining naively produced "aqui ,".
fn is_attached(word: &str) -> bool {
    matches!(word, "," | "." | "!" | "?" | ";" | ":" | ")" | "]" | "}" | "%" | "…")
}

/// A silence longer than this is a natural place to end a cue, even mid-sentence.
///
/// Word timestamps carry gaps between words that are articulation, not silence; 0.9 s is long
/// enough that the speaker actually stopped.
const PAUSE_SECONDS: f32 = 0.9;

/// End punctuation: a cue may close here even without a long pause, because the sentence ended.
const SENTENCE_END: [char; 4] = ['.', '!', '?', '…'];

/// Group word-level ASR tokens into subtitle-sized cues.
///
/// The model is run with `TimestampMode::Words`, so each token is already a word with its own
/// time. Deciding where a cue ends is then this function's job, and it ends one at the first of:
///
/// * a pause longer than [`PAUSE_SECONDS`] -- the speaker breathed, so the line can change;
/// * the text reaching [`MAX_CUE_CHARS`];
/// * the cue reaching [`MAX_CUE_SECONDS`].
///
/// Splitting the text is not the same as splitting the audio: the words and their times are the
/// model's, untouched. Only the boundaries between cues are decided here -- which is exactly the
/// decision that belongs to the instrument and not to a script run afterwards.
pub fn cues_from_words(tokens: &[parakeet_rs::TimedToken], chunk: usize) -> Vec<Cue> {
    let mut cues = Vec::new();
    let mut text = String::new();
    let mut start: Option<f32> = None;
    let mut end = 0.0f32;

    // A word token carries its own leading space; joining is concatenation, and the trim below
    // cleans the first one.
    let flush = |cues: &mut Vec<Cue>, text: &mut String, start: Option<f32>, end: f32| {
        let cleaned = text.trim();
        if let Some(s) = start {
            if !cleaned.is_empty() {
                cues.push(Cue {
                    start: s,
                    end,
                    text: cleaned.to_string(),
                    chunk,
                });
            }
        }
        text.clear();
    };

    for token in tokens {
        let word = token.text.trim();
        if word.is_empty() {
            continue;
        }

        let would_be = if text.is_empty() {
            word.len()
        } else {
            text.trim_end().len() + 1 + word.len()
        };
        let would_last = match start {
            Some(s) => token.end - s,
            None => 0.0,
        };
        let pause = end > 0.0 && token.start - end > PAUSE_SECONDS;
        // A finished sentence is also a place to close, but only once there is a real line.
        let sentence_done = text
            .trim_end()
            .chars()
            .last()
            .is_some_and(|c| SENTENCE_END.contains(&c));
        let enough_to_read = text.trim_end().len() >= MIN_CUE_CHARS;

        // Close the cue before adding this word when a limit is already met. A pause or a full
        // stop only closes it once the line has something in it; the size and time caps always do.
        let too_long = would_be > MAX_CUE_CHARS || would_last > MAX_CUE_SECONDS;
        let break_at_pause = (pause || sentence_done) && enough_to_read && start.is_some();

        if start.is_some() && (too_long || break_at_pause) {
            flush(&mut cues, &mut text, start, end);
            start = None;
        }

        if start.is_none() {
            start = Some(token.start);
        }
        if !text.is_empty() && !is_attached(word) {
            text.push(' ');
        }
        text.push_str(word);
        end = token.end;
    }

    flush(&mut cues, &mut text, start, end);
    cues
}
