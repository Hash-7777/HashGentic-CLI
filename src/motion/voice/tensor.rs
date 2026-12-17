//! CPU kernels for the supported narrator checkpoint.
use std::io::{Error, Result};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub(super) struct Tensor {
    pub(super) dims: Vec<usize>,
    pub(super) data: Arc<[f32]>,
}

pub(super) fn bad(message: impl Into<String>) -> Error {
    Error::other(message.into())
}

pub(super) fn size(dims: &[usize]) -> Result<usize> {
    dims.iter()
        .try_fold(1usize, |n, d| n.checked_mul(*d))
        .filter(|&n| n <= 32 * 1024 * 1024)
        .ok_or_else(|| bad("The narrator tensor exceeds its memory limit."))
}

fn strides(dims: &[usize]) -> Vec<usize> {
    let mut n: usize = 1;
    let mut out = vec![1; dims.len()];
    for i in (0..dims.len()).rev() {
        out[i] = n;
        n = n.saturating_mul(dims[i]);
    }
    out
}

pub(super) fn index(axis: i64, len: usize) -> Result<usize> {
    let axis = if axis < 0 { axis + len as i64 } else { axis };
    usize::try_from(axis)
        .ok()
        .filter(|&i| i < len)
        .ok_or_else(|| bad("Invalid narrator tensor axis."))
}

pub(super) fn broadcast(inputs: &[&[usize]]) -> Result<Vec<usize>> {
    let rank = inputs.iter().map(|d| d.len()).max().unwrap_or(0);
    let mut dims = vec![1; rank];
    for input in inputs {
        for (&n, d) in input.iter().rev().zip(dims.iter_mut().rev()) {
            match (*d, n) {
                (_, 1) => {}
                (1, _) => *d = n,
                (a, b) if a == b => {}
                _ => return Err(bad(format!("Cannot broadcast {inputs:?}."))),
            }
        }
    }
    Ok(dims)
}

fn broadcast_strides(dims: &[usize], target_len: usize) -> Vec<usize> {
    let mut out = vec![0; target_len - dims.len()];
    out.extend(dims.iter().zip(strides(dims)).map(|(&d, s)| if d == 1 { 0 } else { s }));
    out
}

impl Tensor {
    pub(super) fn new(dims: Vec<usize>, data: Vec<f32>) -> Result<Self> {
        if size(&dims)? != data.len() {
            return Err(bad(format!(
                "Tensor shape {dims:?} does not match {} values.",
                data.len()
            )));
        }
        Ok(Self {
            dims,
            data: data.into(),
        })
    }

