use std::io::Cursor;

use oxisynth::{MidiEvent, SoundFont, Synth, SynthDescriptor};

/// One second of `key` on `testdata/sin.sf2`, a sine wave, left channel.
/// `patch` can change the file first.
fn sine(key: u8, vel: u8, patch: impl Fn(&mut Vec<u8>)) -> Vec<f32> {
    let mut font = std::fs::read("../testdata/sin.sf2").unwrap();
    patch(&mut font);
    let mut synth = Synth::new(SynthDescriptor {
        reverb_active: false,
        chorus_active: false,
        ..Default::default()
    })
    .unwrap();
    synth.add_font(SoundFont::load(&mut Cursor::new(font)).unwrap(), true);

    let channel = 0;
    synth
        .send_event(MidiEvent::NoteOn { channel, key, vel })
        .unwrap();
    let mut samples = [0f32; 44100 * 2];
    synth.write(samples.as_mut());
    samples.iter().step_by(2).copied().collect()
}

#[test]
fn scale_tuning_keeps_the_pitch_of_the_root_key() {
    // In the zone of all keys, the modulation envelope's release (30)
    // becomes a scale tuning (56) of 0: each key plays the root key's
    // pitch. It is key 57 for this key, 220 Hz.
    let no_scale = |font: &mut Vec<u8>| {
        let release = [30, 0, 0xce, 0xfb];
        let at = font.windows(4).rposition(|w| w == release).unwrap();
        font[at..at + 4].copy_from_slice(&[56, 0, 0, 0]);
    };
    // With no valid root key either, key 60 stands in for it, and the sample
    // still plays at its own pitch.
    let no_root_key = |font: &mut Vec<u8>| {
        no_scale(font);
        let override_root_key = [58, 0, 57, 0];
        let at = font.windows(4).rposition(|w| w == override_root_key);
        font[at.unwrap() + 2] = 255;
        let header = font.windows(8).rposition(|w| w == b"Sine A2 ");
        font[header.unwrap() + 40] = 255;
    };
    let cycles = |samples: Vec<f32>| {
        let rises = samples.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0);
        rises.count()
    };

    assert!((328..=331).contains(&cycles(sine(64, 127, |_| {}))));
    assert!((218..=221).contains(&cycles(sine(64, 127, no_scale))));
    assert!((218..=221).contains(&cycles(sine(64, 127, no_root_key))));
}
