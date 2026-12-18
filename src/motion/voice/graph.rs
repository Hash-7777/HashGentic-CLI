//! Evaluate the vetted voice graph using the CPU kernels in this module.
use super::tensor::{self, bad, index, size, Tensor};
use serde_json::Value;
use std::io::Result;

struct Op {
    name: String,
    ins: Vec<Option<usize>>,
    outs: Vec<usize>,
    attrs: Value,
}

pub(super) struct Graph {
    constants: Vec<Option<Tensor>>,
    ops: Vec<Op>,
    uses: Vec<usize>,
    inputs: Vec<usize>,
    output: usize,
}

pub(super) fn dimensions(values: impl IntoIterator<Item = i64>) -> Result<Vec<usize>> {
    values
        .into_iter()
        .map(|i| usize::try_from(i).map_err(|_| bad("Negative narrator dimension.")))
        .collect()
}

fn list(v: &Value) -> Result<&[Value]> {
    v.as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| bad("Invalid voice table."))
}

fn read_values(raw: &[u8]) -> Vec<f32> {
    raw.chunks_exact(4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
        .collect()
}

/// Decode directly into one tensor, avoiding a second copy of the full voice.
fn compact_tensor(input: &mut &[u8], count: usize) -> Result<Vec<f32>> {
    fn take<'a>(input: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
        let (head, rest) = input.split_at_checked(n).ok_or_else(|| bad("Incomplete voice data."))?;
        *input = rest;
        Ok(head)
    }
    if count < 4096 {
        return Ok(read_values(take(input, count * 4)?));
    }
    let mut data = Vec::with_capacity(count);
    while data.len() < count {
        let scale = f32::from_le_bytes(take(input, 4)?.try_into().unwrap());
        if !scale.is_finite() || scale <= 0.0 {
            return Err(bad("Invalid voice scale."));
        }
        let codes = take(input, (count - data.len()).min(64))?;
        data.extend(codes.iter().map(|&code| f32::from(code as i8) * scale));
    }
    Ok(data)
}

#[test]
fn compact_voice_preserves_exact_constants_and_signed_blocks() {
    let mut bytes = 17.0_f32.to_le_bytes().to_vec();
    for _ in 0..64 {
        bytes.extend(0.5_f32.to_le_bytes());
        bytes.extend([254; 64]);
    }
    bytes.extend(2.0_f32.to_le_bytes());
    bytes.push(3);
    let mut input = bytes.as_slice();
    assert_eq!(compact_tensor(&mut input, 1).unwrap(), [17.0]);
    let values = compact_tensor(&mut input, 4097).unwrap();
    assert!(values[..4096].iter().all(|&v| v == -1.0));
    assert_eq!(values[4096], 6.0);
    assert!(input.is_empty());
    assert!(compact_tensor(&mut &bytes[4..bytes.len() - 1], 4097).is_err());
    assert!(compact_tensor(&mut &[0; 4][..], 4096).is_err());
}