    pub(super) fn values(&self) -> impl Iterator<Item = i64> + '_ {
        self.data.iter().map(|&v| v as i64)
    }

    pub(super) fn scalar(&self) -> Result<f32> {
        self.data
            .first()
            .copied()
            .filter(|_| self.data.len() == 1)
            .ok_or_else(|| bad("Expected a scalar."))
    }

    pub(super) fn view(&self, dims: Vec<usize>) -> Result<Self> {
        if size(&dims)? != self.data.len() {
            return Err(bad(format!("Cannot reshape {:?} into {dims:?}.", self.dims)));
        }
        Ok(Self {
            dims,
            data: self.data.clone(),
        })
    }

    pub(super) fn map(&self, f: impl Fn(f32) -> f32) -> Result<Self> {
        Self::new(self.dims.clone(), self.data.iter().copied().map(f).collect())
    }

    pub(super) fn zip(&self, rhs: &Self, f: impl Fn(f32, f32) -> f32) -> Result<Self> {
        if self.dims == rhs.dims {
            return Self::new(
                self.dims.clone(),
                self.data.iter().zip(rhs.data.iter()).map(|(&a, &b)| f(a, b)).collect(),
            );
        }
        if rhs.dims.is_empty() {
            return self.map(|x| f(x, rhs.data[0]));
        }
        if self.dims.is_empty() {
            return rhs.map(|x| f(self.data[0], x));
        }
        let dims = broadcast(&[&self.dims, &rhs.dims])?;
        let a = broadcast_strides(&self.dims, dims.len());
        let b = broadcast_strides(&rhs.dims, dims.len());
        let n = size(&dims)?;
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            out.push(f(self.data[project(i, &dims, &a)], rhs.data[project(i, &dims, &b)]));
        }
        Self::new(dims, out)
    }

    pub(super) fn expand(&self, dims: &[usize]) -> Result<Self> {
        let dims = broadcast(&[&self.dims, dims])?;
        let a = broadcast_strides(&self.dims, dims.len());
        let n = size(&dims)?;
        let out = (0..n).map(|i| self.data[project(i, &dims, &a)]).collect();
        Self::new(dims, out)
    }

    pub(super) fn transpose(&self, perm: &[i64]) -> Result<Self> {
        if perm.len() != self.dims.len() {
            return Err(bad("Invalid transpose rank."));
        }
        let axes = perm
            .iter()
            .map(|&i| index(i, self.dims.len()))
            .collect::<Result<Vec<_>>>()?;
        let mut taken = axes.clone();
        taken.sort_unstable();
        if taken.into_iter().ne(0..self.dims.len()) {
            return Err(bad("Invalid transpose order."));
        }
        let strides = strides(&self.dims);
        let dims: Vec<_> = axes.iter().map(|&a| self.dims[a]).collect();
        let step: Vec<_> = axes.iter().map(|&a| strides[a]).collect();
        let data = (0..self.data.len())
            .map(|i| self.data[project(i, &dims, &step)])
            .collect();
        Self::new(dims, data)
    }

    pub(super) fn gather(&self, indices: &Self, axis: usize) -> Result<Self> {
        let mut dims = self.dims[..axis].to_vec();
        dims.extend(&indices.dims);
        dims.extend(&self.dims[axis + 1..]);
        let mut out = Vec::with_capacity(size(&dims)?);
        let inner = size(&self.dims[axis + 1..])?;
        let outer = size(&self.dims[..axis])?;
        let slots = indices
            .values()
            .map(|v| index(v, self.dims[axis]))
            .collect::<Result<Vec<_>>>()?;
        for x in 0..outer {
            for &i in &slots {
                let start = (x * self.dims[axis] + i) * inner;
                out.extend_from_slice(&self.data[start..start + inner]);
            }
        }
        Self::new(dims, out)
    }

    pub(super) fn slice_axis(&self, axis: usize, start: i64, end: i64, step: i64) -> Result<Self> {
        if step == 0 {
            return Err(bad("A slice step cannot be zero."));
        }
        let len = self.dims[axis] as i64;
        let norm = |i: i64| if i < 0 { i.saturating_add(len) } else { i };
        let (lo, hi) = if step < 0 { (-1, len - 1) } else { (0, len) };
        let mut i = norm(start).clamp(lo, hi);
        let end = norm(end).clamp(lo, hi);
        let mut slots = Vec::new();
        while if step > 0 { i < end } else { i > end } {
            slots.push(i as f32);
            i = i.saturating_add(step);
        }
        self.gather(&Self::new(vec![slots.len()], slots)?, axis)
    }

    pub(super) fn reduce(&self, axes: &[usize], keep: bool, mean: bool) -> Result<Self> {
        let dims: Vec<_> = self
            .dims
            .iter()
            .enumerate()
            .map(|(i, &d)| if axes.contains(&i) { 1 } else { d })
            .collect();
        let mut out = vec![0.; size(&dims)?];
        let steps = broadcast_strides(&dims, dims.len());
        for (i, &v) in self.data.iter().enumerate() {
            out[project(i, &self.dims, &steps)] += v;
        }
        if mean {
            let n = axes.iter().map(|&a| self.dims[a]).product::<usize>() as f32;
            for x in &mut out {
                *x /= n;
            }
        }
        let dims = dims
            .into_iter()
            .enumerate()
            .filter_map(|(i, d)| (keep || !axes.contains(&i)).then_some(d))
            .collect();
        Self::new(dims, out)
    }
}

