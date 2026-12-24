use std::io::Cursor;

use oxisynth::{MidiEvent, SoundFont, Synth};

const DRUMS: u8 = 9;

/// `testdata/default.sf2` with one of its presets made its only drum kit.
fn synth_with_a_drum_kit() -> Synth {
    let mut font = std::fs::read("../testdata/default.sf2").unwrap();
    let name = b"Space Grand 3\0";
    let preset = font.windows(name.len()).rposition(|w| w == name).unwrap();
    // The preset's number and its bank follow the 20 bytes of its name.
    font[preset + 20..preset + 24].copy_from_slice(&[0, 0, 128, 0]);

    let mut synth = Synth::default();
    synth.add_font(SoundFont::load(&mut Cursor::new(font)).unwrap(), true);
    synth
}

fn bank(synth: &Synth, channel: u8) -> u32 {
    synth.channel_preset(channel).unwrap().banknum()
}

#[test]
fn a_reset_keeps_the_drum_kit() {
    let mut synth = synth_with_a_drum_kit();
    assert_eq!((bank(&synth, 0), bank(&synth, DRUMS)), (0, 128));
    synth.send_event(MidiEvent::SystemReset).unwrap();
    assert_eq!((bank(&synth, 0), bank(&synth, DRUMS)), (0, 128));
    assert_eq!(synth.program(DRUMS).unwrap().1, 128);
}

#[test]
fn a_missing_drum_kit_is_replaced_by_the_first_after_a_reset() {
    let mut synth = synth_with_a_drum_kit();
    synth.send_event(MidiEvent::SystemReset).unwrap();
    for channel in [0, DRUMS] {
        synth
            .send_event(MidiEvent::ProgramChange {
                channel,
                program_id: 25,
            })
            .unwrap();
    }
    assert_eq!((bank(&synth, 0), bank(&synth, DRUMS)), (0, 128));
}

#[test]
fn removing_another_font_after_a_reset_keeps_the_drum_kit() {
    let mut synth = synth_with_a_drum_kit();
    let font = std::fs::read("../testdata/sin.sf2").unwrap();
    let other = SoundFont::load(&mut Cursor::new(font)).unwrap();
    let other = synth.add_font(other, true);
    synth.send_event(MidiEvent::SystemReset).unwrap();
    synth.remove_font(other, false).unwrap();
    assert_eq!(bank(&synth, DRUMS), 128);
}
