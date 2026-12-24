use std::io::Cursor;

use oxisynth::{MidiEvent, SoundFont, Synth, SynthDescriptor};

fn synth(font: Vec<u8>) -> Synth {
    let mut synth = Synth::new(SynthDescriptor {
        reverb_active: false,
        chorus_active: false,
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

fn note_on(synth: &mut Synth) {
    let on = MidiEvent::NoteOn {
        channel: 0,
        key: 60,
        vel: 100,
    };
    synth.send_event(on).unwrap();
}

/// How often the wave rises through zero.
fn rises(samples: &[f32]) -> usize {
    let rises = samples.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0);
    rises.count()
}

fn is_silent(samples: &[f32]) -> bool {
    samples.iter().all(|sample| sample.abs() < 1e-5)
}

/// `testdata/sin.sf2` with other generators in place of the first ones of its
/// instrument, which are the modulation LFO's and envelope's.
fn font_with(generators: &[(u16, i16)]) -> Vec<u8> {
    let mut font = std::fs::read("../testdata/sin.sf2").unwrap();
    let igen = font.windows(4).rposition(|w| w == b"igen").unwrap() + 8;
    for (i, (generator, amount)) in generators.iter().enumerate() {
        let at = igen + i * 4;
        font[at..at + 2].copy_from_slice(&generator.to_le_bytes());
        font[at + 2..at + 4].copy_from_slice(&amount.to_le_bytes());
    }
    font
}

const KEY_NUM: u16 = 46;

#[test]
fn a_zone_with_a_forced_key_sounds_as_that_key() {
    let frequency = |font| {
        let mut synth = synth(font);
        note_on(&mut synth);
        render(&mut synth, 4096);
        rises(&render(&mut synth, 44100))
    };
    let normal = frequency(font_with(&[]));
    let forced = frequency(font_with(&[(KEY_NUM, 72)]));
    assert!(forced.abs_diff(normal * 2) <= 2, "{normal} {forced}");
}

#[test]
fn a_note_off_ends_a_zone_with_a_forced_key() {
    let mut synth = synth(font_with(&[(KEY_NUM, 72)]));
    note_on(&mut synth);
    assert!(!is_silent(&render(&mut synth, 44100)));
    let off = MidiEvent::NoteOff {
        channel: 0,
        key: 60,
    };
    synth.send_event(off).unwrap();
    render(&mut synth, 44100);
    assert!(is_silent(&render(&mut synth, 4096)));
}