fn project(mut flat: usize, dims: &[usize], step: &[usize]) -> usize {
    let mut offset = 0;
    for (&d, &s) in dims.iter().zip(step).rev() {
        offset += (flat % d) * s;
        flat /= d;
    }
    offset
}

pub(super) fn concat(inputs: &[&Tensor], axis: usize) -> Result<Tensor> {
    let mut dims = inputs[0].dims.clone();
    if inputs.iter().any(|x| {
        x.dims.len() != dims.len()
            || x.dims
                .iter()
                .zip(&dims)
                .enumerate()
                .any(|(a, (x, y))| a != axis && x != y)
    }) {
        return Err(bad("Invalid narrator concatenation shapes."));
    }
    dims[axis] = inputs.iter().map(|x| x.dims[axis]).sum();
    let before = size(&dims[..axis])?;
    let after = size(&dims[axis + 1..])?;
    let mut data = Vec::with_capacity(size(&dims)?);
    for a in 0..before {
        for x in inputs {
            let n = x.dims[axis] * after;
            data.extend_from_slice(&x.data[a * n..(a + 1) * n]);
        }
    }
    Tensor::new(dims, data)
}

pub(super) fn matmul(a: &Tensor, b: &Tensor) -> Result<Tensor> {
    let (a_rank, b_rank) = (a.dims.len(), b.dims.len());
    if a_rank < 2 || b_rank < 2 || a.dims[a_rank - 1] != b.dims[b_rank - 2] {
        return Err(bad(format!("Invalid matrix shapes {:?} and {:?}.", a.dims, b.dims)));
    }
    let (m, k, n) = (a.dims[a_rank - 2], a.dims[a_rank - 1], b.dims[b_rank - 1]);
    let (ab, bb) = (&a.dims[..a_rank - 2], &b.dims[..b_rank - 2]);
    let batches = broadcast(&[ab, bb])?;
    let astr = broadcast_strides(ab, batches.len());
    let bstr = broadcast_strides(bb, batches.len());
    let mut dims = batches.clone();
    dims.extend([m, n]);
    let mut out = vec![0.; size(&dims)?];
    for batch in 0..size(&batches)? {
        let aa = project(batch, &batches, &astr) * m * k;
        let ba = project(batch, &batches, &bstr) * k * n;
        for i in 0..m {
            let d = &mut out[(batch * m + i) * n..(batch * m + i + 1) * n];
            for j in 0..k {
                let scalar = a.data[aa + i * k + j];
                axpy(d, &b.data[ba + j * n..ba + (j + 1) * n], scalar);
            }
        }
    }
    Tensor::new(dims, out)
}

#[inline]
fn axpy(y: &mut [f32], x: &[f32], a: f32) {
    for (y, x) in y.iter_mut().zip(x) {
        *y += a * x;
    }
}

pub(super) struct Conv {
    pub(super) stride: usize,
    pub(super) dilation: usize,
    pub(super) pads: [usize; 2],
    pub(super) groups: usize,
    pub(super) transpose: bool,
    pub(super) output_pad: usize,
}

