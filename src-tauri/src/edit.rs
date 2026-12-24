//! Fixing words and naming speakers by hand.
//!
//! People edit a whole line at a time. Words they didn't touch keep their own
//! timing, so playback and subtitles stay in step with the recording.

use crate::model::{Segment, Transcript, Word};
use crate::providers::plain_from_segments;
use std::collections::BTreeMap;

const LONGEST_NAME: usize = 60;

// ------------------------------------------------------ words of each line

/// The words of every line, as people read them. The timed words are used where
/// they spell out the line. Some providers give a list that doesn't match their
/// text (or none at all); the text wins then, with the timings spread over it.
pub fn words_by_line(segments: &[Segment], words: &[Word]) -> Vec<Vec<Word>> {
    let mut next = 0;
    segments
        .iter()
        .map(|s| {
            let tokens: Vec<&str> = s.text.split_whitespace().collect();
            // Lines usually follow one another word for word. Going by time alone
            // puts a word said right at the change of line on the wrong side.
            let timed = match spelling(&words[next..], &tokens) {
                Some(n) => &words[next..next + n],
                None => {
                    next += words[next..].iter().take_while(|w| w.start < s.start - 0.05).count();
                    let n = spelling(&words[next..], &tokens).unwrap_or_else(|| words[next..].iter().take_while(|w| w.start <= s.end + 0.05).count());
                    &words[next..next + n]
                }
            };
            next += timed.len();
            if timed.iter().flat_map(|w| w.text.split_whitespace()).eq(tokens.iter().copied()) {
                return timed.iter().map(|w| Word { speaker: s.speaker.clone(), ..w.clone() }).collect();
            }
            let (a, b) = match (timed.first(), timed.last()) {
                (Some(f), Some(l)) => (f.start, l.end),
                _ => (s.start, s.end),
            };
            spread(&tokens, a, b, s.speaker.clone(), s.confidence)
        })
        .collect()
}

/// How many of these words, from the first, spell out exactly this text.
fn spelling(words: &[Word], tokens: &[&str]) -> Option<usize> {
    let mut left = tokens;
    for (n, w) in words.iter().enumerate() {
        if left.is_empty() {
            return Some(n);
        }
        for t in w.text.split_whitespace() {
            left = left.strip_prefix(&[t])?;
        }
    }
    left.is_empty().then_some(words.len())
}

/// Words with evenly spread timings.
pub fn spread(tokens: &[&str], start: f64, end: f64, speaker: Option<String>, confidence: Option<f64>) -> Vec<Word> {
    let step = (end - start).max(0.0) / tokens.len().max(1) as f64;
    tokens
        .iter()
        .enumerate()
        .map(|(i, t)| Word { text: t.to_string(), start: start + step * i as f64, end: start + step * (i + 1) as f64, confidence, speaker: speaker.clone() })
        .collect()
}