impl Graph {
    pub(super) fn load(weights: &[u8], meta: &Value, compact: bool) -> Result<Self> {
        let slots = meta["symbols"]
            .as_u64()
            .filter(|n| *n < 20_000)
            .ok_or_else(|| bad("Invalid voice symbol table."))? as usize;
        let id = |v: &Value| {
            v.as_u64()
                .filter(|n| *n < slots as u64)
                .map(|n| n as usize)
                .ok_or_else(|| bad("Invalid voice symbol."))
        };
        let inputs = list(&meta["inputs"])?.iter().map(id).collect::<Result<Vec<_>>>()?;
        if !matches!(inputs.len(), 3 | 4) {
            return Err(bad("Invalid voice inputs."));
        }
        let output = id(&meta["output"])?;
        let mut constants = vec![None; slots];
        let mut remaining = weights;
        for row in list(&meta["constants"])? {
            let [name, shape, offset] = list(row)? else {
                return Err(bad("Invalid voice weight entry."));
            };
            let dims = dimensions(list(shape)?.iter().map(|v| v.as_i64().unwrap_or(-1)))?;
            let n = size(&dims)?;
            let data = if compact {
                compact_tensor(&mut remaining, n)?
            } else {
                let start = offset
                    .as_u64()
                    .and_then(|i| usize::try_from(i).ok())
                    .filter(|i| *i <= weights.len() / 4)
                    .ok_or_else(|| bad("Invalid voice weight offset."))?
                    * 4;
                read_values(
                    weights
                        .get(start..start + n * 4)
                        .ok_or_else(|| bad("Incomplete voice weights."))?,
                )
            };
            constants[id(name)?] = Some(Tensor::new(dims, data)?);
        }
        if compact && !remaining.is_empty() {
            return Err(bad("Unexpected voice data."));
        }
        let mut uses = vec![0; slots];
        uses[output] = 1;
        let mut ops = Vec::new();
        for row in list(&meta["ops"])? {
            let [name, ins, outs, attrs] = list(row)? else {
                return Err(bad("Invalid voice operation entry."));
            };
            let ins = list(ins)?
                .iter()
                .map(|v| if v.is_null() { Ok(None) } else { id(v).map(Some) })
                .collect::<Result<Vec<_>>>()?;
            let outs = list(outs)?.iter().map(id).collect::<Result<Vec<_>>>()?;
            for i in ins.iter().flatten() {
                uses[*i] += 1;
            }
            ops.push(Op {
                name: name.as_str().ok_or_else(|| bad("Missing voice operation."))?.into(),
                ins,
                outs,
                attrs: attrs.clone(),
            });
        }
        Ok(Self {
            constants,
            ops,
            uses,
            inputs,
            output,
        })
    }

    pub(super) fn speak(
        &self,
        ids: Vec<f32>,
        scales: [f32; 3],
        speaker: u32,
        cancelled: impl Fn() -> bool,
    ) -> Result<Tensor> {
        let mut values = self.constants.clone();
        let mut uses = self.uses.clone();
        let len = ids.len();
        let seed = ids
            .iter()
            .fold(0x8ff5_ef31_653a_73dd_u64, |h, x| {
                h.rotate_left(9) ^ u64::from(x.to_bits()).wrapping_mul(0x9e37_79b9)
            })
            .max(1);
        values[self.inputs[0]] = Some(Tensor::new(vec![1, len], ids)?);
        values[self.inputs[1]] = Some(Tensor::new(vec![1], vec![len as f32])?);
        values[self.inputs[2]] = Some(Tensor::new(vec![3], scales.to_vec())?);
        if let Some(&speaker_input) = self.inputs.get(3) {
            values[speaker_input] = Some(Tensor::new(vec![1], vec![speaker as f32])?);
        }
        let mut rng = Noise(seed);
        for (n, op) in self.ops.iter().enumerate() {
            if cancelled() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Interrupted,
                    "Narration stopped.",
                ));
            }
            let inputs = op
                .ins
                .iter()
                .map(|i| i.and_then(|i| values[i].as_ref()))
                .collect::<Vec<_>>();
            let result = op
                .compute(&inputs, &mut rng)
                .map_err(|e| bad(format!("Voice operation {n} ({}): {e}", op.name)))?;
            if result.len() != op.outs.len() {
                return Err(bad("Voice operation output count differs."));
            }
            for i in op.ins.iter().flatten() {
                uses[*i] -= 1;
                if uses[*i] == 0 {
                    values[*i] = None;
                }
            }
            for (&i, value) in op.outs.iter().zip(result) {
                if uses[i] > 0 {
                    values[i] = Some(value);
                }
            }
        }
        values[self.output]
            .take()
            .ok_or_else(|| bad("The voice emitted no audio."))
    }
}

struct Noise(u64);
impl Noise {
    fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (((self.0 >> 41) as u32 + 1) as f32) / 8_388_609.0
    }
    fn normal(&mut self) -> f32 {
        (-2.0 * self.unit().ln()).sqrt() * (std::f32::consts::TAU * self.unit()).cos()
    }
}

