use std::collections::{BTreeMap, HashMap};
use std::f64::consts::PI;

use jiff::civil::{Date, DateTime};
use jiff::Timestamp;

pub const MAX_CHAR_FEATURES: usize = 30_000;
pub const HALF_LIFE_DAYS: f64 = 150.0;

#[derive(Clone, Debug)]
pub struct TrainingRecord {
    pub transaction_id: String,
    pub occurred_at: Date,
    pub label: String,
    pub amount_cents: i64,
    pub account_id: String,
    pub account_type: String,
    pub category_id: String,
}

#[derive(Clone, Debug)]
pub struct InferenceInput<'a> {
    pub occurred_at: Date,
    pub label: &'a str,
    pub amount_cents: i64,
    pub account_id: &'a str,
    pub account_type: &'a str,
}

pub fn parse_calendar_date(raw: &str) -> Option<Date> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.len() == 10 {
        return trimmed.parse::<Date>().ok();
    }
    if let Some(prefix) = trimmed.get(..10) {
        let valid_ts = trimmed.parse::<Timestamp>().is_ok()
            || trimmed.parse::<DateTime>().is_ok()
            || trimmed.parse::<jiff::Zoned>().is_ok();
        if valid_ts {
            return prefix.parse::<Date>().ok();
        }
    }
    None
}

fn clean_description(label: &str) -> String {
    let trimmed = label.trim();
    if trimmed.chars().any(char::is_alphanumeric) {
        trimmed.to_lowercase()
    } else {
        "missingdescription".to_string()
    }
}

/// Extract unicode word 1-grams and 2-grams matching `r'(?u)\b\w+\b'` and `ngram_range=(1, 2)`.
fn extract_word_ngrams(text: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_alphanumeric() || ch == '_' {
            current.push(ch);
        } else if !current.is_empty() {
            words.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        words.push(current);
    }

    let mut ngrams = Vec::with_capacity(words.len() * 2);
    for w in &words {
        ngrams.push(w.clone());
    }
    for pair in words.windows(2) {
        ngrams.push(format!("{} {}", pair[0], pair[1]));
    }
    ngrams
}

/// Extract `char_wb` n-grams of length 3..=5 matching scikit-learn's `TfidfVectorizer(analyzer='char_wb', ngram_range=(3, 5))`.
fn extract_char_wb_ngrams(text: &str) -> Vec<String> {
    let mut ngrams = Vec::new();
    for word in text.split_whitespace() {
        let mut padded: Vec<char> = Vec::with_capacity(word.chars().count() + 2);
        padded.push(' ');
        padded.extend(word.chars());
        padded.push(' ');
        let len = padded.len();
        for n in 3..=5 {
            if len < n {
                continue;
            }
            for i in 0..=(len - n) {
                let gram: String = padded[i..i + n].iter().collect();
                ngrams.push(gram);
            }
        }
    }
    ngrams
}

#[derive(Clone, Debug)]
struct TfidfModel {
    vocab: HashMap<String, usize>,
    idf: Vec<f64>,
}

impl TfidfModel {
    fn fit_transform(
        docs: &[Vec<String>],
        max_features: Option<usize>,
    ) -> (Self, Vec<Vec<(usize, f64)>>) {
        let n_docs = docs.len() as f64;
        let mut term_freq: HashMap<String, usize> = HashMap::new();
        let mut doc_freq: HashMap<String, usize> = HashMap::new();

        for doc in docs {
            let mut seen_in_doc: HashMap<&str, usize> = HashMap::new();
            for token in doc {
                *seen_in_doc.entry(token.as_str()).or_insert(0) += 1;
            }
            for (tok, cnt) in seen_in_doc {
                *term_freq.entry(tok.to_string()).or_insert(0) += cnt;
                *doc_freq.entry(tok.to_string()).or_insert(0) += 1;
            }
        }

        let mut terms: Vec<String> = if let Some(limit) = max_features {
            if term_freq.len() > limit {
                let mut pairs: Vec<(String, usize)> = term_freq.into_iter().collect();
                pairs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
                pairs.truncate(limit);
                pairs.into_iter().map(|(t, _)| t).collect()
            } else {
                term_freq.into_keys().collect()
            }
        } else {
            term_freq.into_keys().collect()
        };
        terms.sort();

        let mut vocab = HashMap::with_capacity(terms.len());
        let mut idf = Vec::with_capacity(terms.len());
        for (idx, term) in terms.into_iter().enumerate() {
            let df = *doc_freq.get(&term).unwrap_or(&0) as f64;
            let idf_val = ((1.0 + n_docs) / (1.0 + df)).ln() + 1.0;
            vocab.insert(term, idx);
            idf.push(idf_val);
        }

        let model = Self { vocab, idf };
        let rows = docs.iter().map(|d| model.transform_tokens(d)).collect();
        (model, rows)
    }