pub fn join(words: &[Word]) -> String {
    words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------- changing a line

/// A line after someone retyped it, and which words were left alone
/// (pairs of old and new positions, in order).
pub struct Reworded {
    pub words: Vec<Word>,
    pub kept: Vec<(usize, usize)>,
}

pub fn reword(line: &Segment, old: &[Word], new: &[&str]) -> Reworded {
    let kept = unchanged(&old.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(), new);
    let mut words = Vec::with_capacity(new.len());
    let (mut i, mut j) = (0, 0);
    for &(a, b) in kept.iter().chain([&(old.len(), new.len())]) {
        let (was, now) = (&old[i..a], &new[j..b]);
        if was.len() == now.len() {
            words.extend(was.iter().zip(now).map(|(w, t)| Word { text: t.to_string(), confidence: None, speaker: line.speaker.clone(), ..*w }));
        } else {
            let (from, to) = match (was.first(), was.last()) {
                (Some(f), Some(l)) => (f.start, l.end),
                // New words go in the gap between their neighbours.
                _ => {
                    let after = old.get(a).map(|w| w.start);
                    let before = i.checked_sub(1).map(|p| old[p].end);
                    let from = before.unwrap_or(line.start).min(after.unwrap_or(f64::MAX));
                    (from, after.unwrap_or(line.end).max(from))
                }
            };
            words.extend(spread(now, from, to, line.speaker.clone(), None));
        }
        words.extend(old.get(a).cloned());
        (i, j) = (a + 1, b + 1);
    }
    Reworded { words, kept }
}

/// The longest run of words both have, in order.
fn unchanged(a: &[&str], b: &[&str]) -> Vec<(usize, usize)> {
    let head = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (ma, mb) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    let mut out: Vec<_> = (0..head).map(|i| (i, i)).collect();
    // Past this size it's a rewrite, not a fix, and not worth the memory.
    if ma.len() * mb.len() <= 4_000_000 {
        let wide = mb.len() + 1;
        let mut best = vec![0u16; (ma.len() + 1) * wide];
        for i in (0..ma.len()).rev() {
            for j in (0..mb.len()).rev() {
                best[i * wide + j] = if ma[i] == mb[j] { best[(i + 1) * wide + j + 1] + 1 } else { best[(i + 1) * wide + j].max(best[i * wide + j + 1]) };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < ma.len() && j < mb.len() {
            if ma[i] == mb[j] {
                out.push((head + i, head + j));
                (i, j) = (i + 1, j + 1);
            } else if best[(i + 1) * wide + j] >= best[i * wide + j + 1] {
                i += 1;
            } else {
                j += 1;
            }
        }
    }
    out.extend((0..tail).rev().map(|k| (a.len() - 1 - k, b.len() - 1 - k)));
    out
}

/// Check that a line can be changed to this text, and tidy the text.
pub fn tidy<'a>(t: &Transcript, line: usize, was: &str, text: &'a str) -> Result<Vec<&'a str>, String> {
    // Guards against saving onto a different line than the one on screen.
    if t.segments.get(line).is_none_or(|s| s.text != was) {
        return Err("This line has changed since you opened it. Try again.".into());
    }
    let new: Vec<&str> = text.split_whitespace().collect();
    if new.is_empty() && t.segments.len() == 1 {
        return Err("This is the only line, so it can't be left empty.".into());
    }
    Ok(new)
}

/// Replace one line with what the person typed. Nothing typed removes the line.
pub fn line(t: &mut Transcript, line: usize, new: &[&str]) {
    let text = new.join(" ");
    t.plain = plain_with(&t.plain, &t.segments, line, &text);
    if !t.words.is_empty() {
        let mut lines = words_by_line(&t.segments, &t.words);
        lines[line] = reword(&t.segments[line], &lines[line], new).words;
        t.words = lines.into_iter().flatten().collect();
    }
    if new.is_empty() {
        t.segments.remove(line);
    } else {
        t.segments[line].text = text;
    }
}

/// The plain text with one line replaced, keeping the provider's paragraphs.
pub fn plain_with(plain: &str, segments: &[Segment], line: usize, text: &str) -> String {
    let count = |s: &Segment| s.text.split_whitespace().count();
    let from: usize = segments[..line].iter().map(count).sum();
    let n = count(&segments[line]);
    let places = plain.split_whitespace().map(|w| {
        let at = w.as_ptr() as usize - plain.as_ptr() as usize;
        at..at + w.len()
    });
    let words = segments.iter().flat_map(|s| s.text.split_whitespace());
    if n > 0 && !text.is_empty() && words.eq(plain.split_whitespace()) {
        let old: Vec<_> = places.skip(from).take(n).collect();
        let mut new: Vec<String> = text.split_whitespace().map(String::from).collect();
        // A paragraph can also start in the middle of a line.
        let kept = unchanged(&old.iter().map(|r| &plain[r.clone()]).collect::<Vec<_>>(), &text.split_whitespace().collect::<Vec<_>>());
        for k in (1..n).filter(|k| plain[old[k - 1].end..old[*k].start].contains('\n')) {
            if let Some((_, at)) = kept.iter().find(|p| p.0 >= k && p.1 > 0)
                && !new[*at].starts_with('\n')
            {
                new[*at].insert_str(0, "\n\n");
            }
        }
        return format!("{}{}{}", &plain[..old[0].start], new.join(" ").replace(" \n", "\n"), &plain[old[n - 1].end..]);
    }
    let mut segments = segments.to_vec();
    if text.is_empty() {
        segments.remove(line);
    } else {
        segments[line].text = text.into();
    }
    plain_from_segments(&segments)
}

// ----------------------------------------------------------------- speakers

/// What to call a speaker: the name they were given, or "Speaker 1".
pub fn label(names: &BTreeMap<String, String>, speaker: &str) -> String {
    names.get(speaker).cloned().unwrap_or_else(|| format!("Speaker {speaker}"))
}

/// Name speakers (more than one when the provider split a person in two).
/// An empty name goes back to "Speaker 1".
pub fn name(t: &mut Transcript, speakers: &[String], name: &str) {
    let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(LONGEST_NAME).collect();
    for sp in speakers.iter().filter(|s| t.speakers.contains(s)) {
        if name.is_empty() || name == format!("Speaker {sp}") {
            t.names.remove(sp);
        } else {
            t.names.insert(sp.clone(), name.clone());
        }
    }
}

// --------------------------------------------------------------------- undo

/// Everything an edit can change, as it was before.
pub struct Before {
    pub id: String,
    segments: Vec<Segment>,
    words: Vec<Word>,
    plain: String,
    names: BTreeMap<String, String>,
    edited: bool,
}

impl Before {
    pub fn new(t: &Transcript) -> Self {
        Self { id: t.id.clone(), segments: t.segments.clone(), words: t.words.clone(), plain: t.plain.clone(), names: t.names.clone(), edited: t.edited }
    }

    pub fn put_back(self, t: &mut Transcript) {
        (t.segments, t.words, t.plain, t.names, t.edited) = (self.segments, self.words, self.plain, self.names, self.edited);
    }
}

#[cfg(test)]
#[path = "edit_tests.rs"]
mod tests;