impl Op {
    fn int(&self, key: &str, default: i64) -> i64 {
        self.attrs[key].as_i64().unwrap_or(default)
    }
    fn ints(&self, key: &str) -> Vec<i64> {
        self.attrs[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_i64)
            .collect()
    }
    fn compute(&self, args: &[Option<&Tensor>], rng: &mut Noise) -> Result<Vec<Tensor>> {
        let optional = |i: usize| args.get(i).copied().flatten();
        let get = |i| optional(i).ok_or_else(|| bad(format!("Missing input {i}.")));
        let a = get(0)?;
        let axis = |rank, default| index(self.int("axis", default), rank);
        let binary = |f: fn(f32, f32) -> f32| a.zip(get(1)?, f);
        let t = match self.name.as_str() {
            "Add" => binary(|a, b| a + b)?,
            "Sub" => binary(|a, b| a - b)?,
            "Mul" => binary(|a, b| a * b)?,
            "Div" => binary(|a, b| a / b)?,
            "Pow" => binary(|a, b| a.powf(b))?,
            "Equal" => binary(|a, b| (a == b) as u8 as f32)?,
            "Less" => binary(|a, b| (a < b) as u8 as f32)?,
            "LessOrEqual" => binary(|a, b| (a <= b) as u8 as f32)?,
            "GreaterOrEqual" => binary(|a, b| (a >= b) as u8 as f32)?,
            "And" => binary(|a, b| (a != 0. && b != 0.) as u8 as f32)?,
            "Not" => a.map(|x| (x == 0.) as u8 as f32)?,
            "Neg" => a.map(|x| -x)?,
            "Ceil" => a.map(f32::ceil)?,
            "Sqrt" => a.map(f32::sqrt)?,
            "Exp" => a.map(f32::exp)?,
            "Tanh" => a.map(f32::tanh)?,
            "Erf" => a.map(erf)?,
            "Sigmoid" => a.map(|x| 1. / (1. + (-x).exp()))?,
            "Softplus" => a.map(|x| x.max(0.) + (-x.abs()).exp().ln_1p())?,
            "Relu" => a.map(|x| x.max(0.))?,
            "LeakyRelu" => {
                let alpha = self.attrs["alpha"].as_f64().unwrap_or(0.01) as f32;
                a.map(|x| if x < 0. { x * alpha } else { x })?
            }
            "Cast" => match self.int("to", 1) {
                1 => a.clone(),
                9 => a.map(|x| (x != 0.) as u8 as f32)?,
                7 => a.map(f32::trunc)?,
                _ => return Err(bad("Unsupported narrator cast.")),
            },
            "Clip" => {
                let min = optional(1).map_or(Ok(f32::NEG_INFINITY), Tensor::scalar)?;
                let max = optional(2).map_or(Ok(f32::INFINITY), Tensor::scalar)?;
                a.map(|x| x.max(min).min(max))?
            }
            "Shape" => Tensor::new(vec![a.dims.len()], a.dims.iter().map(|&d| d as f32).collect())?,
            "ConstantOfShape" => {
                let shape = dimensions(a.values())?;
                let data = vec![self.attrs["value"].as_f64().unwrap_or(0.) as f32; size(&shape)?];
                Tensor::new(shape, data)?
            }
            "RandomNormalLike" => Tensor::new(a.dims.clone(), (0..a.data.len()).map(|_| rng.normal()).collect())?,
            "Reshape" => {
                let mut template: Vec<_> = get(1)?.values().collect();
                let unknown = template.iter().position(|&d| d == -1);
                for (i, d) in template.iter_mut().enumerate() {
                    if *d == 0 && self.int("allowzero", 0) == 0 {
                        *d = *a.dims.get(i).ok_or_else(|| bad("Invalid reshape axis."))? as i64;
                    }
                }
                if let Some(i) = unknown {
                    template[i] = 1;
                    let known = size(&dimensions(template.iter().copied())?)?;
                    template[i] = a
                        .data
                        .len()
                        .checked_div(known)
                        .ok_or_else(|| bad("Ambiguous narrator reshape."))? as i64;
                }
                a.view(dimensions(template)?)?
            }
            "Expand" => a.expand(&dimensions(get(1)?.values())?)?,
            "Transpose" => {
                let mut perm = self.ints("perm");
                if perm.is_empty() {
                    perm = (0..a.dims.len() as i64).rev().collect();
                }
                a.transpose(&perm)?
            }
            "Unsqueeze" => {
                let axes = get(1)?.values().collect::<Vec<_>>();
                let rank = a.dims.len() + axes.len();
                let axes = resolve_axes(axes, rank)?;
                let mut shape = a.dims.iter().copied();
                a.view(
                    (0..rank)
                        .map(|i| if axes.contains(&i) { 1 } else { shape.next().unwrap() })
                        .collect(),
                )?
            }
            "Squeeze" => {
                let axes = optional(1)
                    .map(|t| resolve_axes(t.values().collect(), a.dims.len()))
                    .transpose()?;
                let remove = |i: usize| axes.as_ref().map_or(a.dims[i] == 1, |axes| axes.contains(&i));
                if (0..a.dims.len()).any(|i| remove(i) && a.dims[i] != 1) {
                    return Err(bad("Cannot squeeze a non-unit axis."));
                }
                a.view(
                    a.dims
                        .iter()
                        .enumerate()
                        .filter_map(|(i, &d)| (!remove(i)).then_some(d))
                        .collect(),
                )?
            }
            "Concat" => tensor::concat(
                &args
                    .iter()
                    .copied()
                    .collect::<Option<Vec<_>>>()
                    .ok_or_else(|| bad("Missing concat input."))?,
                axis(a.dims.len(), 0)?,
            )?,
            "Gather" => a.gather(get(1)?, axis(a.dims.len(), 0)?)?,
            "GatherElements" => gather_elements(a, get(1)?, axis(a.dims.len(), 0)?)?,
            "GatherND" => gather_nd(a, get(1)?)?,
            "ScatterND" => scatter_nd(a, get(1)?, get(2)?)?,
            "NonZero" => nonzero(a)?,
            "Split" => {
                let axis = axis(a.dims.len(), 0)?;
                let n = self.outs.len();
                if n == 0 {
                    return Err(bad("Empty voice split."));
                }
                let parts = optional(1).map_or_else(|| vec![(a.dims[axis] / n) as i64; n], |t| t.values().collect());
                let mut pos = 0;
                let mut result = Vec::new();
                for p in parts {
                    let end: i64 = pos + p;
                    if p < 0 || end > a.dims[axis] as i64 {
                        return Err(bad("Invalid split sizes."));
                    }
                    result.push(a.slice_axis(axis, pos, end, 1)?);
                    pos = end;
                }
                return Ok(result);
            }
            "Slice" => {
                let starts = get(1)?.values().collect::<Vec<_>>();
                let ends = get(2)?.values().collect::<Vec<_>>();
                let axes = optional(3).map_or_else(|| (0..starts.len() as i64).collect(), |a| a.values().collect());
                let steps = optional(4).map_or_else(|| vec![1; starts.len()], |a| a.values().collect());
                let axes = resolve_axes(axes, a.dims.len())?;
                let mut sliced = a.clone();
                for ((start, end), (axis, step)) in starts.into_iter().zip(ends).zip(axes.into_iter().zip(steps)) {
                    sliced = sliced.slice_axis(axis, start, end, step)?;
                }
                sliced
            }
            "Pad" => padding(a, get(1)?, optional(2).map_or(Ok(0.), Tensor::scalar)?)?,
            "Where" => {
                let (v, w) = (get(1)?, get(2)?);
                let dims = tensor::broadcast(&[&a.dims, &v.dims, &w.dims])?;
                let (a, v, w) = (a.expand(&dims)?, v.expand(&dims)?, w.expand(&dims)?);
                Tensor::new(
                    dims,
                    a.data
                        .iter()
                        .zip(v.data.iter().zip(w.data.iter()))
                        .map(|(&a, (&v, &w))| if a != 0. { v } else { w })
                        .collect(),
                )?
            }
            "Range" => {
                let (start, end, delta) = (a.scalar()?, get(1)?.scalar()?, get(2)?.scalar()?);
                if delta == 0. {
                    return Err(bad("Invalid voice range step."));
                }
                let n = ((end - start) / delta).ceil().max(0.) as usize;
                size(&[n])?;
                Tensor::new(vec![n], (0..n).map(|i| start + i as f32 * delta).collect())?
            }
            "ReduceMax" => {
                let value = a.data.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                let dims = if self.int("keepdims", 1) == 0 {
                    vec![]
                } else {
                    vec![1; a.dims.len()]
                };
                Tensor::new(dims, vec![value])?
            }
            "ReduceMean" | "ReduceSum" => {
                let mut axes = optional(1).map_or_else(|| self.ints("axes"), |t| t.values().collect());
                if axes.is_empty() {
                    axes = (0..a.dims.len() as i64).collect();
                }
                a.reduce(
                    &resolve_axes(axes, a.dims.len())?,
                    self.int("keepdims", 1) != 0,
                    self.name == "ReduceMean",
                )?
            }
            "CumSum" => cumsum(a, index(get(1)?.scalar()? as i64, a.dims.len())?)?,
            "Softmax" => softmax(a, axis(a.dims.len(), -1)?)?,
            "MatMul" => tensor::matmul(a, get(1)?)?,
            "Conv" | "ConvTranspose" => {
                let get_first = |key| self.ints(key).first().copied().unwrap_or(1) as usize;
                let p = self.ints("pads");
                tensor::conv(
                    a,
                    get(1)?,
                    optional(2),
                    tensor::Conv {
                        stride: get_first("strides"),
                        dilation: get_first("dilations"),
                        pads: [
                            p.first().copied().unwrap_or(0) as usize,
                            p.get(1).copied().unwrap_or(0) as usize,
                        ],
                        groups: self.int("group", 1) as usize,
                        transpose: self.name == "ConvTranspose",
                        output_pad: self.ints("output_padding").first().copied().unwrap_or(0) as usize,
                    },
                )?
            }
            _ => return Err(bad("Unsupported voice operation.")),
        };
        Ok(vec![t])
    }
}