    fn num_features(&self) -> usize {
        self.idf.len()
    }

    fn transform_tokens(&self, tokens: &[String]) -> Vec<(usize, f64)> {
        if tokens.is_empty() || self.vocab.is_empty() {
            return Vec::new();
        }
        let mut counts: BTreeMap<usize, f64> = BTreeMap::new();
        for tok in tokens {
            if let Some(&idx) = self.vocab.get(tok) {
                *counts.entry(idx).or_insert(0.0) += 1.0;
            }
        }
        if counts.is_empty() {
            return Vec::new();
        }
        let mut norm_sq = 0.0;
        let mut weighted: Vec<(usize, f64)> = counts
            .into_iter()
            .map(|(idx, tf)| {
                let val = tf * self.idf[idx];
                norm_sq += val * val;
                (idx, val)
            })
            .collect();
        let norm = norm_sq.sqrt();
        if norm > 0.0 {
            for (_, v) in &mut weighted {
                *v /= norm;
            }
        }
        weighted
    }
}

fn raw_numeric_features(occurred_at: Date, amount_cents: i64) -> [f64; 6] {
    let amt = amount_cents as f64;
    let log_amount = amt.abs().ln_1p();
    let direction = if amount_cents > 0 {
        1.0
    } else if amount_cents < 0 {
        -1.0
    } else {
        0.0
    };
    let month0 = f64::from(occurred_at.month() - 1);
    let weekday0 = f64::from(occurred_at.weekday().to_monday_zero_offset());
    let month_angle = 2.0 * PI * month0 / 12.0;
    let weekday_angle = 2.0 * PI * weekday0 / 7.0;
    [
        log_amount,
        direction,
        month_angle.sin(),
        month_angle.cos(),
        weekday_angle.sin(),
        weekday_angle.cos(),
    ]
}

#[derive(Clone, Debug)]
pub struct FeaturePipeline {
    word_tfidf: TfidfModel,
    char_tfidf: TfidfModel,
    account_id_vocab: HashMap<String, usize>,
    account_type_vocab: HashMap<String, usize>,
    numeric_mean: [f64; 6],
    numeric_scale: [f64; 6],
    offset_acct_id: usize,
    offset_acct_type: usize,
    offset_numeric: usize,
    offset_char: usize,
    pub num_features: usize,
}

