#![cfg(feature = "sf3")]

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

/// The same instrument as SF2 and as SF3, its whole sample made a loop. After two
/// rounds they are still in step.
#[test]
fn a_loop_of_the_whole_sample_is_kept() {
    let [sf2, sf3] = ["sf2", "sf3"].map(|kind| {
        let mut font = std::fs::read(format!("../testdata/Boomwhacker.{kind}")).unwrap();
        let igen = font.windows(4).rposition(|w| w == b"igen").unwrap() + 8;
        // Sample modes 1 in place of each zone's pan.
        for zone in [0, 8] {
            font[igen + zone..igen + zone + 4].copy_from_slice(&[54, 0, 1, 0]);
        }
        let mut synth = synth(font);
        note_on(&mut synth);
        render(&mut synth, 75403 * 3)
    });
    let energy = |samples: &mut dyn Iterator<Item = f32>| samples.map(|s| s * s).sum::<f32>();
    let last = 75403 * 2..;
    let sound = energy(&mut sf2[last.clone()].iter().copied());
    let difference = energy(&mut sf2[last.clone()].iter().zip(&sf3[last]).map(|(a, b)| a - b));
    assert!(difference < sound * 0.05, "{difference} of {sound}");
}
