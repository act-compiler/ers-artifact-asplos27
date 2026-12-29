use crate::domain as lut;
use crate::domain::to_bitvec;
use crate::domain::LutAnalysis;
use bitvec::{bitvec, order::Lsb0, vec::BitVec};
use egg::{Analysis, Applier, PatternAst, Subst, Var};
use std::collections::{HashMap, HashSet};

fn zip_vars_with_ids(vars: &[Var], subst: &Subst) -> HashMap<egg::Id, Var> {
  vars.iter().map(|v| (subst[*v], *v)).collect()
}

/// Boilerplate code for unioning in custom Appliers while still generating meaningful proofs
fn union_with_lut_pattern<A>(
  old_ast: &PatternAst<lut::LutLang>,
  program: u64,
  new_lut: &lut::LutLang,
  vars: &[Var],
  subst: &egg::Subst,
  rule_name: egg::Symbol,
  egraph: &mut egg::EGraph<lut::LutLang, A>,
) -> Vec<egg::Id>
where
  A: Analysis<lut::LutLang> + std::default::Default,
{
  match new_lut {
    lut::LutLang::Lut(l) => {
      let id_to_var = zip_vars_with_ids(vars, subst);
      let c = l.clone();
      let var_list = c[1..]
        .iter()
        .map(|id| id_to_var[id].to_string())
        .collect::<Vec<String>>();
      let new_ast: PatternAst<lut::LutLang> = format!("(LUT {} {})", program, var_list.join(" "))
        .parse()
        .unwrap();
      let (id, b) = egraph.union_instantiations(old_ast, &new_ast, subst, rule_name);
      if b {
        vec![id]
      } else {
        vec![]
      }
    }
    _ => panic!("Expected LUT in union_with_lut_pattern"),
  }
}

/// A rewrite applier for permuting input `pos` with input `pos - 1` from the msb.
/// This means that a `pos` of 1 refers to the input second from the left when printed to a string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermuteInput {
  /// Position of the input to permute
  pos: usize,
  program: Var,
  /// List of operands with msb first
  vars: Vec<Var>,
}

impl PermuteInput {
  /// Create a new [PermuteInput] applier given a transposition at `pos` in `operands`
  pub fn new(pos: usize, program: Var, vars: Vec<Var>) -> Self {
    Self { pos, program, vars }
  }
}

impl Applier<lut::LutLang, LutAnalysis> for PermuteInput {
  fn apply_one(
    &self,
    egraph: &mut egg::EGraph<lut::LutLang, LutAnalysis>,
    eclass: egg::Id,
    subst: &egg::Subst,
    searcher_ast: Option<&egg::PatternAst<lut::LutLang>>,
    rule_name: egg::Symbol,
  ) -> Vec<egg::Id> {
    let operands = self
      .vars
      .iter()
      .map(|v| subst[*v])
      .collect::<Vec<egg::Id>>();
    let program = egraph[subst[self.program]]
      .data
      .get_program()
      .expect("Expected program");

    assert!(self.pos > 0);

    if operands[self.pos] == operands[self.pos - 1] {
      return vec![];
    }

    let pos_from_lsb = (operands.len() - 1) - self.pos;
    let new_program = lut::swap_pos(&program, operands.len(), pos_from_lsb);
    let new_program_id = egraph.add(lut::LutLang::Program(new_program));

    assert!(self.pos < operands.len());

    let mut swaperands = operands.clone();
    swaperands.swap(self.pos, self.pos - 1);

    let mut c = Vec::from(&[new_program_id]);
    c.append(&mut swaperands);

    let new_node = lut::LutLang::Lut(c.into());

    match searcher_ast {
      Some(ast) => union_with_lut_pattern(
        ast,
        new_program,
        &new_node,
        &self.vars,
        subst,
        rule_name,
        egraph,
      ),
      None => {
        let new_lut = egraph.add(new_node);
        if egraph.union_trusted(eclass, new_lut, rule_name) {
          vec![new_lut]
        } else {
          vec![]
        }
      }
    }
  }
}

/// A rewrite applier for combining two inputs that are the same.
/// The redundant inputs *must* be in the rightmost position in the LUT when printed to a string.
/// This means the last two elements in `vars` must be the same
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CombineAlikeInputs {
  /// The program
  program: Var,
  /// The redundant inputs must be at the last two positions
  vars: Vec<Var>,
}

