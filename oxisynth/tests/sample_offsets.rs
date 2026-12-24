use std::io::Cursor;

use oxisynth::{GeneratorType, InterpolationMethod, MidiEvent, SoundFont, Synth, SynthDescriptor};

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

const END: u16 = 1;
const START_LOOP: u16 = 2;
const END_LOOP: u16 = 3;
const START_LOOP_COARSE: u16 = 45;
const SAMPLE_MODES: u16 = 54;

/// `font` with its second sample's points moved: the end and the loop's start and
/// end.
fn moved(mut font: Vec<u8>, by: [i32; 3]) -> Vec<u8> {
    let shdr = font.windows(4).rposition(|w| w == b"shdr").unwrap() + 8;
    for (i, by) in by.into_iter().enumerate() {
        // A header has 46 bytes, and these follow the name and the start.
        let at = shdr + 46 + 24 + i * 4;
        let point = u32::from_le_bytes(font[at..at + 4].try_into().unwrap());
        font[at..at + 4].copy_from_slice(&point.wrapping_add_signed(by).to_le_bytes());
    }
    font
}

fn note(font: Vec<u8>) -> Vec<f32> {
    let mut synth = synth(font);
    note_on(&mut synth);
    render(&mut synth, 4096)
}

/// An offset has the same effect as the moved point in the sample's header.
#[test]
fn negative_loop_offsets_move_the_loop() {
    let plain = note(font_with(&[]));
    for (generator, by) in [(START_LOOP, [0, -30, 0]), (END_LOOP, [0, 0, -30])] {
        // The replaced generator does nothing here.
        let offset = note(font_with(&[(generator, -30)]));
        assert!(offset == note(moved(font_with(&[(generator, 0)]), by)));
        assert!(offset != plain);
    }
}

#[test]
fn a_fine_end_offset_moves_the_end() {
    // Not looped, so that the end is heard.
    let unlooped = |offset| {
        font_with(&[
            (END, offset),
            (SAMPLE_MODES, 0),
            (30, 0),
            (38, 0),
            (47, 127),
            (SAMPLE_MODES, 0),
        ])
    };
    let offset = note(unlooped(-60));
    assert!(offset == note(moved(unlooped(0), [-60, 0, 0])));
    assert!(offset != note(unlooped(0)));
}

/// The sample's own points are near its index 0, so the fine offset alone would
/// put the loop's start before that.
#[test]
fn fine_and_coarse_offsets_add_up() {
    let generators = [(START_LOOP, -32768), (START_LOOP_COARSE, 1)];
    let none = [(START_LOOP, 0), (START_LOOP_COARSE, 0)];
    assert!(note(font_with(&generators)) == note(font_with(&none)));
}

/// An offset can change after the note starts and before anything is rendered.
#[test]
fn a_change_before_the_first_block_keeps_the_start() {
    let plain = note(font_with(&[]));
    let mut synth = synth(font_with(&[]));
    note_on(&mut synth);
    synth.set_gen(0, GeneratorType::EndAddrOfs, 0.0).unwrap();
    assert!(render(&mut synth, 4096) == plain);
}

/// The font's first sample starts at index 0, with no points before it. The
/// offsets change while it plays, so each one can leave the phase anywhere.
#[test]
fn offsets_stay_within_a_sample_at_index_0() {
    use GeneratorType::{EndAddrOfs, EndLoopAddrOfs, StartAddrOfs, StartLoopAddrOfs};

    // The sample ends at 67 and loops from 12 to 62.
    let changes: &[&[(GeneratorType, f32)]] = &[
        &[(StartLoopAddrOfs, -12.0)],
        &[(StartLoopAddrOfs, -12.0), (StartLoopAddrOfs, 20.0)],
        &[(EndLoopAddrOfs, -62.0)],
        &[(EndLoopAddrOfs, -60.0), (StartLoopAddrOfs, -12.0)],
        &[(StartLoopAddrOfs, -12.0), (EndLoopAddrOfs, -62.0)],
        &[(EndLoopAddrOfs, -50.0), (EndLoopAddrOfs, 1000.0)],
        &[(StartAddrOfs, 63.0), (StartLoopAddrOfs, -12.0)],
        &[(EndLoopAddrOfs, -50.0), (EndAddrOfs, -66.0)],
        &[(EndLoopAddrOfs, f32::MAX), (StartLoopAddrOfs, f32::MIN)],
    ];
    for method in [
        InterpolationMethod::None,
        InterpolationMethod::Linear,
        InterpolationMethod::FourthOrder,
        InterpolationMethod::SeventhOrder,
    ] {
        for changes in changes {
            // Before the note starts, and while it plays.
            for playing in [false, true] {
                let mut synth = synth(font_with(&[]));
                synth.set_interpolation_method(None, method);
                let on = MidiEvent::NoteOn {
                    channel: 0,
                    key: 72,
                    vel: 100,
                };
                if playing {
                    synth.send_event(on).unwrap();
                    render(&mut synth, 256);
                }
                for &(generator, offset) in *changes {
                    synth.set_gen(0, generator, offset).unwrap();
                    render(&mut synth, 256);
                }
                if !playing {
                    synth.send_event(on).unwrap();
                }
                assert!(render(&mut synth, 1024).iter().all(|s| s.is_finite()));
            }
        }
    }
}