fn erf(x: f32) -> f32 {
    let t = 1. / (1. + 0.327_591_1 * x.abs());
    let polynomial = ((((1.061_405_4 * t - 1.453_152_1) * t + 1.421_413_8) * t - 0.284_496_72) * t + 0.254_829_6) * t;
    (1. - polynomial * (-x * x).exp()).copysign(x)
}

fn resolve_axes(raw: Vec<i64>, rank: usize) -> Result<Vec<usize>> {
    let valid = raw.into_iter().map(|i| index(i, rank)).collect::<Result<Vec<_>>>()?;
    let mut sorted = valid.clone();
    sorted.sort_unstable();
    sorted.dedup();
    if sorted.len() != valid.len() {
        return Err(bad("Repeated voice axes."));
    }
    Ok(valid)
}

fn gather_elements(a: &Tensor, indices: &Tensor, axis: usize) -> Result<Tensor> {
    if a.dims.len() != indices.dims.len() {
        return Err(bad("Invalid gather element rank."));
    }
    let step = size(&a.dims[axis + 1..])?;
    let mut data = Vec::with_capacity(indices.data.len());
    for (flat, v) in indices.values().enumerate() {
        let mut pos = flat;
        let mut at = 0;
        let mut stripe = 1;
        for i in (0..a.dims.len()).rev() {
            let q = pos % indices.dims[i];
            pos /= indices.dims[i];
            if i != axis {
                if q >= a.dims[i] {
                    return Err(bad("Invalid gather element size."));
                }
                at += q * stripe;
            }
            stripe *= a.dims[i];
        }
        data.push(a.data[at + index(v, a.dims[axis])? * step]);
    }
    Tensor::new(indices.dims.clone(), data)
}

