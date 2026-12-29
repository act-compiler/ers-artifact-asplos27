// Grows random Math terms, every path to a leaf as long as the others.

use egg::{FromOp, Id, RecExpr};
use math_domain::domain::Math;
use rand::rngs::StdRng;
use rand::Rng;

/// Operators and their arity
const OPERATORS: [(&str, usize); 11] = [
  ("*", 2),
  ("+", 2),
  ("-", 2),
  ("/", 2),
  ("cos", 1),
  ("d", 2),
  ("i", 2),
  ("ln", 1),
  ("pow", 2),
  ("sin", 1),
  ("sqrt", 1),
];

/// Nested arithmetic can fold to NaN, which panics.
const ARITHMETIC: [&str; 4] = ["+", "-", "*", "/"];
const MAX_ARITHMETIC_NESTING: usize = 9;

pub fn grow(depth: usize, leaves: &[String], rng: &mut StdRng) -> RecExpr<Math> {
  let mut term = RecExpr::default();
  add_subterm(&mut term, depth, 0, false, leaves, rng);
  term
}

fn add_subterm(
  term: &mut RecExpr<Math>,
  depth: usize,
  nesting: usize,
  is_divisor: bool,
  leaves: &[String],
  rng: &mut StdRng,
) -> Id {
  if depth == 1 {
    let leaves: Vec<&String> = leaves
      .iter()
      .filter(|leaf| !(is_divisor && *leaf == "0"))
      .collect();
    let leaf = leaves[rng.random_range(0..leaves.len())];
    return term.add(Math::from_op(leaf, vec![]).expect("a Math leaf"));
  }

  let operators: Vec<(&str, usize)> = OPERATORS
    .into_iter()
    .filter(|(op, _)| nesting < MAX_ARITHMETIC_NESTING || !ARITHMETIC.contains(op))
    .collect();
  let (op, arity) = operators[rng.random_range(0.0..operators.len() as f64) as usize];
  let nesting = if ARITHMETIC.contains(&op) {
    nesting + 1
  } else {
    0
  };
  let children = (0..arity)
    .map(|i| {
      let is_divisor = op == "/" && i == 1;
      add_subterm(term, depth - 1, nesting, is_divisor, leaves, rng)
    })
    .collect();
  term.add(Math::from_op(op, children).expect("a Math operator"))
}
