pub type V4 = [f32; 4];

pub const ABS_MASK: u32 = 0x7fff_ffff;
pub const SIGN_MASK: u32 = 0x8000_0000;
pub const BOUND_SLEW: f32 = 0.0078125;
pub const SHAPER_THRESH: f32 = 1.5257999621098861e-05;
pub const SHAPER_GAIN: f32 = 0.09016843885183334;
pub const PICO_EPS: f32 = 5.960464462490336e-14;
pub const PICO_CLIP: f32 = 2.0;
pub const PICO_HALF: f32 = 0.5;
pub const PEAK_CLIP: f32 = 0.99998046875;

pub fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & ABS_MASK)
}

pub fn clamp_sym(x: f32, t: f32) -> f32 {
    if x > t {
        t
    } else if x < -t {
        -t
    } else {
        x
    }
}

pub struct Slew {
    pub slow: f32,
    pub fast: f32,
    pub thresh: f32,
}

impl Slew {
    pub fn process(&self, x: &V4, out: &mut V4) {
        for i in 0..4 {
            let a = abs_f32(x[i]);
            let sel = if a < self.thresh { self.slow } else { self.fast };
            out[i] = (1.0 - sel) * a + sel * self.thresh;
        }
    }
}

pub struct Bound {
    pub state: f32,
    pub target: f32,
    pub limit: f32,
}

impl Bound {
    pub fn process(&mut self, x: &V4, out: &mut V4) {
        self.state += (self.target - self.state) * BOUND_SLEW;
        for i in 0..4 {
            let g = self.state * x[i];
            out[i] = clamp_sym(g, self.limit);
        }
    }
}

pub struct BoundDiff {
    pub limit: f32,
}

impl BoundDiff {
    pub fn process(&self, x: &V4, reference: &V4, out: &mut V4) {
        for i in 0..4 {
            out[i] = clamp_sym(x[i] - reference[i], self.limit);
        }
    }
}

pub struct BoundSum {
    pub limit: f32,
}

impl BoundSum {
    pub fn process(&self, x: &V4, reference: &V4, out: &mut V4) {
        for i in 0..4 {
            out[i] = clamp_sym(x[i] + reference[i], self.limit);
        }
    }
}

pub struct MinBound {
    pub floor: f32,
    pub cap: f32,
}

impl MinBound {
    pub fn process(&self, x: &V4, out: &mut V4) {
        for i in 0..4 {
            out[i] = self.floor.min(x[i]).min(self.cap);
        }
    }
}

pub struct Delay {
    pub buf: Vec<f32>,
    pub pos: usize,
    pub mask: usize,
    pub taps: [usize; 4],
}

impl Delay {
    pub fn new(len: usize) -> Self {
        assert!(len.is_power_of_two());
        Self {
            buf: vec![0.0; len],
            pos: 0,
            mask: len - 1,
            taps: [3, 2, 1, 0],
        }
    }

    pub fn process(&mut self, x: &V4, out: &mut V4) {
        let w = (self.pos + 3) & self.mask;
        for i in 0..4 {
            self.buf[(w + i) & self.mask] = x[i];
        }
        for i in 0..4 {
            out[i] = self.buf[(w + self.taps[i] + i) & self.mask];
        }
        self.pos = (self.pos + 1) & self.mask;
    }
}

pub struct Mixer {
    pub n: usize,
}

impl Mixer {
    pub fn process(&self, inputs: &[V4], out: &mut V4) {
        for i in 0..4 {
            out[i] = inputs.iter().take(self.n).map(|v| v[i]).sum();
        }
    }
}

pub struct Filter {
    pub coef: f32,
    pub gain: f32,
    pub prev: f32,
    pub acc: f64,
}

impl Filter {
    pub fn process(&mut self, x: &V4, out: &mut V4) {
        for i in 0..4 {
            self.acc += self.coef as f64 * x[i] as f64;
            let y = (x[i] - self.prev) * self.gain + self.prev;
            self.prev = y;
            out[i] = y;
        }
    }
}

