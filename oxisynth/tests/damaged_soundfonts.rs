use std::io::Cursor;

use oxisynth::{MidiEvent, SoundFont, Synth, SynthDescriptor};

/// Loads `font`, and plays keys all over the keyboard with its presets.
fn play_all(font: Vec<u8>) {
    let Ok(font) = SoundFont::load(&mut Cursor::new(font)) else {
        return;
    };
    let mut synth = Synth::new(SynthDescriptor::default()).unwrap();
    synth.add_font(font, true);

    let mut samples = [0f32; 256];
    for key in (0..128).step_by(21) {
        // A preset can be gone, and then the notes are errors.
        let _ = synth.send_event(MidiEvent::ProgramChange {
            channel: 0,
            program_id: key % 8,
        });
        let _ = synth.send_event(MidiEvent::NoteOn {
            channel: 0,
            key,
            vel: 100,
        });
        synth.write(samples.as_mut());
        let _ = synth.send_event(MidiEvent::NoteOff { channel: 0, key });
        synth.write(samples.as_mut());
    }
}

/// Damaged copies of a font give an error or play, and don't panic.
fn play_damaged(path: &str, copies: usize) {
    let font = std::fs::read(path).unwrap();
    // Presets, zones, instruments and sample headers come last.
    let headers = font.windows(4).rposition(|id| id == b"phdr").unwrap();

    // xorshift, so that each run damages the same bytes.
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut random = |below: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % below as u64) as usize
    };

    for damaged_bytes in (0..copies).map(|i| [1, 4, 40][i % 3]) {
        let mut font = font.clone();
        for _ in 0..damaged_bytes {
            let at = headers + random(font.len() - headers);
            font[at] = [0, 0xff, random(256) as u8][random(3)];
        }
        play_all(font);
    }
}

#[test]
fn a_file_that_is_no_soundfont_is_an_error() {
    for file in [&b""[..], b"RIFF", b"MThd\0\0\0\x06\0\0\0\x01", &[0; 64]] {
        assert!(SoundFont::load(&mut Cursor::new(file)).is_err());
    }
    let wave = b"RIFF\x04\0\0\0WAVE";
    assert!(SoundFont::load(&mut Cursor::new(wave)).is_err());
}

#[test]
fn damaged_sf2_does_not_panic() {
    play_damaged("../testdata/Boomwhacker.sf2", 12);
    play_damaged("../testdata/sin.sf2", 30);
}

#[test]
#[cfg(feature = "sf3")]
fn damaged_sf3_does_not_panic() {
    play_damaged("../testdata/Boomwhacker.sf3", 3);
}
