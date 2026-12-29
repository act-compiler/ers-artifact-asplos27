use std::fmt;
use std::str::FromStr;

use egg::{define_language, Id, Language};
use log::{debug, info};

use super::utils::EGraph;

pub type Vec3 = (Num, Num, Num);

#[derive(PartialEq, Eq, Hash, Debug, Clone, PartialOrd, Ord)]
pub struct ListVar(pub &'static str);
impl FromStr for ListVar {
  type Err = ();
  fn from_str(s: &str) -> Result<Self, Self::Err> {
    match s {
      "i" => Ok(ListVar("i")),
      "j" => Ok(ListVar("j")),
      "k" => Ok(ListVar("k")),
      _ => Err(()),
    }
  }
}
impl fmt::Display for ListVar {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{}", self.0)
  }
}

#[derive(PartialEq, Eq, Hash, Debug, Clone, PartialOrd, Ord)]
pub struct BlackBox(String);
impl FromStr for BlackBox {
  type Err = ();
  fn from_str(s: &str) -> Result<Self, Self::Err> {
    debug!("Parsing black box: {}", s);
    Ok(BlackBox(s.to_owned()))
  }
}
impl fmt::Display for BlackBox {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let s = self.0.replace("\\\"", "\"");
    write!(f, "{}", s)
  }
}

define_language! {
    pub enum Cad {
        "Cube" = Cube([Id; 2]),
        "Sphere" = Sphere([Id; 2]),
        "Cylinder" = Cylinder([Id; 3]),
        "Empty" = Empty,
        "Hull" = Hull([Id; 1]),
        "Nil" = Nil,
        Num(Num),
        Bool(bool),

        // TODO: mapI could be a smallvec
        "MapI" = MapI(Vec<Id>),
        ListVar(ListVar),
        "Repeat" = Repeat([Id; 2]),

        "Trans" = Trans,
        "TransPolar" = TransPolar,
        "Scale" = Scale,
        "Rotate" = Rotate,

        "Union" = Union,
        "Diff" = Diff,
        "Inter" = Inter,

        "Map2" = Map2([Id; 3]),
        "Fold" = Fold([Id; 2]),
        "Affine" = Affine([Id; 3]),
        "Binop" = Binop([Id; 3]),

        "Vec3" = Vec3([Id; 3]),

        "Cons" = Cons([Id; 2]),
        "Concat" = Concat([Id; 1]),
        "List" = List(Vec<Id>),

        "Sort" = Sort([Id; 2]),
        "Unsort" = Unsort([Id; 2]),
        "Part" = Part([Id; 2]),
        "Unpart" = Unpart([Id; 2]),
        "Unpolar" = Unpolar([Id; 3]),

        Permutation(Permutation),
        Partitioning(Partitioning),

        "+" = Add([Id; 2]),
        "-" = Sub([Id; 2]),
        "*" = Mul([Id; 2]),
        "/" = Div([Id; 2]),
        BlackBox(BlackBox, Vec<Id>),
    }
}

#[derive(PartialOrd, Ord, PartialEq, Eq, Hash, Default, Clone, Copy)]
pub struct Num(ordered_float::NotNan<f64>);

const ABS_EPSILON: &f64 = &0.0001;
const REL_EPSILON: &f64 = &0.0001;

// const ROUND_RELATIVE: f64 = 0.01;

pub fn num(n: impl Into<Num>) -> Num {
  n.into()
}

impl Num {
  pub fn to_f64(self) -> f64 {
    self.0.into_inner()
  }

  pub fn is_close(self, other: impl Clone + Into<Num>) -> bool {
    let a = self.to_f64();
    let b = other.into().to_f64();

    let diff = (a - b).abs();
    if diff <= *ABS_EPSILON {
      return true;
    }

    let max = a.abs().max(b.abs());
    diff <= max * *REL_EPSILON
  }
}

// conversions

