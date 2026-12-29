// Sliced from risinglight src/types/{blob,vector}.rs: Blob, BlobRef, Vector, VectorRef.

use std::borrow::Borrow;
use std::ops::Deref;
use std::str::FromStr;

use ref_cast::RefCast;

use super::F64;

/// Binary large object.
#[derive(PartialEq, Eq, PartialOrd, Ord, Hash, Clone, Default)]
pub struct Blob(Box<[u8]>);

impl From<&[u8]> for Blob {
  fn from(bytes: &[u8]) -> Self {
    Blob(bytes.into())
  }
}

impl From<Vec<u8>> for Blob {
  fn from(vec: Vec<u8>) -> Self {
    Blob(vec.into())
  }
}

impl Borrow<BlobRef> for Blob {
  fn borrow(&self) -> &BlobRef {
    self
  }
}

impl AsRef<BlobRef> for Blob {
  fn as_ref(&self) -> &BlobRef {
    self
  }
}

impl Deref for Blob {
  type Target = BlobRef;

  fn deref(&self) -> &Self::Target {
    BlobRef::new(&self.0)
  }
}

impl Blob {
  pub fn is_empty(&self) -> bool {
    self.0.is_empty()
  }
}

/// An error which can be returned when parsing a blob.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum ParseBlobError {
  #[error("invalid hex: {0}")]
  Int(#[from] std::num::ParseIntError),
  #[error("unexpected end of string")]
  UnexpectedEof,
  #[error("invalid character")]
  InvalidChar,
}

impl FromStr for Blob {
  type Err = ParseBlobError;

  fn from_str(mut s: &str) -> Result<Self, Self::Err> {
    let mut v = Vec::with_capacity(s.len());
    while !s.is_empty() {
      if let Some(ss) = s.strip_prefix("\\x") {
        if ss.len() < 2 {
          return Err(ParseBlobError::UnexpectedEof);
        }
        if !s.is_char_boundary(2) {
          return Err(ParseBlobError::InvalidChar);
        }
        v.push(u8::from_str_radix(&ss[..2], 16)?);
        s = &ss[2..];
      } else {
        if !s.is_char_boundary(1) {
          return Err(ParseBlobError::InvalidChar);
        }
        v.push(s.as_bytes()[0]);
        s = &s[1..];
      }
    }
    Ok(v.into())
  }
}

impl std::fmt::Debug for Blob {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "{:?}", self.as_ref())
  }
}

impl std::fmt::Display for Blob {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "{}", self.as_ref())
  }
}

/// A slice of a blob.
#[repr(transparent)]
#[derive(PartialEq, Eq, PartialOrd, Ord, RefCast, Hash)]
pub struct BlobRef([u8]);

impl BlobRef {
  pub fn new(bytes: &[u8]) -> &Self {
    // SAFETY: `&BlobRef` and `&[u8]` have the same layout.
    BlobRef::ref_cast(bytes)
  }
}

impl ToOwned for BlobRef {
  type Owned = Blob;

  fn to_owned(&self) -> Self::Owned {
    self.as_ref().into()
  }
}

impl AsRef<[u8]> for BlobRef {
  fn as_ref(&self) -> &[u8] {
    &self.0
  }
}

impl Deref for BlobRef {
  type Target = [u8];

  fn deref(&self) -> &Self::Target {
    &self.0
  }
}

impl std::fmt::Debug for BlobRef {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "'{self}'")
  }
}

impl std::fmt::Display for BlobRef {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    for &b in &self.0 {
      match b {
        b'\\' => write!(f, "\\\\")?,
        b'\'' => write!(f, "''")?,
        32..=126 => write!(f, "{}", b as char)?,
        _ => write!(f, "\\x{b:02X}")?,
      }
    }
    Ok(())
  }
}

/// A vector is a specialized array type for floating point numbers.
#[derive(PartialOrd, Ord, PartialEq, Eq, Debug, Clone, Default, Hash)]
pub struct Vector(Box<[F64]>);

impl Vector {
  pub fn new(values: Vec<f64>) -> Self {
    Self(values.into_iter().map(F64::from).collect())
  }

  pub fn new_from_ordered_f64(values: Vec<F64>) -> Self {
    Self(values.into())
  }
}

