# Omnipressor.dll — reverse-engineering notes

Source artifact: the five `omni-new*.txt` files are base64 chunks of one
10,938,368-byte PE32+ x86-64 DLL. Reassemble with:

```
for i in 1 2 3 4 5; do base64 -d omni-new$i.txt; done > Omnipressor.dll
```

- DLL name: `Omnipressor.dll`, single export `VSTPluginMain` (JUCE VST3/VST2 wrapper)
- Namespaces: `plugin::modpp` (`ProcessorKernel`, `omnipressor_siso_t`,
  `omnipressor_mimo_t`), `modpp::modules` (`dsp_t<gain_t|comparator_t|delay_t|filter_t|slew_t|scale_t|mixer_t|bound_t|a_to_c_t|c_fltr_a_t|peakdetect_t|picodelay_t|rms_t|switch_t>`), env types `ctlenv_t`, `dspenv_t`, `unifiedenv_t`
- Built 2021-11-04, MSVC 14.29, GUI subsystem, sections `.text .rdata .data .pdata _RDATA .rsrc .reloc`

## Method

Static analysis only (binary never executed): PE import/export/RTTI parsing,
vtable walk via Complete Object Locators, `.pdata` function boundaries, objdump
disassembly of `omnipressor_siso_t::process` (RVA `0xd1ee0`) and each module's
process function.

## Core per-sample chain (4-lane float[4] vectors)

1. One-pole smoothing of parameter vectors: `y += (y - target) * coef`
2. Stage sequence (module process calls in order): bound → min-bound → delay
   → gain4 → filter (double-precision accumulator) → picodelay → slew → shaper
   → bound-diff → mixer → peak → bound-sum → comparator sign-select loop →
   soft-knee → slew → min-bound → switch

## Key module math and constants

- Shaper (RVA `0xd6460`): log-deadzone — `x < -2^-16: ln(-x)*(-0.09016843885183334) - 1`;
  `x > 2^-16: ln(x)*0.09016843885183334 + 1`; else `0`
  (helper at `0x1802b9a50` is fdlibm `logf`)
- Bound (`0xd80e0`): `y += (target-y)*0.0078125`; `out = clamp(y*in, -t, t)`
- Bound-diff (`0xd8670`): `out = clamp(in - ref, -t, t)`; bound-sum (`0xd55a0`): `clamp(in + ref, -t, t)`
- Min-bound (`0xd7620`): `out = min(floor, min(x, cap))`
- Slew (`0xd77a0`): `out = (1-sel)*|x| + sel*thr`, `sel` picked by `|x|` vs threshold
- Comparator loop (inline in `0xd1ee0`): per lane `sel = (coef*x > 0) ? 1.0 : -1.0`,
  then soft-knee `out = x*g + (1-|x|)*g`
- Constants: abs mask `0x7fffffff`, `0.0078125`, `2^-16 = 1.5257999621098861e-05`,
  `0.09016843885183334`, `2.0`, `0.5`, `5.960464462490336e-14`, peak clip `0.99998046875`

## Rust port

`omnipressor-dsp/` — crate reproducing the chain: `Siso::process(&[f32;4], &mut [f32;4])`,
`process_block`. Module math transcribed exactly; top-level wiring reconstructed from
observed call order. Static analysis only; bit-exactness vs. a running instance not verified.
