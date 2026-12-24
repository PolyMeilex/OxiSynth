use crate::core::conv::convex;

#[derive(Copy, Clone, Default)]
pub struct Envelope([EnvelopePortion; 7]);

impl std::ops::Index<EnvelopeStep> for Envelope {
    type Output = EnvelopePortion;

    fn index(&self, index: EnvelopeStep) -> &Self::Output {
        &self.0[index as usize]
    }
}

impl std::ops::IndexMut<EnvelopeStep> for Envelope {
    fn index_mut(&mut self, index: EnvelopeStep) -> &mut Self::Output {
        &mut self.0[index as usize]
    }
}

#[derive(Copy, Default, Clone)]
pub struct EnvelopePortion {
    pub count: u32,
    pub coeff: f32,
    pub incr: f32,
    pub min: f32,
    pub max: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EnvelopeStep {
    Delay,
    Attack,
    Hold,
    Decay,
    Sustain,
    Release,
    Finished,
}

impl EnvelopeStep {
    pub fn next(&mut self) {
        *self = match self {
            Self::Delay => Self::Attack,
            Self::Attack => Self::Hold,
            Self::Hold => Self::Decay,
            Self::Decay => Self::Sustain,
            Self::Sustain => Self::Release,
            Self::Release => Self::Finished,
            Self::Finished => Self::Finished,
        }
    }

    /// What the modulation envelope applies to pitch and filter cutoff when it
    /// is at `val` in this step.
    ///
    /// Its attack is convex, as in FluidSynth, and the other steps are linear.
    pub fn modenv_level(self, val: f32) -> f32 {
        if self == Self::Attack {
            convex(127.0 * val)
        } else {
            val
        }
    }
}

#[cfg(test)]
mod tests {
    use super::EnvelopeStep;

    #[test]
    fn the_modulation_envelope_has_a_convex_attack() {
        let attack = |val| EnvelopeStep::Attack.modenv_level(val);
        assert_eq!(attack(0.0), 0.0);
        assert_eq!(attack(1.0), 1.0);
        // Halfway through, it is seven eighths of the way up.
        assert!((attack(0.5) - 0.875).abs() < 0.01, "{}", attack(0.5));
        // It rises between two entries of the table too.
        assert!(attack(0.25 / 127.0) < attack(0.75 / 127.0));

        for step in [
            EnvelopeStep::Hold,
            EnvelopeStep::Decay,
            EnvelopeStep::Release,
        ] {
            assert_eq!(step.modenv_level(0.5), 0.5);
        }
    }
}
