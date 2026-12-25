use std::collections::VecDeque;

/// L2-regularized Multinomial Logistic Regression trained via two-loop L-BFGS.
///
/// Objective:
///   L(W, b) = sum_i sample_weight[i] * (-log softmax(W x_i + b)[y_i]) + (1 / (2 * C)) * ||W||_F^2
/// Matches `sklearn.linear_model.LogisticRegression(C=3.0, penalty='l2', fit_intercept=True)`.
#[derive(Clone, Debug)]
pub struct MultinomialLogisticRegression {
    pub num_classes: usize,
    pub num_features: usize,
    /// Flat row-major weights of length `num_classes * num_features`.
    weights: Vec<f64>,
    /// Intercepts of length `num_classes`.
    biases: Vec<f64>,
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
}

fn softmax_inplace(logits: &mut [f64]) {
    let max_val = logits.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mut sum = 0.0;
    for v in logits.iter_mut() {
        *v = (*v - max_val).exp();
        sum += *v;
    }
    if sum > 0.0 {
        for v in logits.iter_mut() {
            *v /= sum;
        }
    }
}

impl MultinomialLogisticRegression {
    pub fn fit(
        rows: &[Vec<(usize, f64)>],
        labels: &[usize],
        sample_weights: &[f64],
        num_classes: usize,
        num_features: usize,
        c_reg: f64,
        max_iter: usize,
    ) -> Result<Self, String> {
        if num_classes < 2 {
            return Err("Need at least 2 classes".to_string());
        }
        let dim = num_classes * (num_features + 1);
        let inv_c = 1.0 / c_reg;

        let eval = |params: &[f64], grad: &mut [f64]| -> f64 {
            grad.fill(0.0);
            let mut loss = 0.0;
            let stride = num_features + 1;
            let mut logits = vec![0.0; num_classes];

            for (i, row) in rows.iter().enumerate() {
                let w_i = sample_weights[i];
                let y_i = labels[i];
                for (k, logit) in logits.iter_mut().enumerate() {
                    let base = k * stride;
                    let mut z = params[base + num_features]; // bias
                    for &(f_idx, f_val) in row {
                        z += params[base + f_idx] * f_val;
                    }
                    *logit = z;
                }

                // Stable log-softmax
                let max_z = logits.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                let mut sum_exp = 0.0;
                for z in &mut logits {
                    *z = (*z - max_z).exp();
                    sum_exp += *z;
                }
                let log_sum_exp = max_z + sum_exp.ln();
                let target_z = {
                    let base = y_i * stride;
                    let mut z = params[base + num_features];
                    for &(f_idx, f_val) in row {
                        z += params[base + f_idx] * f_val;
                    }
                    z
                };
                loss += w_i * (log_sum_exp - target_z);

                let inv_sum = 1.0 / sum_exp;
                for (k, &exp_val) in logits.iter().enumerate() {
                    let p_k = exp_val * inv_sum;
                    let diff = w_i * (p_k - if k == y_i { 1.0 } else { 0.0 });
                    let base = k * stride;
                    grad[base + num_features] += diff;
                    for &(f_idx, f_val) in row {
                        grad[base + f_idx] += diff * f_val;
                    }
                }
            }

            // L2 penalty on weights only (not biases)
            for k in 0..num_classes {
                let base = k * stride;
                for j in 0..num_features {
                    let w = params[base + j];
                    loss += 0.5 * inv_c * w * w;
                    grad[base + j] += inv_c * w;
                }
            }
            loss
        };

        // Two-loop L-BFGS with Armijo backtracking line search
        let m = 10usize;
        let mut x = vec![0.0; dim];
        let mut g = vec![0.0; dim];
        let mut f = eval(&x, &mut g);

        let mut s_hist: VecDeque<Vec<f64>> = VecDeque::with_capacity(m);
        let mut y_hist: VecDeque<Vec<f64>> = VecDeque::with_capacity(m);
        let mut rho_hist: VecDeque<f64> = VecDeque::with_capacity(m);

        let mut x_new = vec![0.0; dim];
        let mut g_new = vec![0.0; dim];
        let mut q = vec![0.0; dim];
        let mut d = vec![0.0; dim];

        for _ in 0..max_iter {
            let g_inf = g.iter().map(|v| v.abs()).fold(0.0_f64, f64::max);
            if g_inf < 1e-5 {
                break;
            }

            // Compute L-BFGS search direction d = -H * g
            q.copy_from_slice(&g);
            let k_hist = s_hist.len();
            let mut alphas = vec![0.0; k_hist];
            for i in (0..k_hist).rev() {
                let alpha = rho_hist[i] * dot(&s_hist[i], &q);
                alphas[i] = alpha;
                for j in 0..dim {
                    q[j] -= alpha * y_hist[i][j];
                }
            }
            let gamma = if k_hist > 0 {
                let sy = dot(&s_hist[k_hist - 1], &y_hist[k_hist - 1]);
                let yy = dot(&y_hist[k_hist - 1], &y_hist[k_hist - 1]);
                if yy > 1e-16 {
                    sy / yy
                } else {
                    1.0
                }
            } else {
                1.0 / (g_inf.max(1.0))
            };
            for j in 0..dim {
                d[j] = gamma * q[j];
            }
            for i in 0..k_hist {
                let beta = rho_hist[i] * dot(&y_hist[i], &d);
                let coeff = alphas[i] - beta;
                for j in 0..dim {
                    d[j] += coeff * s_hist[i][j];
                }
            }
            for v in &mut d {
                *v = -*v;
            }

            let mut dg = dot(&d, &g);
            if dg >= 0.0 {
                // Fallback to steepest descent if direction is not a descent direction
                for j in 0..dim {
                    d[j] = -g[j];
                }
                dg = -dot(&g, &g);
                s_hist.clear();
                y_hist.clear();
                rho_hist.clear();
            }

            // Armijo backtracking line search
            let mut step = 1.0;
            let c1 = 1e-4;
            let mut f_new = f;
            let mut accepted = false;
            for _ in 0..25 {
                for j in 0..dim {
                    x_new[j] = x[j] + step * d[j];
                }
                f_new = eval(&x_new, &mut g_new);
                if f_new.is_finite() && f_new <= f + c1 * step * dg {
                    accepted = true;
                    break;
                }
                step *= 0.5;
            }
            if !accepted {
                break;
            }

            let mut s = vec![0.0; dim];
            let mut y = vec![0.0; dim];
            for j in 0..dim {
                s[j] = x_new[j] - x[j];
                y[j] = g_new[j] - g[j];
            }
            let sy = dot(&s, &y);
            if sy > 1e-14 {
                if s_hist.len() == m {
                    s_hist.pop_front();
                    y_hist.pop_front();
                    rho_hist.pop_front();
                }
                s_hist.push_back(s);
                y_hist.push_back(y);
                rho_hist.push_back(1.0 / sy);
            }

            let f_diff = (f - f_new).abs() / f.abs().max(1.0);
            x.copy_from_slice(&x_new);
            g.copy_from_slice(&g_new);
            f = f_new;

            if f_diff < 1e-9 {
                break;
            }
        }

        let stride = num_features + 1;
        let mut weights = Vec::with_capacity(num_classes * num_features);
        let mut biases = Vec::with_capacity(num_classes);
        for k in 0..num_classes {
            let base = k * stride;
            weights.extend_from_slice(&x[base..base + num_features]);
            biases.push(x[base + num_features]);
        }

        Ok(Self {
            num_classes,
            num_features,
            weights,
            biases,
        })
    }

    pub fn predict_proba(&self, row: &[(usize, f64)]) -> Vec<f64> {
        let mut logits = self.biases.clone();
        for (k, logit) in logits.iter_mut().enumerate() {
            let base = k * self.num_features;
            for &(f_idx, f_val) in row {
                if f_idx < self.num_features {
                    *logit += self.weights[base + f_idx] * f_val;
                }
            }
        }
        softmax_inplace(&mut logits);
        logits
    }
}