impl CombineAlikeInputs {
  /// Create an applier that combines duplicated inputs to a LUT.
  /// The last two elements in `vars` must be the same.
  pub fn new(program: Var, vars: Vec<Var>) -> Self {
    Self { program, vars }
  }
}

impl Applier<lut::LutLang, LutAnalysis> for CombineAlikeInputs {
  fn apply_one(
    &self,
    egraph: &mut egg::EGraph<lut::LutLang, LutAnalysis>,
    eclass: egg::Id,
    subst: &egg::Subst,
    searcher_ast: Option<&egg::PatternAst<lut::LutLang>>,
    rule_name: egg::Symbol,
  ) -> Vec<egg::Id> {
    let mut operands = self
      .vars
      .iter()
      .map(|v| subst[*v])
      .collect::<Vec<egg::Id>>();
    let olen = operands.len();
    assert!(operands[olen - 1] == operands[olen - 2]);
    let program = egraph[subst[self.program]]
      .data
      .get_program()
      .expect("Expected program");
    let k = operands.len();
    // Handle the mux case as a special case
    if k == 3 && program == 202 {
      return vec![];
    }
    let mut new_prog = bitvec!(usize, Lsb0; 0; 1 << (k-1));
    for i in 0..(1 << (k - 2)) {
      let eval_e = lut::eval_lut_bv(program, &lut::to_bitvec(i << 2, 1 << k).unwrap());
      new_prog.set((i << 1) as usize, eval_e);
      let eval_o = lut::eval_lut_bv(program, &lut::to_bitvec((i << 2) + 3, 1 << k).unwrap());
      new_prog.set((i << 1) as usize + 1, eval_o);
    }
    let new_prog = lut::from_bitvec(&new_prog);
    let new_prog_id = egraph.add(lut::LutLang::Program(new_prog));
    let mut c = Vec::from(&[new_prog_id]);
    operands.pop();
    c.append(&mut operands);
    let new_node = lut::LutLang::Lut(c.into());

    match searcher_ast {
      Some(ast) => union_with_lut_pattern(
        ast, new_prog, &new_node, &self.vars, subst, rule_name, egraph,
      ),
      None => {
        let new_lut = egraph.add(new_node);
        if egraph.union_trusted(eclass, new_lut, rule_name) {
          vec![new_lut]
        } else {
          vec![]
        }
      }
    }
  }
}

/// A rewrite applier for condensing Shannon expansions into a single LUT.
/// The matched eclass *must* be a 2:1 mux (i.e. `LUT 202`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShannonCondense {
  /// The sel input
  sel: Var,
  /// The program to use when sel=0
  p: Var,
  /// The program to use when sel=1
  q: Var,
  /// The inputs (must not have duplicates)
  vars: Vec<Var>,
}

impl ShannonCondense {
  /// Create a new applier for condensing Shannon expansions. This is a special case of [FuseCut].
  /// The matched node should take the form `(LUT 202 ?s (LUT ?p ?a ?b ... ) (LUT ?q ?a ?b ...))`
  pub fn new(sel: Var, p: Var, q: Var, vars: Vec<Var>) -> Self {
    Self { sel, p, q, vars }
  }
}

impl Applier<lut::LutLang, LutAnalysis> for ShannonCondense {
  fn apply_one(
    &self,
    egraph: &mut egg::EGraph<lut::LutLang, LutAnalysis>,
    eclass: egg::Id,
    subst: &egg::Subst,
    searcher_ast: Option<&egg::PatternAst<lut::LutLang>>,
    rule_name: egg::Symbol,
  ) -> Vec<egg::Id> {
    let mut operands = self
      .vars
      .iter()
      .map(|v| subst[*v])
      .collect::<Vec<egg::Id>>();
    let p = egraph[subst[self.p]]
      .data
      .get_program()
      .expect("Expected program");
    let q = egraph[subst[self.q]]
      .data
      .get_program()
      .expect("Expected program");
    if p == q {
      return vec![];
    }
    let k = operands.len();
    assert!(k <= 5);
    let new_prog = (p << (1 << k)) | q;
    let new_prog_id = egraph.add(lut::LutLang::Program(new_prog));
    let sel = subst[self.sel];
    let mut c = Vec::from(&[new_prog_id, sel]);
    c.append(&mut operands);
    assert!(c.len() == k + 2);
    let new_node = lut::LutLang::Lut(c.into());

    match searcher_ast {
      Some(ast) => {
        let mut vars = self.vars.clone();
        vars.push(self.sel);
        union_with_lut_pattern(ast, new_prog, &new_node, &vars, subst, rule_name, egraph)
      }
      None => {
        let new_lut = egraph.add(new_node);
        if egraph.union_trusted(eclass, new_lut, rule_name) {
          vec![new_lut]
        } else {
          vec![]
        }
      }
    }
  }
}