fn blocks<'a>(a: &'a Tensor, indices: &'a Tensor) -> Result<(usize, impl Iterator<Item = Result<usize>> + 'a)> {
    let width = *indices.dims.last().ok_or_else(|| bad("Missing gather indices."))?;
    if width == 0 || width > a.dims.len() {
        return Err(bad("Invalid index tuple size."));
    }
    let n = size(&a.dims[width..])?;
    let pos = indices.data.chunks_exact(width).map(move |row| {
        let mut at = 0;
        for (&p, &d) in row.iter().zip(&a.dims) {
            at = at * d + index(p as i64, d)?;
        }
        Ok(at * n)
    });
    Ok((n, pos))
}

fn gather_nd(a: &Tensor, indices: &Tensor) -> Result<Tensor> {
    let (n, from) = blocks(a, indices)?;
    let mut shape = indices.dims[..indices.dims.len() - 1].to_vec();
    shape.extend(&a.dims[*indices.dims.last().unwrap()..]);
    let mut out = Vec::with_capacity(size(&shape)?);
    for at in from {
        let at = at?;
        out.extend(&a.data[at..at + n]);
    }
    Tensor::new(shape, out)
}

fn scatter_nd(a: &Tensor, indices: &Tensor, updates: &Tensor) -> Result<Tensor> {
    let (n, positions) = blocks(a, indices)?;
    let mut data = a.data.to_vec();
    for (i, at) in positions.enumerate() {
        let at = at?;
        let patch = updates
            .data
            .get(i * n..(i + 1) * n)
            .ok_or_else(|| bad("Incomplete voice updates."))?;
        data[at..at + n].copy_from_slice(patch);
    }
    Tensor::new(a.dims.clone(), data)
}