impl std::fmt::Display for Vector {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(
      f,
      "[{}]",
      self
        .0
        .iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join(",")
    )
  }
}

impl From<&[F64]> for Vector {
  fn from(values: &[F64]) -> Self {
    Vector(values.into())
  }
}

impl From<Vec<F64>> for Vector {
  fn from(vec: Vec<F64>) -> Self {
    Vector(vec.into())
  }
}

impl Borrow<VectorRef> for Vector {
  fn borrow(&self) -> &VectorRef {
    self
  }
}

impl AsRef<VectorRef> for Vector {
  fn as_ref(&self) -> &VectorRef {
    self
  }
}

impl Deref for Vector {
  type Target = VectorRef;

  fn deref(&self) -> &Self::Target {
    VectorRef::new(&self.0)
  }
}

/// A slice of a vector.
#[repr(transparent)]
#[derive(PartialEq, Eq, PartialOrd, Ord, RefCast, Hash)]
pub struct VectorRef(pub(crate) [F64]);

impl VectorRef {
  pub fn new(values: &[F64]) -> &Self {
    // SAFETY: `&VectorRef` and `&[F64]` have the same layout.
    VectorRef::ref_cast(values)
  }

  pub fn norm_squared(&self) -> F64 {
    let sum: f64 = self.0.iter().map(|a| a.powi(2)).sum();
    F64::from(sum)
  }

  pub fn norm(&self) -> F64 {
    F64::from(self.norm_squared().sqrt())
  }

  pub fn l2_distance(&self, other: &VectorRef) -> F64 {
    let sum = self
      .0
      .iter()
      .zip(other.0.iter())
      .map(|(a, b)| (a.0 - b.0).powi(2))
      .sum::<f64>();
    F64::from(sum.sqrt())
  }

  pub fn cosine_distance(&self, other: &VectorRef) -> F64 {
    let dot_product = self.dot_product(other);
    let norm_self_squared = self.norm_squared();
    let norm_other_squared = other.norm_squared();
    F64::from(1.0) - dot_product / (norm_self_squared * norm_other_squared).sqrt()
  }

  pub fn dot_product(&self, other: &VectorRef) -> F64 {
    let sum = self
      .0
      .iter()
      .zip(other.0.iter())
      .map(|(a, b)| a.0 * b.0)
      .sum::<f64>();
    F64::from(sum)
  }

  pub fn to_vector(&self) -> Vector {
    Vector::new_from_ordered_f64(self.as_ref().to_vec())
  }
}

impl ToOwned for VectorRef {
  type Owned = Vector;

  fn to_owned(&self) -> Self::Owned {
    self.as_ref().into()
  }
}

impl AsRef<[F64]> for VectorRef {
  fn as_ref(&self) -> &[F64] {
    &self.0
  }
}

impl Deref for VectorRef {
  type Target = [F64];

  fn deref(&self) -> &Self::Target {
    &self.0
  }
}

impl std::fmt::Debug for VectorRef {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "{:?}", self.as_ref())
  }
}

impl std::fmt::Display for VectorRef {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "[")?;
    for (i, &v) in self.as_ref().iter().enumerate() {
      if i > 0 {
        write!(f, ",")?;
      }
      write!(f, "{}", v)?;
    }
    write!(f, "]")
  }
}

/// An error which can be returned when parsing a blob.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum ParseVectorError {
  #[error("invalid number: {0}")]
  Float(#[from] std::num::ParseFloatError),
  #[error("unexpected end of string")]
  UnexpectedEof,
  #[error("invalid character")]
  InvalidChar,
}

impl FromStr for Vector {
  type Err = ParseVectorError;

  fn from_str(s: &str) -> Result<Self, Self::Err> {
    let s = s.trim();
    let s = s.strip_prefix('[').ok_or(ParseVectorError::InvalidChar)?;
    let s = s.strip_suffix(']').ok_or(ParseVectorError::UnexpectedEof)?;
    let s = s.trim();
    if s.is_empty() {
      return Ok(Vector::new(vec![]));
    }
    let values = s
      .split(',')
      .map(|s| s.trim().parse::<F64>())
      .collect::<Result<Vec<_>, _>>()
      .map_err(ParseVectorError::Float)?;
    Ok(Vector::from(values))
  }
}