/// A pattern for compiling a k-sized cut of logic elements into a single LUT
/// This applier works even when inputs are not mutually-exclusive.
/// If the inputs are mutually exclusive and form a cut larger than 6, the applier returns nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuseCut {
  /// The root program
  root_p: Var,
  /// Direct inputs to the root
  root: Vec<Var>,
  /// Child program
  rhs_p: Var,
  /// Child inputs
  rhs: Vec<Var>,
}

impl FuseCut {
  /// Create a new applier for fusing two cut of logic elements into a single LUT.
  /// The union of `root` and `rhs` must be no larger than 6 total nodes.
  /// The matched node should take the form `(LUT ?root_p ?root ... (LUT ?rhs_p ?rhs ...))`
  pub fn new(root_p: Var, root: Vec<Var>, rhs_p: Var, rhs: Vec<Var>) -> Self {
    Self {
      root_p,
      root,
      rhs_p,
      rhs,
    }
  }

  /// Given the state of the cut set to the state `bv`, return the state of the inputs found in `inputs`.
  /// `pos_map` contains the offsets of the inputs in larger cut contained in `bv`. The offsets are relative to the msb.
  /// Finally, remember that `bv` is lsb first, whereas [egg::Id] arrays are msb first.
  fn get_input_vec(bv: &BitVec, pos_map: &HashMap<egg::Id, usize>, inputs: &[egg::Id]) -> BitVec {
    assert!(inputs.len() <= lut::LutLang::MAX_LUT_SIZE);
    assert!(inputs.len() <= bv.len());
    let mut new_bv = bitvec!(usize, Lsb0; 0; inputs.len());
    for (i, input) in inputs.iter().enumerate() {
      let pos = pos_map[input];
      new_bv.set(inputs.len() - 1 - i, *bv.get(bv.len() - 1 - pos).unwrap());
    }
    new_bv
  }

  /// Returns true if there are repeats in the operands
  fn has_repeats(operands: &[egg::Id]) -> bool {
    let vset: HashSet<egg::Id> = HashSet::from_iter(operands.iter().cloned());
    vset.len() < operands.len()
  }

  /// Returns of a map corresponding to the sorting of the [egg:Id] in `vset`
  fn get_sorted_map(vset: &HashSet<egg::Id>) -> HashMap<egg::Id, usize> {
    let mut s = Vec::from_iter(vset.iter().cloned());
    s.sort();
    let mut pos_map: HashMap<egg::Id, usize> = HashMap::default();
    for (i, v) in s.iter().enumerate() {
      pos_map.insert(*v, i);
    }
    pos_map
  }
}

