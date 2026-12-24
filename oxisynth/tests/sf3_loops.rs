#![cfg(feature = "sf3")]

use std::io::Cursor;

use oxisynth::{InterpolationMethod, MidiEvent, SoundFont, Synth, SynthDescriptor};

fn synth(font: Vec<u8>, interpolation: InterpolationMethod) -> Synth {
    let mut synth = Synth::new(SynthDescriptor {
        reverb_active: false,
        chorus_active: false,
        interpolation,
        ..Default::default()
    })
    .unwrap();
    synth.add_font(SoundFont::load(&mut Cursor::new(font)).unwrap(), true);
    synth
}

fn render(synth: &mut Synth, frames: usize) -> Vec<f32> {
    let mut samples = vec![0f32; frames * 2];
    synth.write(samples.as_mut_slice());
    samples.chunks(2).map(|frame| frame[0]).collect()
}

fn note_on(synth: &mut Synth, key: u8) {
    let on = MidiEvent::NoteOn {
        channel: 0,
        key,
        vel: 100,
    };
    synth.send_event(on).unwrap();
}

/// The number of points in each sample of Boomwhacker.
const POINTS: usize = 75403;

/// Boomwhacker with its samples looped.
fn looped(kind: &str) -> Vec<u8> {
    let mut font = std::fs::read(format!("../testdata/Boomwhacker.{kind}")).unwrap();
    let igen = font.windows(4).rposition(|w| w == b"igen").unwrap() + 8;
    // Sample modes 1 in place of each zone's pan.
    for zone in [0, 8] {
        font[igen + zone..igen + zone + 4].copy_from_slice(&[54, 0, 1, 0]);
    }
    font
}

/// The same instrument as SF2 and as SF3, its whole sample made a loop. After two
/// rounds they are still in step.
#[test]
fn a_loop_of_the_whole_sample_is_kept() {
    let [sf2, sf3] = ["sf2", "sf3"].map(|kind| {
        let mut synth = synth(looped(kind), InterpolationMethod::default());
        note_on(&mut synth, 60);
        render(&mut synth, POINTS * 3)
    });
    let energy = |samples: &mut dyn Iterator<Item = f32>| samples.map(|s| s * s).sum::<f32>();
    let last = POINTS * 2..;
    let sound = energy(&mut sf2[last.clone()].iter().copied());
    let difference = energy(&mut sf2[last.clone()].iter().zip(&sf3[last]).map(|(a, b)| a - b));
    assert!(difference < sound * 0.05, "{difference} of {sound}");
}

/// The interpolation must not read before the first or after the last point.
#[test]
fn loops_at_the_edges_of_a_sample_play() {
    let points = POINTS as u32;
    let mut loops = vec![(0, 333), (0, points)];
    loops.extend((1..8).flat_map(|len| [(0, len), (points - len, points)]));

    for (start, end) in loops {
        let mut font = looped("sf3");
        let shdr = font.windows(4).rposition(|w| w == b"shdr").unwrap() + 8;
        for header in [shdr, shdr + 46] {
            font[header + 28..header + 32].copy_from_slice(&start.to_le_bytes());
            font[header + 32..header + 36].copy_from_slice(&end.to_le_bytes());
        }
        for interpolation in [
            InterpolationMethod::None,
            InterpolationMethod::Linear,
            InterpolationMethod::FourthOrder,
            InterpolationMethod::SeventhOrder,
        ] {
            let mut synth = synth(font.clone(), interpolation);
            note_on(&mut synth, 77);
            let samples = render(&mut synth, POINTS / 2);
            assert!(samples.iter().any(|v| *v != 0.0));
        }
    }
}