impl FeaturePipeline {
    pub fn fit_transform(records: &[TrainingRecord]) -> (Self, Vec<Vec<(usize, f64)>>) {
        let descriptions: Vec<String> = records
            .iter()
            .map(|r| clean_description(&r.label))
            .collect();

        let word_docs: Vec<Vec<String>> = descriptions
            .iter()
            .map(|d| extract_word_ngrams(d))
            .collect();
        let char_docs: Vec<Vec<String>> = descriptions
            .iter()
            .map(|d| extract_char_wb_ngrams(d))
            .collect();

        let (word_tfidf, word_rows) = TfidfModel::fit_transform(&word_docs, None);
        let (char_tfidf, char_rows) =
            TfidfModel::fit_transform(&char_docs, Some(MAX_CHAR_FEATURES));

        let mut acct_ids: Vec<String> = records.iter().map(|r| r.account_id.clone()).collect();
        acct_ids.sort();
        acct_ids.dedup();
        let account_id_vocab: HashMap<String, usize> = acct_ids
            .into_iter()
            .enumerate()
            .map(|(i, s)| (s, i))
            .collect();

        let mut acct_types: Vec<String> = records.iter().map(|r| r.account_type.clone()).collect();
        acct_types.sort();
        acct_types.dedup();
        let account_type_vocab: HashMap<String, usize> = acct_types
            .into_iter()
            .enumerate()
            .map(|(i, s)| (s, i))
            .collect();

        // StandardScaler (population mean and std, ddof=0)
        let n = records.len() as f64;
        let raw_nums: Vec<[f64; 6]> = records
            .iter()
            .map(|r| raw_numeric_features(r.occurred_at, r.amount_cents))
            .collect();
        let mut mean = [0.0; 6];
        for row in &raw_nums {
            for j in 0..6 {
                mean[j] += row[j];
            }
        }
        if n > 0.0 {
            for m in &mut mean {
                *m /= n;
            }
        }
        let mut var = [0.0; 6];
        for row in &raw_nums {
            for j in 0..6 {
                let d = row[j] - mean[j];
                var[j] += d * d;
            }
        }
        let mut scale = [1.0; 6];
        if n > 0.0 {
            for j in 0..6 {
                let std = (var[j] / n).sqrt();
                scale[j] = if std > 1e-12 { std } else { 1.0 };
            }
        }

        let offset_acct_id = word_tfidf.num_features();
        let offset_acct_type = offset_acct_id + account_id_vocab.len();
        let offset_numeric = offset_acct_type + account_type_vocab.len();
        let offset_char = offset_numeric + 6;
        let num_features = offset_char + char_tfidf.num_features();

        let pipeline = Self {
            word_tfidf,
            char_tfidf,
            account_id_vocab,
            account_type_vocab,
            numeric_mean: mean,
            numeric_scale: scale,
            offset_acct_id,
            offset_acct_type,
            offset_numeric,
            offset_char,
            num_features,
        };

        let mut rows = Vec::with_capacity(records.len());
        for i in 0..records.len() {
            let mut row = Vec::with_capacity(word_rows[i].len() + char_rows[i].len() + 8);
            row.extend_from_slice(&word_rows[i]);
            if let Some(&idx) = pipeline.account_id_vocab.get(&records[i].account_id) {
                row.push((pipeline.offset_acct_id + idx, 1.0));
            }
            if let Some(&idx) = pipeline.account_type_vocab.get(&records[i].account_type) {
                row.push((pipeline.offset_acct_type + idx, 1.0));
            }
            for (j, &val) in raw_nums[i].iter().enumerate() {
                let scaled = (val - pipeline.numeric_mean[j]) / pipeline.numeric_scale[j];
                if scaled != 0.0 {
                    row.push((pipeline.offset_numeric + j, scaled));
                }
            }
            for &(c_idx, val) in &char_rows[i] {
                row.push((pipeline.offset_char + c_idx, val));
            }
            rows.push(row);
        }

        (pipeline, rows)
    }

    pub fn transform(&self, input: &InferenceInput<'_>) -> Vec<(usize, f64)> {
        let desc = clean_description(input.label);
        let word_tokens = extract_word_ngrams(&desc);
        let char_tokens = extract_char_wb_ngrams(&desc);
        let word_vec = self.word_tfidf.transform_tokens(&word_tokens);
        let char_vec = self.char_tfidf.transform_tokens(&char_tokens);

        let mut row = Vec::with_capacity(word_vec.len() + char_vec.len() + 8);
        row.extend(word_vec);
        if let Some(&idx) = self.account_id_vocab.get(input.account_id) {
            row.push((self.offset_acct_id + idx, 1.0));
        }
        if let Some(&idx) = self.account_type_vocab.get(input.account_type) {
            row.push((self.offset_acct_type + idx, 1.0));
        }
        let raw_num = raw_numeric_features(input.occurred_at, input.amount_cents);
        for (j, &val) in raw_num.iter().enumerate() {
            let scaled = (val - self.numeric_mean[j]) / self.numeric_scale[j];
            if scaled != 0.0 {
                row.push((self.offset_numeric + j, scaled));
            }
        }
        for (c_idx, val) in char_vec {
            row.push((self.offset_char + c_idx, val));
        }
        row
    }
}

pub fn time_decay_weights(records: &[TrainingRecord], half_life_days: f64) -> Vec<f64> {
    if records.is_empty() {
        return Vec::new();
    }
    let newest = records.iter().map(|r| r.occurred_at).max().unwrap();
    let mut weights: Vec<f64> = records
        .iter()
        .map(|r| {
            let age = f64::from((newest - r.occurred_at).get_days());
            2.0_f64.powf(-age / half_life_days).max(f64::MIN_POSITIVE)
        })
        .collect();
    let mean = weights.iter().sum::<f64>() / (weights.len() as f64);
    if mean > 0.0 {
        for w in &mut weights {
            *w /= mean;
        }
    }
    weights
}