impl Applier<lut::LutLang, LutAnalysis> for FuseCut {
  fn apply_one(
    &self,
    egraph: &mut egg::EGraph<lut::LutLang, LutAnalysis>,
    eclass: egg::Id,
    subst: &egg::Subst,
    searcher_ast: Option<&egg::PatternAst<lut::LutLang>>,
    rule_name: egg::Symbol,
  ) -> Vec<egg::Id> {
    let root_operands = self
      .root
      .iter()
      .map(|v| subst[*v])
      .collect::<Vec<egg::Id>>();
    let rhs_operands = self.rhs.iter().map(|v| subst[*v]).collect::<Vec<egg::Id>>();
    if FuseCut::has_repeats(&root_operands) || FuseCut::has_repeats(&rhs_operands) {
      return vec![];
    }
    let root_program = egraph[subst[self.root_p]]
      .data
      .get_program()
      .expect("Expected program");
    let rhs_program = egraph[subst[self.rhs_p]]
      .data
      .get_program()
      .expect("Expected program");

    let mut vset: HashSet<egg::Id> = HashSet::new();
    for v in root_operands.iter().chain(rhs_operands.iter()) {
      vset.insert(*v);
    }
    let nk = vset.len();
    // Let this be a soft error, because we might not know at match time that we don't have a feasible cut
    if nk > 6 {
      return vec![];
    }
    let pos_map = FuseCut::get_sorted_map(&vset);
    let mut new_prog = bitvec!(usize, Lsb0; 0; 1 << nk);
    // sweep inputs
    for i in 0..(1 << nk) {
      let bv = to_bitvec(i, nk).unwrap();
      let rhs_bv = FuseCut::get_input_vec(&bv, &pos_map, &rhs_operands);
      let rhs_eval = lut::eval_lut_bv(rhs_program, &rhs_bv);
      let mut root_bv = bitvec!(usize, Lsb0; 0; root_operands.len() + 1);
      root_bv.set(0, rhs_eval);
      let rbvl = root_bv.len();
      for (j, root_op) in root_operands.iter().enumerate() {
        let pos = pos_map[root_op];
        root_bv.set(rbvl - 1 - j, *bv.get(bv.len() - 1 - pos).unwrap());
      }
      new_prog.set(i as usize, lut::eval_lut_bv(root_program, &root_bv));
    }
    let new_prog = lut::from_bitvec(&new_prog);
    let mut c = vec![egraph.add(lut::LutLang::Program(new_prog)); nk + 1];
    for (&k, &v) in pos_map.iter() {
      c[v + 1] = k;
    }

    let new_node = lut::LutLang::Lut(c.clone().into());

    match searcher_ast {
      Some(ast) => {
        let all_vars: Vec<Var> = self
          .root
          .iter()
          .cloned()
          .chain(self.rhs.iter().cloned())
          .collect();
        union_with_lut_pattern(
          ast, new_prog, &new_node, &all_vars, subst, rule_name, egraph,
        )
      }
      None => {
        let new_lut = egraph.add(new_node);
        if egraph.union_trusted(eclass, new_lut, rule_name) {
          vec![new_lut]
        } else {
          vec![]
        }
      }
    }
  }
}

/// A module dedicated to dynamically finding decompositions of LUTs
#[cfg(feature = "dyn_decomp")]
pub mod decomp {

  use crate::domain as lut;
  use crate::domain as analysis;
  use crate::domain::{from_bitvec, to_bitvec, LutAnalysis, LutLang};
  use bitvec::prelude::*;
  use egg::{Analysis, Applier, Id, Var};

  #[derive(Debug, Clone, PartialEq, Eq)]
  /// A data type for folding LUTs
  enum AbstractNode {
    /// A LUT node with [u64] configuration
    Lut(u64, Vec<Id>),
    /// A constant true/false node
    Const(bool),
    /// An indirect node
    Node(Id),
  }

  impl AbstractNode {
    /// Returns the number of children of the node
    pub fn num_inputs(&self) -> usize {
      match self {
        AbstractNode::Lut(_, inputs) => inputs.len(),
        AbstractNode::Node(_) => 1,
        _ => 0,
      }
    }

    /// Put this [AbstractNode] into the `egraph`
    pub fn construct<A>(self, egraph: &mut egg::EGraph<LutLang, A>) -> Id
    where
      A: Analysis<LutLang>,
    {
      match self {
        AbstractNode::Lut(program, mut inputs) => {
          let pid = egraph.add(LutLang::Program(program));
          let mut c = vec![pid];
          c.append(&mut inputs);
          egraph.add(LutLang::Lut(c.into()))
        }
        AbstractNode::Const(b) => egraph.add(LutLang::Const(b)),
        AbstractNode::Node(id) => id,
      }
    }

    /// Given a program `p` and a set of inputs `inputs`, this function returns a simplification of the LUT
    fn fold_lut(self) -> Self {
      if let Self::Lut(program, inputs) = self {
        let k = inputs.len();

        if k <= 1 {
          match program & 3 {
            0 => return Self::Const(false),
            3 => return Self::Const(true),
            2 => return Self::Node(inputs[0]),
            1 => return Self::Lut(1, inputs),
            _ => unreachable!(),
          }
        }

        // Evaluate invariant inputs
        for pos in 0..k {
          let pbv = to_bitvec(program, 1 << k).unwrap();
          let mut nbv: BitVec<usize, Lsb0> = BitVec::with_capacity(1 << (k - 1));
          for i in 0..(1 << (k - 1)) {
            let mut index_lo = to_bitvec(i, k - 1).unwrap();
            let mut index_hi = index_lo.clone();
            index_lo.insert(k - pos - 1, false);
            index_hi.insert(k - pos - 1, true);
            let index_lo = from_bitvec(&index_lo) as usize;
            let index_hi = from_bitvec(&index_hi) as usize;
            if pbv[index_lo] != pbv[index_hi] {
              break;
            }
            nbv.push(pbv[index_lo]);
          }
          if nbv.len() == 1 << (k - 1) {
            let np = from_bitvec(&nbv);
            let mut c = inputs;
            c.remove(pos);
            return Self::Lut(np, c);
          } else {
            continue;
          }
        }
        Self::Lut(program, inputs)
      } else {
        self
      }
    }
  }

