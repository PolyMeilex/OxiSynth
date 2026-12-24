use std::io::Cursor;

use oxisynth::{MidiEvent, SoundFont, Synth, SynthDescriptor};

fn control(synth: &mut Synth, ctrl: u8, value: u8) {
    let event = MidiEvent::ControlChange {
        channel: 0,
        ctrl,
        value,
    };
    synth.send_event(event).unwrap();
}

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

#[test]
fn coarse_tuning_goes_down() {
    let font = std::fs::read("../testdata/sin.sf2").unwrap();
    let mut synth = synth(font);
    note_on(&mut synth);
    render(&mut synth, 4096);
    let normal = rises(&render(&mut synth, 44100));

    // Registered parameter 2, twelve semitones below the center of 64.
    for (ctrl, value) in [(101, 0), (100, 2), (6, 52)] {
        control(&mut synth, ctrl, value);
    }
    let lower = rises(&render(&mut synth, 44100));
    assert!(lower.abs_diff(normal / 2) <= 2, "{normal} {lower}");
}

#[test]
fn an_nrpn_out_of_range_is_ignored() {
    let mut synth = synth(std::fs::read("../testdata/sin.sf2").unwrap());
    control(&mut synth, 99, 120);
    // Each 102 adds 10000 to the generator's number.
    for lsb in [102, 102, 102, 102, 0] {
        control(&mut synth, 98, lsb);
    }
    control(&mut synth, 6, 0);
}

#[test]
fn all_sound_off_ends_sustained_notes() {
    let mut synth = synth(std::fs::read("../testdata/sin.sf2").unwrap());
    control(&mut synth, 64, 127);
    note_on(&mut synth);
    let off = MidiEvent::NoteOff {
        channel: 0,
        key: 60,
    };
    synth.send_event(off).unwrap();
    render(&mut synth, 44100);
    assert!(!is_silent(&render(&mut synth, 4096)));
    control(&mut synth, 120, 0);
    render(&mut synth, 4096);
    assert!(is_silent(&render(&mut synth, 4096)));
}