fn nonzero(a: &Tensor) -> Result<Tensor> {
    let mut coords = vec![Vec::new(); a.dims.len()];
    let mut n = 0;
    for (mut i, _) in a.data.iter().enumerate().filter(|(_, x)| **x != 0.) {
        n += 1;
        for (&d, coords) in a.dims.iter().zip(&mut coords).rev() {
            coords.push((i % d) as f32);
            i /= d;
        }
    }
    Tensor::new(vec![a.dims.len(), n], coords.into_iter().flatten().collect())
}

fn padding(a: &Tensor, pads: &Tensor, fill: f32) -> Result<Tensor> {
    let rank = a.dims.len();
    let pads = pads.values().collect::<Vec<_>>();
    if pads.len() != 2 * rank {
        return Err(bad("Invalid pad rank."));
    }
    let dims = dimensions((0..rank).map(|i| a.dims[i] as i64 + pads[i] + pads[rank + i]))?;
    let mut out = vec![fill; size(&dims)?];
    'input: for (mut pos, &x) in a.data.iter().enumerate() {
        let mut step = 1;
        let mut at = 0;
        for i in (0..rank).rev() {
            let i0 = pos % a.dims[i];
            pos /= a.dims[i];
            let q = i0 as i64 + pads[i];
            if q < 0 || q >= dims[i] as i64 {
                continue 'input;
            }
            at += q as usize * step;
            step *= dims[i];
        }
        out[at] = x;
    }
    Tensor::new(dims, out)
}

fn cumsum(a: &Tensor, axis: usize) -> Result<Tensor> {
    let mut data = a.data.to_vec();
    let n = a.dims[axis];
    let step = size(&a.dims[axis + 1..])?;
    if n > 0 && step > 0 {
        for rows in data.chunks_exact_mut(n * step) {
            for i in step..rows.len() {
                rows[i] += rows[i - step];
            }
        }
    }
    Tensor::new(a.dims.clone(), data)
}

fn softmax(a: &Tensor, axis: usize) -> Result<Tensor> {
    let mut data = a.data.to_vec();
    let n = a.dims[axis];
    let step = size(&a.dims[axis + 1..])?;
    if n > 0 && step > 0 {
        for block in data.chunks_exact_mut(n * step) {
            for i in 0..step {
                let max = block[i..]
                    .iter()
                    .step_by(step)
                    .copied()
                    .fold(f32::NEG_INFINITY, f32::max);
                let mut total = 0.;
                for x in block[i..].iter_mut().step_by(step) {
                    *x = (*x - max).exp();
                    total += *x;
                }
                for x in block[i..].iter_mut().step_by(step) {
                    *x /= total;
                }
            }
        }
    }
    Tensor::new(a.dims.clone(), data)
}
