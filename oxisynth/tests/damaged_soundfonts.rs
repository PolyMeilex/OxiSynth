use std::io::Cursor;

use oxisynth::{InterpolationMethod, MidiEvent, SoundFont, Synth, SynthDescriptor};

/// Loads `font`, and plays keys all over the keyboard with its presets.
fn play_all(font: Vec<u8>, interpolation: InterpolationMethod) {
    let Ok(font) = SoundFont::load(&mut Cursor::new(font)) else {
        return;
    };
    let mut synth = Synth::new(SynthDescriptor {
        interpolation,
        ..Default::default()
    })
    .unwrap();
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
        // Damaged modulators can do anything with a controller.
        let _ = synth.send_event(MidiEvent::ControlChange {
            channel: 0,
            ctrl: 1,
            value: key,
        });
        synth.write(samples.as_mut());
        let _ = synth.send_event(MidiEvent::NoteOff { channel: 0, key });
        synth.write(samples.as_mut());
    }
}

const INTERPOLATIONS: [InterpolationMethod; 4] = [
    InterpolationMethod::FourthOrder,
    InterpolationMethod::SeventhOrder,
    InterpolationMethod::Linear,
    InterpolationMethod::None,
];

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

    for i in 0..copies {
        let damaged_bytes = [1, 4, 40][i % 3];
        let mut font = font.clone();
        for _ in 0..damaged_bytes {
            let at = headers + random(font.len() - headers);
            font[at] = [0, 0xff, random(256) as u8][random(3)];
        }
        play_all(font, INTERPOLATIONS[i / 3 % 4]);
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

    let mut font = std::fs::read("../testdata/Boomwhacker.sf3").unwrap();
    let vorbis = font.windows(4).position(|id| id == b"OggS").unwrap();
    font[vorbis] = 0;
    assert!(SoundFont::load(&mut Cursor::new(font)).is_err());
}

#[test]
fn a_loop_at_the_end_of_the_data_does_not_panic() {
    let font = std::fs::read("../testdata/sin.sf2").unwrap();
    let chunk = |id: &[u8]| font.windows(4).rposition(|w| w == id).unwrap() + 8;
    let smpl_len = chunk(b"smpl") - 4;
    let points = u32::from_le_bytes(font[smpl_len..][..4].try_into().unwrap()) / 2;

    for loop_len in 2..6 {
        for interpolation in INTERPOLATIONS {
            let mut font = font.clone();
            // The end, the loop's start and the loop's end of the first sample.
            let header = [points - 1, points - loop_len, points];
            for (i, value) in header.into_iter().enumerate() {
                font[chunk(b"shdr") + 24 + i * 4..][..4].copy_from_slice(&value.to_le_bytes());
            }
            play_all(font, interpolation);
        }
    }
}

/// Plays one note of the first preset.
fn play_note(font: Vec<u8>) -> Vec<f32> {
    let mut synth = Synth::new(SynthDescriptor::default()).unwrap();
    synth.add_font(SoundFont::load(&mut Cursor::new(font)).unwrap(), true);
    synth
        .send_event(MidiEvent::NoteOn {
            channel: 0,
            key: 60,
            vel: 100,
        })
        .unwrap();
    let mut samples = vec![0f32; 8192];
    synth.write(samples.as_mut_slice());
    samples
}

#[test]
fn samples_with_the_same_name_are_told_apart() {
    let font = std::fs::read("../testdata/Boomwhacker.sf2").unwrap();
    let names = font.windows(4).rposition(|id| id == b"shdr").unwrap() + 8;

    // The left and the right sample. A header has 46 bytes, 20 of them the name.
    let mut same_name = font.clone();
    same_name.copy_within(names..names + 20, names + 46);
    assert!(same_name != font);

    assert!(play_note(same_name) == play_note(font));
}

/// Some SF3 files, such as FluidR3Mono_GM.sf3, have sample data of odd length, and
/// lack the padding byte that RIFF asks for after it.
#[test]
#[cfg(feature = "sf3")]
fn an_sf3_file_with_an_odd_length_plays() {
    let font = std::fs::read("../testdata/Boomwhacker.sf3").unwrap();
    let find = |id: &[u8]| font.windows(4).rposition(|w| w == id).unwrap();
    let (smpl, shdr) = (find(b"smpl"), find(b"shdr"));

    // One more byte before the two samples, and all that this moves.
    let mut odd = font.clone();
    let list = smpl - 12;
    let bounds = [20, 24, 66, 70].map(|field| shdr + 8 + field);
    for at in [4, list + 4, smpl + 4].into_iter().chain(bounds) {
        let value = u32::from_le_bytes(odd[at..at + 4].try_into().unwrap()) + 1;
        odd[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    odd.insert(smpl + 8, 0);

    assert!(play_note(odd) == play_note(font));
}