pub struct PicoDelay {
    pub buf: Vec<f32>,
    pub pos: usize,
    pub mask: usize,
    pub delay: f32,
    pub coef: f32,
    pub offset: f32,
}

impl PicoDelay {
    pub fn new(len: usize) -> Self {
        assert!(len.is_power_of_two());
        Self {
            buf: vec![0.0; len],
            pos: 0,
            mask: len - 1,
            delay: 0.0,
            coef: 0.0,
            offset: 0.0,
        }
    }

    pub fn process(&mut self, x: f32, out: &mut f32) {
        let d = self.delay as f64;
        let f = d + ((x * x) as f64 - d) * self.coef as f64;
        let new_pos = ((self.pos * 2 + 2) & 0xffffff) as f32;
        let denom = new_pos * PICO_EPS + self.offset;
        let mut v = (f as f32) / denom;
        v = abs_f32(v).min(PICO_CLIP);
        v = (v + self.offset) * PICO_HALF;
        *out = v;
        self.pos = (self.pos + 1) & self.mask;
    }
}

pub struct Shaper;

impl Shaper {
    pub fn process(x: f32) -> f32 {
        if x < -SHAPER_THRESH {
            x.ln() * 0.0 - (-SHAPER_GAIN) * (-x).ln() - 1.0
        } else if x > SHAPER_THRESH {
            x.ln() * SHAPER_GAIN + 1.0
        } else {
            0.0
        }
    }
}

pub struct Switch {
    pub hi: f32,
    pub lo: f32,
    pub step: f32,
    pub state: bool,
}

impl Switch {
    pub fn process(&mut self, x: f32, reference: f32, out: &mut f32) {
        let mut v = x;
        let s;
        if x > reference {
            v += self.step;
            s = true;
        } else if self.lo == self.step {
            v += self.lo;
            s = true;
        } else {
            s = false;
        }
        if (v > reference) != s {
            v = reference;
        }
        *out = v;
        self.state = s;
    }
}

pub struct Peak {
    pub decay: f32,
    pub state: f32,
}

impl Peak {
    pub fn process(&mut self, x: f32, out: &mut f32) {
        let a = abs_f32(x);
        *out = if a > 1.0 {
            PEAK_CLIP
        } else if x > 0.0 {
            a.max(self.state * self.decay)
        } else {
            (-a).max(self.state * self.decay)
        };
        self.state = *out;
    }
}

pub struct Siso {
    pub slew_a: Slew,
    pub slew_b: Slew,
    pub bound_a: Bound,
    pub bound_b: Bound,
    pub bound_c: Bound,
    pub bound_d: Bound,
    pub bound_e: Bound,
    pub diff_a: BoundDiff,
    pub diff_b: BoundDiff,
    pub sum_a: BoundSum,
    pub sum_b: BoundSum,
    pub min_a: MinBound,
    pub min_b: MinBound,
    pub min_c: MinBound,
    pub min_d: MinBound,
    pub delay_a: Delay,
    pub delay_b: Delay,
    pub delay_c: Delay,
    pub mixer: Mixer,
    pub filter: Filter,
    pub pico: PicoDelay,
    pub switch_a: Switch,
    pub switch_b: Switch,
    pub peak: Peak,
    pub comp_coef: V4,
    pub comp_bias: V4,
    pub knee_gain: V4,
    pub smooth_a: f32,
    pub smooth_a_target: f32,
    pub smooth_a_coef: f32,
    pub smooth_b: f32,
    pub smooth_b_target: f32,
    pub smooth_b_coef: f32,
    pub smooth_c: f32,
    pub smooth_c_target: f32,
    pub smooth_c_coef: f32,
    pub smooth_a_vec: V4,
    pub smooth_b_vec: V4,
    pub smooth_c_vec: V4,
    pub tmp: V4,
    pub tmp2: V4,
    pub tmp3: V4,
}

