use super::*;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("saymoth-rec-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn tone(rate: u32, from: usize, n: usize, ch: usize) -> Vec<f32> {
    (from..from + n).flat_map(|i| std::iter::repeat_n((i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 0.5, ch)).collect()
}

/// Run the real writer thread, with `play` standing in for the microphone.
fn record(part: &Path, rate: u32, ch: usize, play: impl FnOnce(&mut Feed, &Sender<Cmd>)) -> Vec<Tick> {
    let (mut feed, ring, shared) = channel(rate, ch);
    let (cmd, cmds) = mpsc::channel();
    let out = wav::Writer::create(part, rate).unwrap();
    let ticks = Arc::new(Mutex::new(vec![]));
    let t2 = ticks.clone();
    let h = std::thread::spawn(move || write_loop(ring, shared, cmds, out, move |t| t2.lock().unwrap().push(t), |_| {}));
    play(&mut feed, &cmd);
    cmd.send(Cmd::Stop).unwrap();
    h.join().unwrap().unwrap();
    let v = ticks.lock().unwrap().clone();
    v
}

#[test]
fn keeps_every_sample_in_order() {
    let d = temp("order");
    let part = d.join("a.part");
    let all = tone(48_000, 0, 480 * 300, 1);
    record(&part, 48_000, 2, |feed, _| {
        for (i, c) in tone(48_000, 0, 480 * 300, 2).chunks(960).enumerate() {
            feed.push(c);
            if i % 20 == 0 {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    });
    let mut r = wav::Reader::open(&part).unwrap();
    assert_eq!((r.rate, r.len), (48_000, all.len() as u64));
    let mut got = vec![];
    r.read(all.len(), &mut got).unwrap();
    assert!(got.iter().zip(&all).all(|(a, b)| (a - b).abs() < 1e-3));
}

#[test]
fn pause_leaves_no_gap_and_reads_whole_numbers() {
    let d = temp("pause");
    let part = d.join("a.part");
    let ticks = record(&part, 16_000, 1, |feed, cmd| {
        let push = |feed: &mut Feed, n: usize| feed.push(&vec![16_384i16; n]);
        push(feed, 8000);
        std::thread::sleep(Duration::from_millis(80));
        cmd.send(Cmd::Pause(true)).unwrap();
        std::thread::sleep(Duration::from_millis(80));
        push(feed, 8000); // said while paused: not kept
        cmd.send(Cmd::Pause(false)).unwrap();
        std::thread::sleep(Duration::from_millis(80));
        push(feed, 4000);
    });
    let r = wav::Reader::open(&part).unwrap();
    assert_eq!(r.len, 12_000);
    assert!(ticks.iter().any(|t| t.paused));
    assert!((ticks[1..].iter().map(|t| t.peak).fold(0.0, f32::max) - 0.5).abs() < 0.01);
}

#[test]
fn a_full_buffer_becomes_silence_not_a_shorter_file() {
    let d = temp("full");
    let part = d.join("a.part");
    let rate = 8_000;
    record(&part, rate, 1, |feed, _| {
        // 12 seconds at once into a 10-second buffer.
        feed.push(&vec![0.25f32; rate as usize * 12]);
        std::thread::sleep(Duration::from_millis(120));
    });
    assert!((wav::Reader::open(&part).unwrap().seconds() - 12.0).abs() < 0.01);
}

#[test]
fn losing_the_microphone_keeps_the_recording() {
    let d = temp("lost");
    let part = d.join("a.part");
    let ticks = record(&part, 16_000, 1, |feed, _| {
        feed.push(&vec![0.2f32; 16_000]);
        *feed.shared.fault.lock().unwrap() = Some("The microphone was disconnected.".into());
        std::thread::sleep(Duration::from_millis(120));
    });
    assert_eq!(ticks.iter().filter(|t| t.stopped.is_some()).count(), 1);
    let rec = complete(&part).unwrap();
    assert_eq!((rec.duration, rec.name.as_str()), (1.0, "a"));
}

/// A crash: the process stops with no goodbye. Uses the file exactly as it
/// is on disk part-way through, with a header that's out of date.
#[test]
fn recovers_after_a_crash() {
    let d = temp("crash");
    let live = d.join("Recording x.part");
    let mut w = wav::Writer::create(&live, 48_000).unwrap();
    w.write(&vec![0.1; 48_000 * 2]).unwrap();
    w.checkpoint().unwrap();
    w.write(&vec![0.1; 48_000]).unwrap();
    std::mem::forget(w); // never finished, never flushed
    assert!(recover(&d).is_empty(), "a file still being written is left alone");
    let old = std::time::SystemTime::now() - Duration::from_secs(60);
    std::fs::File::options().append(true).open(&live).unwrap().set_modified(old).unwrap();
    let got = recover(&d);
    assert_eq!(got.len(), 1);
    assert!(got[0].duration >= 2.0 && got[0].duration <= 3.0, "{}", got[0].duration);
    assert!(!live.exists() && list(&d).len() == 1);
}

#[test]
fn names_stay_inside_the_folder() {
    let d = temp("names");
    let mut w = wav::Writer::create(&d.join("One.wav"), 48_000).unwrap();
    w.write(&vec![0.1; 48_000]).unwrap();
    w.finish().unwrap();
    for bad in ["../One", "/etc/passwd", "a\\b", "", ".One", "C:x"] {
        assert!(find(&d, bad).is_err(), "{bad}");
    }
    let copy = cleaned(&d, "One", "low", false, |_| true).unwrap();
    assert!(copy.is_file());
    let (r, moved) = rename(&d, "One", " Team: sync/Dec ").unwrap();
    assert_eq!((r.name.as_str(), moved.len()), ("Team- sync-Dec", 2));
    assert!(moved.iter().all(|(a, b)| !a.exists() && b.exists()));
}

fn rms_db(x: &[f32]) -> f32 {
    10.0 * (x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32).max(1e-12).log10()
}

fn load(p: &Path) -> Vec<f32> {
    let mut r = wav::Reader::open(p).unwrap();
    let mut v = vec![];
    r.read(r.len as usize, &mut v).unwrap();
    v
}

/// Noise-reduce real speech with steady noise added, and measure the result.
#[test]
fn noise_goes_down_and_speech_stays() {
    let d = temp("noise");
    // The bundled clip, whatever its header says, read through ffmpeg if there.
    let Some(ff) = crate::providers::audio::system_ffmpeg() else { return };
    let src = d.join("src.wav");
    std::fs::write(&src, crate::TEST_CLIP).unwrap();
    for rate in [48_000u32, 44_100, 16_000] {
        let plain = d.join(format!("p{rate}.wav"));
        let ok = std::process::Command::new(&ff)
            .args(["-loglevel", "error", "-y", "-i"]).arg(&src)
            .args(["-af", "adelay=1000,apad=pad_dur=2", "-ar", &rate.to_string(), "-ac", "1", "-c:a", "pcm_s16le", "-fflags", "+bitexact", "-flags:a", "+bitexact", "-map_metadata", "-1"])
            .arg(&plain).status().unwrap();
        assert!(ok.success());
        let speech = load(&plain);
        let mut seed = 1u32;
        let mut low = 0f32;
        let noisy: Vec<f32> = speech.iter().map(|s| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            low += 0.2 * ((seed >> 8) as f32 / 8_388_608.0 - 1.0 - low); // fan-like
            s + low * 0.06
        }).collect();
        let name = format!("n{rate}");
        let mut w = wav::Writer::create(&d.join(format!("{name}.wav")), rate).unwrap();
        w.write(&noisy).unwrap();
        w.finish().unwrap();

        // The last 1.5 s has no speech, so it's all noise.
        let quiet = |v: &[f32], r: u32| rms_db(&v[v.len() - r as usize * 3 / 2..v.len() - r as usize / 4]);
        let voice = |v: &[f32], r: u32| rms_db(&v[r as usize..v.len() - r as usize * 2]);
        let before = (quiet(&noisy, rate), voice(&noisy, rate));
        let mut last = 0.0;
        for level in ["low", "medium", "high"] {
            let out = load(&cleaned(&d, &name, level, false, |_| true).unwrap());
            let want = (noisy.len() as f64 * 48_000.0 / rate as f64).round() as usize;
            assert_eq!(out.len(), want, "same length");
            let cut = before.0 - quiet(&out, 48_000);
            let kept = voice(&out, 48_000) - before.1;
            println!("{rate} Hz {level}: noise -{cut:.1} dB, speech {kept:+.1} dB");
            assert!(cut > last + 4.0, "{level} removes more than the one below");
            assert!(kept > -4.0, "speech kept");
            last = cut;
        }
        assert!(last > 25.0);

        // Same moment in both files, or timestamps and comparing would be off.
        let out = load(&cleaned(&d, &name, "medium", false, |_| true).unwrap());
        if rate == 48_000 {
            let best = (-1200i64..=1200).max_by(|a, b| {
                let c = |lag: i64| (48_000..192_000usize).step_by(3).map(|i| speech[i] * out[(i as i64 + lag) as usize]).sum::<f32>();
                c(*a).total_cmp(&c(*b))
            }).unwrap();
            println!("offset {best} samples");
            assert!(best.abs() < 48, "within a millisecond");
        }
    }
}

#[test]
fn evens_out_a_quiet_speaker() {
    let d = temp("even");
    let Some(ff) = crate::providers::audio::system_ffmpeg() else { return };
    std::fs::write(d.join("src.wav"), crate::TEST_CLIP).unwrap();
    // Loud, then the same words 18 dB quieter.
    let ok = std::process::Command::new(&ff).args(["-loglevel", "error", "-y", "-i"]).arg(d.join("src.wav"))
        .args(["-filter_complex", "[0]aresample=48000,asplit[a][b];[b]volume=-18dB[q];[a][q]concat=n=2:v=0:a=1", "-ac", "1", "-c:a", "pcm_s16le", "-fflags", "+bitexact", "-flags:a", "+bitexact", "-map_metadata", "-1"])
        .arg(d.join("two.wav")).status().unwrap();
    assert!(ok.success());
    let gap = |v: &[f32]| rms_db(&v[..v.len() / 2]) - rms_db(&v[v.len() * 6 / 10..]);
    let before = load(&d.join("two.wav"));
    let after = load(&cleaned(&d, "two", "off", true, |_| true).unwrap());
    println!("difference {:.1} dB → {:.1} dB", gap(&before), gap(&after));
    assert!(gap(&after) < gap(&before) - 8.0);
    assert!(after.iter().all(|s| s.abs() <= 1.0));
}

/// Records into $SAYMOTH_KILL_DIR until the process is killed. Paired with
/// `after_kill` to try a real crash:
///   SAYMOTH_KILL_DIR=/tmp/x cargo test --lib record_until_killed -- --ignored & sleep 5; kill -9 …
#[test]
#[ignore]
fn record_until_killed() {
    let d = PathBuf::from(std::env::var("SAYMOTH_KILL_DIR").unwrap());
    std::fs::write(d.join("pid"), std::process::id().to_string()).unwrap();
    record(&d.join("Killed.part"), 48_000, 1, |feed, _| {
        for i in 0..6000 {
            feed.push(&tone(48_000, i * 480, 480, 1));
            std::thread::sleep(Duration::from_millis(10));
        }
    });
}

#[test]
#[ignore]
fn after_kill() {
    let d = PathBuf::from(std::env::var("SAYMOTH_KILL_DIR").unwrap());
    let got = recover(&d);
    println!("recovered {:?}", got);
    assert_eq!(got.len(), 1);
    let v = load(Path::new(&got[0].path));
    let want = tone(48_000, 0, v.len(), 1);
    assert!(v.iter().zip(&want).all(|(a, b)| (a - b).abs() < 1e-3), "every sample intact");
}

/// How long an hour takes. Run with --release.
#[test]
#[ignore]
fn an_hour_of_cleaning() {
    let d = temp("hour");
    let mut w = wav::Writer::create(&d.join("h.wav"), 44_100).unwrap();
    let block = tone(44_100, 0, 44_100, 1);
    for _ in 0..600 {
        w.write(&block).unwrap();
    }
    w.finish().unwrap();
    let t = Instant::now();
    cleaned(&d, "h", "high", true, |_| true).unwrap();
    println!("10 minutes took {:.1}s", t.elapsed().as_secs_f64());
    let _ = std::fs::remove_dir_all(&d);
}

/// Lists the microphones on this computer without opening any of them.
#[test]
#[ignore]
fn list_microphones() {
    println!("access: {}", permission::state());
    for m in mics() {
        println!("{m:?}", m = (&m.name, m.default, &m.id));
    }
}

/// The whole recorder against a virtual device that hears only what's played
/// into it, such as BlackHole. Needs ffmpeg built with audiotoolbox:
///   SAYMOTH_LOOPBACK="BlackHole 2ch" SAYMOTH_LOOPBACK_OUT=<ffmpeg index> \
///     cargo test --lib through_a_real_device -- --ignored --nocapture
#[test]
#[ignore]
fn through_a_real_device() {
    let want = std::env::var("SAYMOTH_LOOPBACK").unwrap();
    let mic = mics().into_iter().find(|m| m.name == want).expect("loopback device");
    let d = temp("device");
    std::fs::write(d.join("src.bin"), crate::TEST_CLIP).unwrap();
    let ticks = Arc::new(Mutex::new(vec![]));
    let t2 = ticks.clone();
    let s = start(&d, Some(mic.id), move |t| t2.lock().unwrap().push(t)).unwrap();
    let ok = std::process::Command::new(crate::providers::audio::system_ffmpeg().unwrap())
        .args(["-loglevel", "error", "-i"]).arg(d.join("src.bin"))
        .args(["-f", "audiotoolbox", "-audio_device_index", &std::env::var("SAYMOTH_LOOPBACK_OUT").unwrap(), "-"]).status().unwrap();
    assert!(ok.success());
    s.pause(true);
    std::thread::sleep(Duration::from_millis(1500));
    s.pause(false);
    std::thread::sleep(Duration::from_millis(1000));
    let r = finish(s, true).unwrap().unwrap();
    let ticks = ticks.lock().unwrap();
    let peak = ticks.iter().map(|t| t.peak).fold(0.0, f32::max);
    println!("{} | {:.2}s | {} updates | loudest {peak:.2} | {:?}", r.name, r.duration, ticks.len(), ticks.iter().filter_map(|t| t.stopped.clone()).collect::<Vec<_>>());
    let copy = cleaned(&d, &r.name, "medium", true, |_| true).unwrap();
    println!("files: {} | {}", r.path, copy.display());
    assert!(peak > 0.002, "heard something");
}

/// Discarding while the sound is still being cleaned must leave nothing behind.
/// Ignored because it puts a small file in the real Trash.
#[test]
#[ignore]
fn discard_while_cleaning() {
    let d = temp("discard");
    let name = "saymoth-test-discard";
    let mut w = wav::Writer::create(&d.join(format!("{name}.wav")), 48_000).unwrap();
    w.write(&tone(48_000, 0, 48_000 * 20, 1)).unwrap();
    w.finish().unwrap();
    cleaned(&d, name, "low", false, |_| true).unwrap();
    let mut gone = false;
    let out = cleaned(&d, name, "medium", false, |p| {
        if p > 0.3 && !gone {
            gone = true;
            delete(&d, name).unwrap();
        }
        true
    });
    assert!(gone);
    assert!(out.is_err(), "no copy of a discarded recording");
    assert!(list(&d).is_empty());
    assert_eq!(std::fs::read_dir(cleaned_dir(&d)).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(&d);
}
