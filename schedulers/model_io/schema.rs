// The `schema.json` of a model, shared by training and inference.

use std::path::Path;

pub const SCHEMA_VERSION: u32 = 7;
pub const OP_UNK: u32 = 0;
pub const OP_CONST: u32 = 1;

#[derive(serde::Deserialize)]
pub struct Schema {
  pub schema_version: u32,
  pub application: String,
  /// Sorted, like `rules`.
  pub ops: Vec<String>,
  pub rules: Vec<String>,
}

/// `-?digits`, `-?digits/digits` or `-?digits.digits`.
pub fn is_constant_op(op: &str) -> bool {
  let s = op.strip_prefix('-').unwrap_or(op);
  if let Some((num, den)) = s.split_once('/') {
    return is_digits(num) && is_digits(den);
  }
  if let Some((int, frac)) = s.split_once('.') {
    return is_digits(int) && is_digits(frac);
  }
  is_digits(s)
}

fn is_digits(s: &str) -> bool {
  !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// `(negative, magnitude, is_int)`
fn parse_const_value(op: &str) -> Option<(bool, f64, bool)> {
  if !is_constant_op(op) {
    return None;
  }
  let (negative, rest) = match op.strip_prefix('-') {
    Some(rest) => (true, rest),
    None => (false, op),
  };
  let (num_str, den_str) = rest.split_once('/').unwrap_or((rest, "1"));
  let num: f64 = num_str.parse().expect("is_constant_op guarantees digits");
  let den: f64 = den_str.parse().expect("is_constant_op guarantees digits");
  // serde_json writes inf as null.
  let mut mag = if den == 0.0 { 0.0 } else { (num / den).abs() };
  if !mag.is_finite() {
    mag = f64::MAX;
  }
  let is_int = !rest.contains('/') && !rest.contains('.');
  Some((negative, mag, is_int))
}

/// `(sign, log_abs)`; zero has sign 0.
fn sign_log(negative: bool, mag: f64) -> (f32, f32) {
  let sign = if mag == 0.0 {
    0.0
  } else if negative {
    -1.0
  } else {
    1.0
  };
  (sign, (1.0 + mag).ln() as f32)
}

pub fn is_named_const(op: &str) -> bool {
  matches!(op, "PI" | "+inf.0" | "-inf.0")
}

/// `[sign, log_abs, is_int, is_zero, is_one, is_neg_one, is_named]`
pub fn const_value_feats(op: &str) -> [f32; 7] {
  if is_named_const(op) {
    return [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];
  }
  match parse_const_value(op) {
    None => [0.0; 7],
    Some((negative, mag, is_int)) => {
      let (sign, log_abs) = sign_log(negative, mag);
      let is_zero = mag == 0.0;
      let is_one = mag == 1.0 && !negative;
      let is_neg_one = mag == 1.0 && negative;
      [
        sign,
        log_abs,
        if is_int { 1.0 } else { 0.0 },
        if is_zero { 1.0 } else { 0.0 },
        if is_one { 1.0 } else { 0.0 },
        if is_neg_one { 1.0 } else { 0.0 },
        0.0,
      ]
    }
  }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OpCategory {
  Arithmetic,
  Transcendental,
  Constant,
  Other,
}

pub fn categorize_op(op: &str) -> OpCategory {
  if is_constant_op(op) || is_named_const(op) {
    return OpCategory::Constant;
  }
  match op {
    "+" | "-" | "*" | "/" | "neg" | "fabs" | "fma" | "fmod" | "copysign" => OpCategory::Arithmetic,
    "sqrt" | "cbrt" | "pow" | "exp" | "expm1" | "log" | "log1p" | "sin" | "cos" | "tan"
    | "sinh" | "cosh" | "tanh" | "asin" | "acos" | "atan" | "atan2" | "asinh" | "acosh"
    | "atanh" | "hypot" => OpCategory::Transcendental,
    _ => OpCategory::Other,
  }
}

impl Schema {
  pub fn load(path: &Path) -> Result<Schema, String> {
    let data = std::fs::read_to_string(path).map_err(|e| format!("read: {e}"))?;
    let schema: Schema = serde_json::from_str(&data).map_err(|e| format!("parse: {e}"))?;
    if schema.schema_version != SCHEMA_VERSION {
      return Err(format!(
        "schema_version mismatch: got {}, want {SCHEMA_VERSION}",
        schema.schema_version
      ));
    }
    Ok(schema)
  }

  pub fn op_id(&self, op: &str) -> u32 {
    let is_const = is_constant_op(op) || is_named_const(op);
    if is_const {
      return OP_CONST;
    }
    // `ops` is sorted.
    match self.ops.binary_search_by(|probe| probe.as_str().cmp(op)) {
      Ok(idx) => 2 + idx as u32,
      Err(_) => OP_UNK,
    }
  }
}