impl Siso {
    fn smooth4(y: &mut V4, target: f32, coef: f32) {
        for i in 0..4 {
            y[i] = y[i] + (y[i] - target) * coef;
        }
    }

    fn gain4(x: &V4, g: &V4, out: &mut V4) {
        for i in 0..4 {
            out[i] = x[i] * g[i];
        }
    }

    pub fn process(&mut self, input: &V4, output: &mut V4) {
        Self::smooth4(&mut self.smooth_a_vec, self.smooth_a_target, self.smooth_a_coef);
        self.smooth_a = self.smooth_a_vec[0];
        Self::smooth4(&mut self.smooth_b_vec, self.smooth_b_target, self.smooth_b_coef);
        self.smooth_b = self.smooth_b_vec[0];
        Self::smooth4(&mut self.smooth_c_vec, self.smooth_c_target, self.smooth_c_coef);
        self.smooth_c = self.smooth_c_vec[0];

        self.bound_a.process(input, &mut self.tmp);
        self.min_a.process(&self.tmp, &mut self.tmp2);
        self.bound_b.process(&self.tmp2, &mut self.tmp);
        self.delay_a.process(&self.tmp, &mut self.tmp2);
        self.delay_b.process(&self.tmp2, &mut self.tmp);
        Self::gain4(&self.tmp, &self.tmp2, &mut self.tmp3);
        self.filter.process(&self.tmp3, &mut self.tmp);
        self.delay_c.process(&self.tmp, &mut self.tmp2);
        self.pico.process(self.tmp2[0], &mut self.tmp3[0]);
        self.switch_a.process(self.tmp3[0], self.tmp2[1], &mut self.tmp[0]);
        self.switch_b.process(self.tmp3[0], self.tmp2[2], &mut self.tmp[1]);
        self.min_b.process(&self.tmp, &mut self.tmp2);
        self.min_c.process(&self.tmp2, &mut self.tmp);
        self.diff_a.process(&self.tmp, &self.tmp2, &mut self.tmp3);
        self.bound_c.process(&self.tmp3, &mut self.tmp);
        self.min_d.process(&self.tmp, &mut self.tmp2);
        self.mixer.process(&[self.tmp2, self.tmp], &mut self.tmp3);
        self.peak.process(self.tmp3[0], &mut self.tmp[0]);
        self.bound_d.process(&self.tmp, &mut self.tmp2);
        self.bound_e.process(&self.tmp2, &mut self.tmp);
        self.sum_a.process(&self.tmp, &self.tmp2, &mut self.tmp3);
        self.diff_b.process(&self.tmp3, &self.tmp, &mut self.tmp2);
        self.sum_b.process(&self.tmp2, &self.tmp3, &mut self.tmp);

        for i in 0..4 {
            let c = self.comp_coef[i];
            let t = c * self.comp_bias[0] + self.comp_bias[i] - self.comp_bias[i];
            let v = if t > 0.0 { 1.0 } else { -1.0 };
            self.tmp[i] = v;
        }
        self.min_a.process(&self.tmp, &mut self.tmp2);
        let x = self.tmp2[0];
        let knee = 1.0 - abs_f32(x);
        for i in 0..4 {
            self.tmp[i] = x * self.knee_gain[i] + knee * self.knee_gain[i];
        }
        self.slew_a.process(&self.tmp, &mut self.tmp2);
        self.min_b.process(&self.tmp2, &mut self.tmp);
        self.switch_b.process(self.tmp[0], self.tmp[1], &mut output[0]);
        for i in 0..4 {
            output[i] = self.tmp[i];
        }
    }
}

pub fn process_block(siso: &mut Siso, input: &[V4], output: &mut [V4]) {
    for (o, i) in output.iter_mut().zip(input.iter()) {
        siso.process(i, o);
    }
}