pub(super) fn conv(x: &Tensor, w: &Tensor, bias: Option<&Tensor>, c: Conv) -> Result<Tensor> {
    let [batch, ic, width] = x.dims.as_slice() else {
        return Err(bad("Expected a 1D convolution input."));
    };
    let [f, cg, k] = w.dims.as_slice() else {
        return Err(bad("Expected a 1D convolution kernel."));
    };
    if c.groups == 0 || c.stride == 0 || c.dilation == 0 || *k == 0 || *width == 0 {
        return Err(bad("Invalid narrator convolution options."));
    }
    let oc = if c.transpose { cg * c.groups } else { *f };
    if ic % c.groups != 0 || oc % c.groups != 0 || if c.transpose { *f != *ic } else { cg * c.groups != *ic } {
        return Err(bad("Convolution channel counts do not match."));
    }
    let [left, right] = c.pads;
    let span = c.dilation * (k - 1) + 1;
    let ow = if c.transpose {
        ((width - 1) * c.stride + span + c.output_pad).checked_sub(left + right)
    } else {
        (width + left + right).checked_sub(span).map(|d| d / c.stride + 1)
    }
    .filter(|&n| n > 0)
    .ok_or_else(|| bad("Invalid output width."))?;
    let dims = vec![*batch, oc, ow];
    let mut out = vec![0.; size(&dims)?];
    let (ig, og) = (ic / c.groups, oc / c.groups);
    for b in 0..*batch {
        for o in 0..oc {
            let dst = &mut out[(b * oc + o) * ow..(b * oc + o + 1) * ow];
            if let Some(bias) = bias {
                dst.fill(*bias.data.get(o).ok_or_else(|| bad("Incomplete convolution bias."))?);
            }
            for i in 0..ig {
                let channel = o / og * ig + i;
                let src = &x.data[(b * ic + channel) * width..(b * ic + channel + 1) * width];
                let wi = if c.transpose { channel * og + o % og } else { o * ig + i };
                let weights = &w.data[wi * k..(wi + 1) * k];
                for (j, &weight) in weights.iter().enumerate() {
                    let offset = (j * c.dilation) as isize - left as isize;
                    let (source_len, dest_len) = if c.transpose { (*width, ow) } else { (ow, *width) };
                    let stride = c.stride as isize;
                    let start = (-offset).max(0).div_euclid(stride) + isize::from((-offset).max(0) % stride != 0);
                    let end = (dest_len as isize - 1 - offset).div_euclid(stride) + 1;
                    let end = end.min(source_len as isize).max(start);
                    let (start, end) = (start as usize, end as usize);
                    if start == end {
                        continue;
                    }
                    let at = (offset + start as isize * stride) as usize;
                    if c.stride == 1 {
                        if c.transpose {
                            axpy(&mut dst[at..at + end - start], &src[start..end], weight);
                        } else {
                            axpy(&mut dst[start..end], &src[at..at + end - start], weight);
                        }
                    } else if c.transpose {
                        for (src, i) in src[start..end].iter().zip((at..).step_by(c.stride)) {
                            dst[i] += weight * src;
                        }
                    } else {
                        for (dst, i) in dst[start..end].iter_mut().zip((at..).step_by(c.stride)) {
                            *dst += weight * src[i];
                        }
                    }
                }
            }
        }
    }
    Tensor::new(dims, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kernel(transpose: bool, stride: usize) -> Conv {
        Conv {
            stride,
            dilation: 1,
            pads: [0, 0],
            groups: 1,
            transpose,
            output_pad: 0,
        }
    }

    #[test]
    fn convolution_and_transposed_convolution_match_reference_values() {
        let input = Tensor::new(vec![1, 1, 3], vec![1., 2., 3.]).unwrap();
        let weights = Tensor::new(vec![1, 1, 2], vec![2., 3.]).unwrap();
        let normal = conv(&input, &weights, None, kernel(false, 1)).unwrap();
        assert_eq!(normal.dims, [1, 1, 2]);
        assert_eq!(&*normal.data, &[8., 13.]);
        let upsampled = conv(&input, &weights, None, kernel(true, 2)).unwrap();
        assert_eq!(upsampled.dims, [1, 1, 6]);
        assert_eq!(&*upsampled.data, &[2., 3., 4., 6., 6., 9.]);
    }

    #[test]
    fn broadcasts_batched_matrix_products() {
        let a = Tensor::new(vec![2, 1, 2], vec![1., 2., 3., 4.]).unwrap();
        let b = Tensor::new(vec![2, 1], vec![5., 7.]).unwrap();
        let c = matmul(&a, &b).unwrap();
        assert_eq!(c.dims, [2, 1, 1]);
        assert_eq!(&*c.data, &[19., 43.]);
    }
}
