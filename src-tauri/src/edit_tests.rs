use super::*;
use crate::model::Settings;

fn seg(start: f64, end: f64, sp: &str, text: &str) -> Segment {
    Segment { start, end, speaker: Some(sp.into()), text: text.into(), confidence: Some(0.9) }
}

fn transcript(segments: Vec<Segment>, words: Vec<Word>, plain: &str) -> Transcript {
    Transcript {
        id: "a1".into(),
        provider: String::new(),
        provider_name: String::new(),
        model: String::new(),
        file_name: String::new(),
        file_path: String::new(),
        file_size: 0,
        created_at: String::new(),
        duration: 9.0,
        language: None,
        confidence: None,
        speakers: vec!["1".into(), "2".into()],
        segments,
        words,
        plain: plain.into(),
        elapsed: 0.0,
        cached: false,
        settings: Settings::new(),
        names: Default::default(),
        edited: false,
    }
}

/// "a b. | c d" by two speakers, one word a second.
fn sample() -> Transcript {
    let line = |at: f64, sp: &str, text: &str| spread(&text.split(' ').collect::<Vec<_>>(), at, at + text.split(' ').count() as f64, Some(sp.into()), Some(0.9));
    transcript(
        vec![seg(0.0, 5.0, "1", "We asked Thomas about it."), seg(5.0, 8.0, "2", "And he agreed.")],
        [line(0.0, "1", "We asked Thomas about it."), line(5.0, "2", "And he agreed.")].concat(),
        "We asked Thomas\n\nabout it. And he agreed.",
    )
}

fn change(t: &mut Transcript, i: usize, text: &str) {
    line(t, i, &text.split_whitespace().collect::<Vec<_>>());
    assert_eq!(join(&t.words), t.segments.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" "));
    assert!(t.words.windows(2).all(|w| w[0].start <= w[1].start), "words out of order");
}

fn times(t: &Transcript) -> Vec<(&str, f64, f64)> {
    t.words.iter().map(|w| (w.text.as_str(), w.start, w.end)).collect()
}

#[test]
fn untouched_words_keep_their_timing() {
    let mut t = sample();
    change(&mut t, 0, "We asked Tomasz about it.");
    assert_eq!(times(&t)[1..4], [("asked", 1.0, 2.0), ("Tomasz", 2.0, 3.0), ("about", 3.0, 4.0)]);
    assert_eq!((t.words[2].confidence, t.words[1].confidence), (None, Some(0.9)));

    change(&mut t, 0, "We asked Tomasz Nowak about all of it.");
    assert_eq!(times(&t)[2..5], [("Tomasz", 2.0, 3.0), ("Nowak", 3.0, 3.0), ("about", 3.0, 4.0)]);
    change(&mut t, 0, "Asked him.");
    assert_eq!(times(&t)[..3], [("Asked", 0.0, 2.5), ("him.", 2.5, 5.0), ("And", 5.0, 6.0)]);
}

#[test]
fn an_empty_line_goes_away() {
    let mut t = sample();
    change(&mut t, 0, "");
    assert_eq!((t.segments.len(), t.plain.as_str()), (1, "And he agreed."));
    assert!(tidy(&t, 0, "And he agreed.", "  ").is_err(), "the last line has to stay");
    assert!(tidy(&t, 0, "Something else", "x").is_err(), "not the line that was on screen");
    assert!(tidy(&t, 1, "", "x").is_err());
}

#[test]
fn plain_text_keeps_its_paragraphs() {
    let mut t = sample();
    t.plain = "We asked Thomas about it.\n\nAnd he agreed.".into();
    t.segments[1].speaker = Some("1".into()); // so only the provider's own text has the break
    change(&mut t, 1, "And she agreed.");
    assert_eq!(t.plain, "We asked Thomas about it.\n\nAnd she agreed.");
}

#[test]
fn a_word_at_the_change_of_line_stays_on_its_own_line() {
    // Both lines meet at 5.0, so by time alone "And" could be on either.
    let t = sample();
    let lines = words_by_line(&t.segments, &t.words);
    assert_eq!(lines.iter().map(|l| join(l)).collect::<Vec<_>>(), ["We asked Thomas about it.", "And he agreed."]);
    assert!(lines[1].iter().all(|w| w.speaker.as_deref() == Some("2")));
}

#[test]
fn works_without_timed_words_or_spaces() {
    let mut t = sample();
    t.words.clear();
    line(&mut t, 0, &["Fixed."]);
    assert_eq!((t.words.len(), t.segments[0].text.as_str()), (0, "Fixed."));

    let mut t = transcript(vec![seg(0.0, 2.0, "1", "今天天气很好。")], spread(&["今天", "天气", "很好。"], 0.0, 2.0, None, None), "今天天气很好。");
    change(&mut t, 0, "今天天气不好。");
    assert_eq!(t.plain, "今天天气不好。");
}

#[test]
fn names() {
    let mut t = sample();
    name(&mut t, &["1".into(), "9".into()], "  Priya   Shah ");
    assert_eq!((label(&t.names, "1"), label(&t.names, "2"), t.names.len()), ("Priya Shah".into(), "Speaker 2".into(), 1));
    // One person the provider split in two reads as one.
    name(&mut t, &["2".into()], "Priya Shah");
    assert_eq!(crate::formats::plain_with_speakers(&t), "Priya Shah: We asked Thomas about it. And he agreed.");
    name(&mut t, &["1".into(), "2".into()], " ");
    assert!(t.names.is_empty());
}

/// Every kind of edit on a real transcript: SAYMOTH_TRANSCRIPTS=<folder> cargo test real_ -- --ignored
#[test]
#[ignore]
fn real_transcripts() {
    for e in std::fs::read_dir(std::env::var("SAYMOTH_TRANSCRIPTS").unwrap()).unwrap().flatten() {
        let Ok(t) = serde_json::from_slice::<Transcript>(&std::fs::read(e.path()).unwrap_or_default()) else { continue };
        assert_eq!(join(&words_by_line(&t.segments, &t.words).concat()), join(&t.words));
        let step = (t.segments.len() / 40).max(1);
        for i in (0..t.segments.len()).step_by(step) {
            let mut c = t.clone();
            let text = format!("Zzz {}", t.segments[i].text.split_whitespace().skip(1).collect::<Vec<_>>().join(" "));
            change(&mut c, i, &text);
            assert_eq!(c.words.len(), t.words.len());
            assert!(c.words.iter().zip(&t.words).all(|(a, b)| a.start == b.start && a.end == b.end));
            assert_eq!(c.plain.matches("\n\n").count(), t.plain.matches("\n\n").count());
        }
    }
}
