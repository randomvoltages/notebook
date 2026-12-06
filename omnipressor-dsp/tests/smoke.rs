use omnipressor_dsp::*;

#[test]
fn smoke() {
    let mut s = Siso {
        slew_a: Slew { slow: 0.01, fast: 0.5, thresh: 0.1 },
        slew_b: Slew { slow: 0.01, fast: 0.5, thresh: 0.1 },
        bound_a: Bound { state: 1.0, target: 1.0, limit: 4.0 },
        bound_b: Bound { state: 1.0, target: 1.0, limit: 4.0 },
        bound_c: Bound { state: 1.0, target: 1.0, limit: 4.0 },
        bound_d: Bound { state: 1.0, target: 1.0, limit: 4.0 },
        bound_e: Bound { state: 1.0, target: 1.0, limit: 4.0 },
        diff_a: BoundDiff { limit: 2.0 },
        diff_b: BoundDiff { limit: 2.0 },
        sum_a: BoundSum { limit: 2.0 },
        sum_b: BoundSum { limit: 2.0 },
        min_a: MinBound { floor: -1.0, cap: 1.0 },
        min_b: MinBound { floor: -1.0, cap: 1.0 },
        min_c: MinBound { floor: -1.0, cap: 1.0 },
        min_d: MinBound { floor: -1.0, cap: 1.0 },
        delay_a: Delay::new(1024),
        delay_b: Delay::new(1024),
        delay_c: Delay::new(1024),
        mixer: Mixer { n: 2 },
        filter: Filter { coef: 0.5, gain: 0.5, prev: 0.0, acc: 0.0 },
        pico: PicoDelay::new(1024),
        switch_a: Switch { hi: 1.0, lo: 0.0, step: 0.1, state: false },
        switch_b: Switch { hi: 1.0, lo: 0.0, step: 0.1, state: false },
        peak: Peak { decay: 0.99, state: 0.0 },
        comp_coef: [1.0; 4],
        comp_bias: [0.5; 4],
        knee_gain: [1.0; 4],
        smooth_a: 0.0, smooth_a_target: 1.0, smooth_a_coef: 0.01,
        smooth_b: 0.0, smooth_b_target: 1.0, smooth_b_coef: 0.01,
        smooth_c: 0.0, smooth_c_target: 1.0, smooth_c_coef: 0.01,
        smooth_a_vec: [0.0; 4],
        smooth_b_vec: [0.0; 4],
        smooth_c_vec: [0.0; 4],
        tmp: [0.0; 4], tmp2: [0.0; 4], tmp3: [0.0; 4],
    };
    let input = vec![[0.5f32; 4]; 64];
    let mut output = vec![[0.0f32; 4]; 64];
    process_block(&mut s, &input, &mut output);
    assert!(output.iter().flatten().all(|v| v.is_finite()));
}
