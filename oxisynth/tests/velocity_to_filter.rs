use std::io::Cursor;

use oxisynth::{MidiEvent, SoundFont, Synth, SynthDescriptor};

/// One second of `key` on `testdata/sin.sf2`, a sine wave, left channel.
fn sine(key: u8, vel: u8) -> Vec<f32> {
    let font = std::fs::read("../testdata/sin.sf2").unwrap();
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
fn velocity_does_not_change_the_filter() {
    let peak = |key, vel| {
        sine(key, vel)
            .iter()
            .fold(0f32, |peak, s| peak.max(s.abs()))
    };
    // How much quieter a soft note is than a loud one doesn't depend on
    // the pitch, as it would with a lower cutoff for the soft one.
    let low = peak(60, 10) / peak(60, 127);
    let high = peak(108, 10) / peak(108, 127);
    assert!((high / low - 1.0).abs() < 0.02, "{high} {low}");
}
