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

fn note(font: Vec<u8>) -> Vec<f32> {
    let mut synth = synth(font);
    note_on(&mut synth);
    render(&mut synth, 4096)
}

#[test]
fn data_after_the_soundfont_is_ignored() {
    let plain = std::fs::read("../testdata/sin.sf2").unwrap();
    let mut font = plain.clone();
    font.extend(b"junk\x04\0\0\0data");
    let whole = font.len() as u32 - 8;
    // The RIFF chunk can also claim to be longer than the file.
    for len in [whole, whole + 100] {
        font[4..8].copy_from_slice(&len.to_le_bytes());
        assert!(note(font.clone()) == note(plain.clone()));
    }
}

#[test]
fn an_unknown_sample_type_plays() {
    let plain = std::fs::read("../testdata/sin.sf2").unwrap();
    let mut font = plain.clone();
    let shdr = font.windows(4).rposition(|w| w == b"shdr").unwrap() + 8;
    for header in 0..2 {
        // The type is the last field of a header's 46 bytes.
        font[shdr + header * 46 + 44] = 3;
    }
    assert!(note(font) == note(plain));
}