impl From<f64> for Num {
  fn from(f: f64) -> Num {
    Num(f.into())
  }
}

impl From<usize> for Num {
  fn from(u: usize) -> Num {
    let f = u as f64;
    f.into()
  }
}

impl From<i32> for Num {
  fn from(i: i32) -> Num {
    let f = i as f64;
    f.into()
  }
}

// core traits

impl FromStr for Num {
  type Err = ordered_float::ParseNotNanError<std::num::ParseFloatError>;
  fn from_str(s: &str) -> Result<Self, Self::Err> {
    let f: ordered_float::NotNan<f64> = s.parse()?;
    Ok(f.into_inner().into())
  }
}

impl fmt::Display for Num {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let float = self.to_f64();
    write!(f, "{}", float)
  }
}

impl fmt::Debug for Num {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "Num({})", self.to_f64())
  }
}

pub fn unify_close_nums(egraph: &mut EGraph) {
  let mut nums = vec![];
  for eclass in egraph.classes() {
    for node in &eclass.nodes {
      if let Cad::Num(num) = node {
        assert_eq!(node.children().len(), 0);
        nums.push((*num, eclass.id));
      }
    }
  }

  let mut n_unified = 0;
  for (_n, e) in &mut nums {
    *e = egraph.find(*e);
  }

  nums.sort();
  for win in nums.windows(2) {
    let (num0, e0) = win[0];
    let (num1, e1) = win[1];
    if e0 != e1 && num0.is_close(num1) {
      egraph.union(e0, e1);
      n_unified += 1;
    }
  }

  info!("Unified {} nums", n_unified);
}

#[derive(PartialEq, Eq, Hash, Debug, Clone, PartialOrd, Ord)]
pub struct Permutation {
  pub order: Vec<usize>,
}

impl FromStr for Permutation {
  type Err = ();
  fn from_str(_: &str) -> Result<Self, Self::Err> {
    Err(())
  }
}

impl fmt::Display for Permutation {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{:?}", self.order)
  }
}

impl Permutation {
  pub fn len(&self) -> usize {
    self.order.len()
  }

  pub fn is_ordered(&self) -> bool {
    self.order.iter().enumerate().all(|(a, b)| a == *b)
  }

  pub fn invert(&self) -> Permutation {
    Permutation::sort(&self.order)
  }

  pub fn from_vec(order: Vec<usize>) -> Permutation {
    Permutation { order }
  }

  pub fn sort<T: Ord>(list: &[T]) -> Permutation {
    let mut order: Vec<usize> = (0..list.len()).collect();
    order.sort_by_key(|&i| &list[i]);
    Permutation { order }
  }

  pub fn apply<T: Ord + Clone>(&self, list: &[T]) -> Vec<T> {
    assert_eq!(self.len(), list.len());
    self.order.iter().map(|&i| list[i].clone()).collect()
  }
}

#[derive(PartialEq, Eq, Hash, Debug, Clone, PartialOrd, Ord)]
pub struct Partitioning {
  pub lengths: Vec<usize>,
}

impl fmt::Display for Partitioning {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{:?}", self.lengths)
  }
}

impl FromStr for Partitioning {
  type Err = ();
  fn from_str(_: &str) -> Result<Self, Self::Err> {
    Err(())
  }
}

impl Partitioning {
  pub fn total_len(&self) -> usize {
    for len in &self.lengths {
      assert_ne!(*len, 0);
    }
    self.lengths.iter().sum()
  }

  pub fn from_vec(lengths: Vec<usize>) -> Partitioning {
    Partitioning { lengths }
  }

  pub fn apply<T: Clone>(&self, list: &[T]) -> Vec<Vec<T>> {
    assert_eq!(self.total_len(), list.len());
    let mut i = 0;
    self
      .lengths
      .iter()
      .map(|&len| {
        let start = i;
        i += len;
        list[start..i].to_vec()
      })
      .collect()
  }
}