  /// Given a program `p` and a set of inputs `inputs`, this function returns a simplification of the LUT
  fn fold_lut_greedily(program: u64, inputs: Vec<Id>) -> AbstractNode {
    let init = AbstractNode::Lut(program, inputs);
    let mut current = init;
    loop {
      let next = current.clone().fold_lut();
      if next == current {
        break;
      }
      current = next;
    }
    current
  }
  /// A rewrite applier for expanding a LUT along its two cofactors in the most-significant operand.
  #[derive(Debug, Clone, PartialEq, Eq)]
  pub struct ShannonExpand {
    /// The program
    program: Var,
    /// The redundant inputs must be at the last two positions
    vars: Vec<Var>,
    /// Can decompose in any variable order (expensive)
    any_order: bool,
  }

  impl ShannonExpand {
    /// Create an applier that combines duplicated inputs to a LUT.
    /// The last two elements in `vars` must be the same.
    pub fn new(program: Var, vars: Vec<Var>, any_order: bool) -> Self {
      Self {
        program,
        vars,
        any_order,
      }
    }

    fn cuts_overlap(
      egraph: &mut egg::EGraph<lut::LutLang, analysis::LutAnalysis>,
      children: &[egg::Id],
    ) -> bool {
      for (i, a) in children.iter().enumerate() {
        let ac = egraph[*a].data.get_cut();
        // Don't want inverters to be elaborated on
        if ac.len() == 1 && !egraph[*a].data.is_an_input() {
          return true;
        }
        for b in children.iter().skip(i + 1) {
          if a == b {
            return true;
          }
          let bc = egraph[*b].data.get_cut();
          if ac.intersection(bc).count() > 0 {
            return true;
          }
        }
      }
      false
    }
  }

  impl Applier<LutLang, LutAnalysis> for ShannonExpand {
    fn apply_one(
      &self,
      egraph: &mut egg::EGraph<LutLang, LutAnalysis>,
      eclass: egg::Id,
      subst: &egg::Subst,
      searcher_ast: Option<&egg::PatternAst<LutLang>>,
      rule_name: egg::Symbol,
    ) -> Vec<egg::Id> {
      let operands = self
        .vars
        .iter()
        .map(|v| subst[*v])
        .collect::<Vec<egg::Id>>();
      let program = egraph[subst[self.program]]
        .data
        .get_program()
        .expect("Expected program");
      let k = operands.len();
      // Only going to decompose in three variables or more
      if k <= 2 || program == 0 || program.count_ones() == (1 << k) {
        return vec![];
      }
      if k == 3 && program == 202 {
        return vec![];
      }
      // Can only decompose in one variable order or else the e-graph will explode
      if self.any_order {
        if !operands[1..].windows(2).all(|w| w[0] <= w[1]) {
          return vec![];
        }
      } else if !operands.windows(2).all(|w| w[0] <= w[1]) {
        return vec![];
      }

      // No overlapping cuts of children
      if operands.contains(&eclass) {
        return vec![];
      }
      if Self::cuts_overlap(egraph, &operands) {
        return vec![];
      }

      let (c1, c0) = lut::cofactors_in_msb(&program, k);
      let c1 = fold_lut_greedily(c1, operands[1..].to_vec());
      let c0 = fold_lut_greedily(c0, operands[1..].to_vec());

      // Don't want to decompose when one of the cofactors is constant
      // TODO: Pre-fold this into a different form
      if c0.num_inputs() == 0 || c1.num_inputs() == 0 {
        return vec![];
      }

      if searcher_ast.is_some() {
        todo!("Implement pattern update for ShannonExpand");
      }

      let c1_id = c1.construct(egraph);
      let c0_id = c0.construct(egraph);
      let mux_p = egraph.add(lut::LutLang::Program(202));
      let new_node = lut::LutLang::Lut(vec![mux_p, operands[0], c1_id, c0_id].into());
      let new_lut = egraph.add(new_node);
      if egraph.union_trusted(eclass, new_lut, rule_name) {
        vec![new_lut]
      } else {
        vec![]
      }
    }
  }
}
