// Upstream BoolE's reported metric: the full adders its extraction recovers.
// Mirrors upstream main.rs: pair xor3/maj into fa nodes, serialize with fa-only
// costs, drop redundant nodes, then run the fa-aware greedy DAG extractor,
// check the selection, and count fa classes reachable from the roots.

use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

use egg::{Id, Language};

use super::language::SimpleLanguage;
use super::utils::EGraph;

/// Full adders the extraction recovers from `roots`.
pub fn recovered_full_adders(egraph: &EGraph, roots: &[Id]) -> usize {
  let mut egraph = egraph.clone();
  insert_full_adders(&mut egraph);
  let graph = FlatGraph::build(&egraph, roots);
  let choices = Extraction::new(&graph).run();
  check(&graph, &choices);
  dag_fa_count(&graph, &choices) as usize
}

/// Pairs each `xor3` with a `maj` over the same inputs into one `fa`, projected back by
/// `fst`/`snd`. No rule builds these; upstream adds them after saturation.
fn insert_full_adders(egraph: &mut EGraph) {
  let mut xor3 = Vec::new();
  // maj classes bucketed by children, each bucket in class-major node order.
  let mut maj: HashMap<Vec<Id>, Vec<Id>> = HashMap::new();
  for class in egraph.classes() {
    for node in &class.nodes {
      match node {
        SimpleLanguage::XOR3(children) => xor3.push((class.id, children.clone())),
        SimpleLanguage::MAJ(children) => maj.entry(children.clone()).or_default().push(class.id),
        _ => {}
      }
    }
  }

  // Same pair sequence as matching every xor3 against every maj.
  for (xor3_id, children) in &xor3 {
    if let Some(bucket) = maj.get(children) {
      for maj_id in bucket {
        let fa = egraph.add(SimpleLanguage::FA(children.clone()));
        let fst = egraph.add(SimpleLanguage::FST(vec![fa]));
        let snd = egraph.add(SimpleLanguage::SND(vec![fa]));
        egraph.union(*xor3_id, fst);
        egraph.union(*maj_id, snd);
      }
    }
  }
  egraph.rebuild();
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
  Fa,
  Fst,
  Snd,
  Plain,
}

/// One serialized e-node: op kind, fa-only cost, its class, child classes
/// (raw, plus the sorted-unique form the extractor consumes).
struct FlatNode {
  kind: Kind,
  cost: i32,
  class: usize,
  children: Vec<usize>,
  uniq: Vec<usize>,
}

/// The serialized e-graph the extractor runs on, classes indexed densely.
struct FlatGraph {
  nodes: Vec<FlatNode>,
  /// Kept node indices per class, after redundancy removal.
  class_nodes: Vec<Vec<usize>>,
  is_fa_class: Vec<bool>,
  roots: Vec<usize>,
}

impl FlatGraph {
  fn build(egraph: &EGraph, roots: &[Id]) -> FlatGraph {
    // Dense class indices in egraph.classes() order.
    let mut class_idx: HashMap<Id, usize> = HashMap::new();
    for class in egraph.classes() {
      let next = class_idx.len();
      class_idx.insert(class.id, next);
    }
    let n_classes = class_idx.len();

    // Flatten nodes class-major, children resolved to classes.
    let mut nodes: Vec<FlatNode> = Vec::new();
    let mut spans: Vec<(usize, usize)> = vec![(0, 0); n_classes];
    for class in egraph.classes() {
      let cid = class_idx[&class.id];
      let start = nodes.len();
      for node in &class.nodes {
        let (kind, cost) = match node {
          SimpleLanguage::FA(_) => (Kind::Fa, 1),
          SimpleLanguage::FST(_) => (Kind::Fst, 0),
          SimpleLanguage::SND(_) => (Kind::Snd, 0),
          _ => (Kind::Plain, 0),
        };
        let children: Vec<usize> = node
          .children()
          .iter()
          .map(|&c| class_idx[&egraph.find(c)])
          .collect();
        let mut uniq = children.clone();
        uniq.sort_unstable();
        uniq.dedup();
        nodes.push(FlatNode {
          kind,
          cost,
          class: cid,
          children,
          uniq,
        });
      }
      spans[cid] = (start, nodes.len());
    }

    // Redundancy removal, keyed by the sorted child-class multiset:
    // duplicate fa nodes drop globally, duplicate keys drop within a class.
    let mut keep = vec![true; nodes.len()];
    let mut fa_seen: HashSet<Vec<usize>> = HashSet::new();
    // Classes whose head fa node dropped; projections referencing them follow.
    let mut removed_fa_head: HashSet<usize> = HashSet::new();
    let mut class_keys: HashSet<(usize, Vec<usize>)> = HashSet::new();
    for (cid, &(start, end)) in spans.iter().enumerate() {
      for i in start..end {
        let mut key = nodes[i].children.clone();
        key.sort_unstable();
        if nodes[i].kind == Kind::Fa && !fa_seen.insert(key.clone()) {
          keep[i] = false;
          if i == start {
            removed_fa_head.insert(cid);
          }
          continue;
        }
        if !class_keys.insert((cid, key)) {
          keep[i] = false;
        }
      }
    }
    for (i, node) in nodes.iter().enumerate() {
      if keep[i]
        && matches!(node.kind, Kind::Fst | Kind::Snd)
        && node.children.iter().any(|c| removed_fa_head.contains(c))
      {
        keep[i] = false;
      }
    }

    let mut class_nodes: Vec<Vec<usize>> = vec![Vec::new(); n_classes];
    let mut is_fa_class = vec![false; n_classes];
    for (cid, &(start, end)) in spans.iter().enumerate() {
      let mut non_fa = false;
      for i in start..end {
        if keep[i] {
          class_nodes[cid].push(i);
          if nodes[i].kind == Kind::Fa {
            is_fa_class[cid] = true;
          } else {
            non_fa = true;
          }
        }
      }
      // Class costs key on fa membership alone, so a mixed class would misprice.
      assert!(
        !(is_fa_class[cid] && non_fa),
        "boole extraction: class {cid} mixes fa and non-fa nodes"
      );
    }

    let roots = roots.iter().map(|&r| class_idx[&egraph.find(r)]).collect();
    FlatGraph {
      nodes,
      class_nodes,
      is_fa_class,
      roots,
    }
  }
}

/// Upstream's unset/junk marker (extraction-gym's negated i16 INFINITY).
const NEG_INF: i32 = -32767;

/// Upstream's queue batch width.
const BATCH: usize = 512;

/// Node pops one drain may spend, per serialized node.
const POPS_PER_NODE: usize = 256;

/// Seeds the stand-in for upstream's per-round `thread_rng` class shuffle.
const SHUFFLE_SEED: u64 = 0;

/// splitmix64, which unlike xorshift has no fixed point at a zero state.
fn next_rand(state: &mut u64) -> u64 {
  *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
  let mut z = *state;
  z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
  z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
  z ^ (z >> 31)
}

/// Fisher-Yates shuffle driven by `next_rand`.
fn shuffle(v: &mut [usize], state: &mut u64) {
  for i in (1..v.len()).rev() {
    let j = (next_rand(state) % (i as u64 + 1)) as usize;
    v.swap(i, j);
  }
}

/// Per class: (current selection, best non-projection fallback).
type CostPair = (Rc<CostSet>, Rc<CostSet>);

/// Dense class bitset with cached size; set semantics only, counts derived.
#[derive(Clone)]
struct ClassSet {
  words: Vec<u64>,
  len: u32,
}

impl ClassSet {
  fn empty(n_words: usize) -> ClassSet {
    ClassSet {
      words: vec![0; n_words],
      len: 0,
    }
  }

  fn contains(&self, c: usize) -> bool {
    self.words[c >> 6] >> (c & 63) & 1 == 1
  }

  fn insert(&mut self, c: usize) {
    let word = &mut self.words[c >> 6];
    let bit = 1u64 << (c & 63);
    if *word & bit == 0 {
      *word |= bit;
      self.len += 1;
    }
  }

  fn remove(&mut self, c: usize) {
    let word = &mut self.words[c >> 6];
    let bit = 1u64 << (c & 63);
    if *word & bit != 0 {
      *word &= !bit;
      self.len -= 1;
    }
  }

  /// In-place union; `len` goes stale until `recount`.
  fn union_with(&mut self, other: &ClassSet) {
    for (a, b) in self.words.iter_mut().zip(&other.words) {
      *a |= *b;
    }
  }

  /// Refresh `len` and return the fa-class count in one pass.
  fn recount(&mut self, fa_mask: &[u64]) -> i32 {
    let mut len = 0;
    let mut fa = 0;
    for (w, m) in self.words.iter().zip(fa_mask) {
      len += w.count_ones();
      fa += (w & m).count_ones();
    }
    self.len = len;
    fa as i32
  }

  fn fa_count(&self, fa_mask: &[u64]) -> i32 {
    self
      .words
      .iter()
      .zip(fa_mask)
      .map(|(w, m)| (w & m).count_ones())
      .sum::<u32>() as i32
  }

  /// fa-class count of the union with `other`, without materializing it.
  fn fa_count_union(&self, other: &ClassSet, fa_mask: &[u64]) -> i32 {
    self
      .words
      .iter()
      .zip(&other.words)
      .zip(fa_mask)
      .map(|((a, b), m)| ((a | b) & m).count_ones())
      .sum::<u32>() as i32
  }
}

/// One candidate selection for a class: sub-DAG classes, fa count
/// (`NEG_INF` when unset or cyclic), and the chosen node. A class costs 1
/// exactly when it holds `fa` nodes, so the class set alone encodes cost.
struct CostSet {
  classes: ClassSet,
  total: i32,
  choice: Option<usize>,
}

/// Single-threaded fa-aware greedy DAG extractor: worklist-driven,
/// 512-node batches, cost sets, per-round class shuffle, fst/snd coupling.
/// Four approximations: no thread pool, fixed shuffle seed, batch adoption
/// in insertion order rather than hash order, and placeholder cost sets
/// written after a batch's candidates rather than during them.
struct Extraction<'a> {
  g: &'a FlatGraph,
  parents: Vec<Vec<usize>>,
  /// fst node -> its snd twin over the same fa, and the reverse.
  fst_partner: HashMap<usize, usize>,
  snd_partner: HashMap<usize, usize>,
  is_fst_class: Vec<bool>,
  is_snd_class: Vec<bool>,
  costs: Vec<Option<CostPair>>,
  queue: VecDeque<usize>,
  queued: Vec<bool>,
  default_set: Rc<CostSet>,
  /// `fa` classes as a bit mask; word count of every `ClassSet`.
  fa_mask: Vec<u64>,
  n_words: usize,
}

impl<'a> Extraction<'a> {
  fn new(g: &'a FlatGraph) -> Extraction<'a> {
    let n_classes = g.class_nodes.len();
    let mut parents: Vec<Vec<usize>> = vec![Vec::new(); n_classes];
    let mut fst_of_fa: HashMap<usize, usize> = HashMap::new();
    let mut snd_of_fa: HashMap<usize, usize> = HashMap::new();
    let mut is_fst_class = vec![false; n_classes];
    let mut is_snd_class = vec![false; n_classes];
    for class in &g.class_nodes {
      for &nid in class {
        let node = &g.nodes[nid];
        for &c in &node.children {
          parents[c].push(nid);
        }
        match node.kind {
          Kind::Fst => {
            fst_of_fa.insert(node.children[0], nid);
            is_fst_class[node.class] = true;
          }
          Kind::Snd => {
            snd_of_fa.insert(node.children[0], nid);
            is_snd_class[node.class] = true;
          }
          _ => {}
        }
      }
    }
    let mut fst_partner = HashMap::new();
    let mut snd_partner = HashMap::new();
    for (fa, &fst) in &fst_of_fa {
      if let Some(&snd) = snd_of_fa.get(fa) {
        fst_partner.insert(fst, snd);
        snd_partner.insert(snd, fst);
      }
    }
    let n_words = n_classes.div_ceil(64);
    let mut fa_mask = vec![0u64; n_words];
    for (c, &is_fa) in g.is_fa_class.iter().enumerate() {
      if is_fa {
        fa_mask[c >> 6] |= 1 << (c & 63);
      }
    }
    Extraction {
      g,
      parents,
      fst_partner,
      snd_partner,
      is_fst_class,
      is_snd_class,
      costs: (0..n_classes).map(|_| None).collect(),
      queue: VecDeque::new(),
      queued: vec![false; g.nodes.len()],
      default_set: Rc::new(CostSet {
        classes: ClassSet::empty(n_words),
        total: NEG_INF,
        choice: None,
      }),
      fa_mask,
      n_words,
    }
  }

  /// One leaf-seeded pass, then three full reseeds, each drained to fixpoint.
  /// Upstream shuffles the class seeding order per round; a fixed-seed PRNG
  /// stands in for its thread_rng so the result is deterministic.
  fn run(mut self) -> Vec<Option<Rc<CostSet>>> {
    let g = self.g;
    let mut order: Vec<usize> = (0..g.class_nodes.len()).collect();
    let mut rng: u64 = SHUFFLE_SEED;
    // Size-derived drain bound: coupled projections can ping-pong forever.
    let budget = POPS_PER_NODE * g.nodes.len();
    for round in 0..4 {
      shuffle(&mut order, &mut rng);
      for &cid in &order {
        for &nid in &g.class_nodes[cid] {
          if round > 0 || g.nodes[nid].children.is_empty() {
            self.enqueue(nid);
          }
        }
      }
      let mut pops = 0;
      while !self.queue.is_empty() {
        pops += self.process_batch();
        assert!(
          pops <= budget,
          "boole extraction: drain exceeded {budget} pops ({POPS_PER_NODE} per node)"
        );
      }
    }
    self.costs.into_iter().map(|e| e.map(|p| p.0)).collect()
  }

  /// Candidates for up to 512 popped nodes, computed against the
  /// batch-start state, then merged best-per-class and adopted. Placeholder
  /// entries land after those candidates, so they gate only later batches.
  /// Returns the nodes popped.
  fn process_batch(&mut self) -> usize {
    let mut batch = Vec::with_capacity(BATCH);
    for _ in 0..BATCH {
      match self.pop() {
        Some(nid) => batch.push(nid),
        None => break,
      }
    }
    let popped = batch.len();
    let mut need_default: Vec<usize> = Vec::new();
    let mut grouped: Vec<(usize, Rc<CostSet>)> = Vec::new();
    let mut grouped_idx: HashMap<usize, usize> = HashMap::new();
    for nid in batch {
      if let Some(cost_set) = self.candidate(nid, &mut need_default) {
        let class_id = self.g.nodes[nid].class;
        match grouped_idx.get(&class_id) {
          Some(&slot) => {
            if cost_set.total > grouped[slot].1.total {
              grouped[slot].1 = cost_set;
            }
          }
          None => {
            grouped_idx.insert(class_id, grouped.len());
            grouped.push((class_id, cost_set));
          }
        }
      }
    }
    for class_id in need_default {
      if self.costs[class_id].is_none() {
        self.costs[class_id] = Some((self.default_set.clone(), self.default_set.clone()));
      }
    }
    for (class_id, cost_set) in grouped {
      let nid = cost_set.choice.expect("candidate has a choice");
      self.apply(class_id, nid, cost_set);
    }
    popped
  }

  fn enqueue(&mut self, nid: usize) {
    if !self.queued[nid] {
      self.queued[nid] = true;
      self.queue.push_back(nid);
    }
  }

  fn pop(&mut self) -> Option<usize> {
    let nid = self.queue.pop_front()?;
    self.queued[nid] = false;
    Some(nid)
  }

  fn enqueue_parents(&mut self, class: usize) {
    for i in 0..self.parents[class].len() {
      let nid = self.parents[class][i];
      if !self.queued[nid] {
        self.queued[nid] = true;
        self.queue.push_back(nid);
      }
    }
  }

  fn primary(&self, class: usize) -> &Rc<CostSet> {
    &self.costs[class].as_ref().expect("class costed").0
  }

  fn backup(&self, class: usize) -> Rc<CostSet> {
    self.costs[class].as_ref().expect("class costed").1.clone()
  }

  fn choice_kind(&self, set: &CostSet) -> Option<Kind> {
    set.choice.map(|n| self.g.nodes[n].kind)
  }

  /// One node's candidate: children must be costed first, and it must beat
  /// the class's batch-start total. Records classes still lacking an entry.
  fn candidate(&mut self, nid: usize, need_default: &mut Vec<usize>) -> Option<Rc<CostSet>> {
    let g = self.g;
    let node = &g.nodes[nid];
    if !node.children.iter().all(|&c| self.costs[c].is_some()) {
      return None;
    }
    let class_id = node.class;
    let prev0_total = match &self.costs[class_id] {
      Some(pair) => pair.0.total,
      None => {
        need_default.push(class_id);
        NEG_INF
      }
    };
    let cost_set = self.calculate_cost_set(nid, prev0_total);
    if cost_set.total <= prev0_total {
      return None;
    }
    Some(Rc::new(cost_set))
  }

  /// The sub-DAG a node's selection reaches: union of the children's current
  /// sets plus the node's own class; cyclic sets are junk (`NEG_INF`).
  fn calculate_cost_set(&self, nid: usize, best_cost: i32) -> CostSet {
    let node = &self.g.nodes[nid];
    let cid = node.class;
    if node.children.is_empty() {
      let mut classes = ClassSet::empty(self.n_words);
      classes.insert(cid);
      return CostSet {
        classes,
        total: node.cost,
        choice: Some(nid),
      };
    }
    let uniq = &node.uniq;
    let first_total = self.primary(uniq[0]).total;
    // Shortcuts: direct self-cycle, or a single-child node that cannot win.
    if uniq.contains(&cid) || (uniq.len() == 1 && node.cost + first_total < best_cost) {
      return CostSet {
        classes: ClassSet::empty(self.n_words),
        total: NEG_INF,
        choice: Some(nid),
      };
    }
    let biggest = *uniq
      .iter()
      .max_by_key(|&&c| self.primary(c).classes.len)
      .unwrap();
    let mut classes = self.primary(biggest).classes.clone();
    for &c in uniq {
      if c != biggest {
        classes.union_with(&self.primary(c).classes);
      }
    }
    let cyclic = classes.contains(cid);
    classes.insert(cid);
    let fa = classes.recount(&self.fa_mask);
    let total = if cyclic { NEG_INF } else { fa };
    CostSet {
      classes,
      total,
      choice: Some(nid),
    }
  }

  /// fa count of `set1` unioned with `cid2`'s current (primary) or fallback set.
  fn combined_total(&self, set1: &CostSet, cid2: usize, primary: bool) -> i32 {
    match &self.costs[cid2] {
      Some(pair) => {
        let other = if primary { &pair.0 } else { &pair.1 };
        set1.classes.fa_count_union(&other.classes, &self.fa_mask)
      }
      // cid2 has no placeholder yet: union with the empty default set.
      None => set1.classes.fa_count(&self.fa_mask),
    }
  }

  /// The paired projection's mirror of a winning set: same sub-DAG, viewed
  /// from the twin's class.
  fn partner_set(
    &self,
    cost_set: &CostSet,
    class_id: usize,
    cid2: usize,
    twin: usize,
  ) -> Rc<CostSet> {
    let mut classes = cost_set.classes.clone();
    classes.insert(cid2);
    classes.remove(class_id);
    Rc::new(CostSet {
      classes,
      total: cost_set.total,
      choice: Some(twin),
    })
  }

  fn twin(&self, proj: Kind, nid: usize) -> usize {
    let map = if proj == Kind::Snd {
      &self.snd_partner
    } else {
      &self.fst_partner
    };
    *map.get(&nid).expect("projection has a twin")
  }

  /// Class of the twin of `cid2`'s currently chosen projection, else `fallback`.
  fn displaced_twin_class(&self, proj: Kind, cid2: usize, fallback: usize) -> usize {
    let map = if proj == Kind::Snd {
      &self.fst_partner
    } else {
      &self.snd_partner
    };
    let choice = self.costs[cid2]
      .as_ref()
      .expect("twin class costed")
      .0
      .choice;
    match choice.and_then(|c| map.get(&c)) {
      Some(&twin) => self.g.nodes[twin].class,
      None => fallback,
    }
  }

  /// Adopt an improving candidate, keeping the fst/snd coupling invariant:
  /// choosing one projection forces its twin's class to the twin, and a
  /// displaced projection demotes its side to the non-projection fallback.
  fn apply(&mut self, class_id: usize, nid: usize, cost_set: Rc<CostSet>) {
    let (prev0, prev1) = {
      let pair = self.costs[class_id].as_ref().expect("class costed");
      (pair.0.clone(), pair.1.clone())
    };
    // Writes are staged so every read below sees the pre-adoption state.
    let mut staged: Vec<(usize, CostPair)> = Vec::new();
    if self.is_snd_class[class_id] {
      self.apply_projected(
        Kind::Snd,
        class_id,
        nid,
        cost_set,
        prev0,
        prev1,
        &mut staged,
      );
    } else if self.is_fst_class[class_id] {
      self.apply_projected(
        Kind::Fst,
        class_id,
        nid,
        cost_set,
        prev0,
        prev1,
        &mut staged,
      );
    } else if cost_set.total > prev0.total {
      staged.push((class_id, (cost_set, self.default_set.clone())));
      self.enqueue_parents(class_id);
    }
    for (class, pair) in staged {
      self.costs[class] = Some(pair);
    }
  }

  /// Adoption cases for a class hosting `proj` projections, mirroring
  /// upstream's snd branch (fst is the same with the roles swapped).
  #[allow(clippy::too_many_arguments)]
  fn apply_projected(
    &mut self,
    proj: Kind,
    class_id: usize,
    nid: usize,
    cost_set: Rc<CostSet>,
    prev0: Rc<CostSet>,
    prev1: Rc<CostSet>,
    staged: &mut Vec<(usize, CostPair)>,
  ) {
    let node_kind = self.g.nodes[nid].kind;
    let opposite = if proj == Kind::Snd {
      Kind::Fst
    } else {
      Kind::Snd
    };
    if node_kind == proj {
      let twin = self.twin(proj, nid);
      let cid2 = self.g.nodes[twin].class;
      if self.choice_kind(&prev0) != Some(proj) {
        // Projection displacing a non-projection choice: beat the combined
        // stay-as-is total (previous set plus the twin class's fallback).
        let cid4 = self.displaced_twin_class(proj, cid2, class_id);
        let total2 = self.combined_total(&prev0, cid2, false);
        if cost_set.total > total2 {
          staged.push((class_id, (cost_set.clone(), prev1)));
          self.enqueue_parents(class_id);
          let twin_set = self.partner_set(&cost_set, class_id, cid2, twin);
          staged.push((cid2, (twin_set, self.backup(cid2))));
          self.enqueue_parents(cid2);
          if cid4 != class_id {
            let b4 = self.backup(cid4);
            staged.push((cid4, (b4.clone(), b4)));
            self.enqueue_parents(cid4);
          }
        }
      } else if cost_set.total > prev0.total {
        // Projection displacing the previously chosen projection: the old
        // twin's class (and any twin displaced from cid2) falls back.
        let old_twin = self.twin(proj, prev0.choice.expect("projection choice"));
        let cid3 = self.g.nodes[old_twin].class;
        let cid4 = self.displaced_twin_class(proj, cid2, class_id);
        staged.push((class_id, (cost_set.clone(), prev1)));
        self.enqueue_parents(class_id);
        let twin_set = self.partner_set(&cost_set, class_id, cid2, twin);
        staged.push((cid2, (twin_set, self.backup(cid2))));
        self.enqueue_parents(cid2);
        if cid2 != cid3 {
          let b3 = self.backup(cid3);
          staged.push((cid3, (b3.clone(), b3)));
          self.enqueue_parents(cid3);
        }
        if cid4 != class_id {
          let b4 = self.backup(cid4);
          staged.push((cid4, (b4.clone(), b4)));
          self.enqueue_parents(cid4);
        }
      }
    } else if node_kind != opposite {
      // Non-projection candidate; opposite-projection nodes are ignored here.
      let mut adopted = false;
      if self.choice_kind(&prev0) != Some(proj) {
        if cost_set.total > prev0.total {
          staged.push((class_id, (cost_set.clone(), cost_set.clone())));
          self.enqueue_parents(class_id);
          adopted = true;
        }
      } else {
        // Displacing a projection: count the twin class's current set too,
        // and demote the twin's class on success.
        let old_twin = self.twin(proj, prev0.choice.expect("projection choice"));
        let cid2 = self.g.nodes[old_twin].class;
        if self.combined_total(&cost_set, cid2, true) > prev0.total {
          staged.push((class_id, (cost_set.clone(), cost_set.clone())));
          self.enqueue_parents(class_id);
          let b2 = self.backup(cid2);
          staged.push((cid2, (b2.clone(), b2)));
          self.enqueue_parents(cid2);
          adopted = true;
        }
      }
      // Not adopted: still refresh the non-projection fallback if better.
      if !adopted && self.choice_kind(&prev1) != Some(proj) && cost_set.total > prev1.total {
        staged.push((class_id, (prev0, cost_set)));
        self.enqueue_parents(class_id);
      }
    }
  }
}

/// DFS colours for the cycle check.
const UNSEEN: u8 = 0;
const DOING: u8 = 1;
const DONE: u8 = 2;

/// Upstream's pre-report validation: roots exist, every class reachable from
/// them has a chosen node of its own, the selection is acyclic, and paired
/// `fst`/`snd` projections are chosen together.
fn check(g: &FlatGraph, choices: &[Option<Rc<CostSet>>]) {
  assert!(!g.roots.is_empty(), "boole extraction: no root classes");
  let mut status = vec![UNSEEN; choices.len()];
  // Explicit stack of (class, next child) frames; these graphs are deep.
  let mut stack: Vec<(usize, usize)> = Vec::new();
  for &root in &g.roots {
    if status[root] != UNSEEN {
      continue;
    }
    status[root] = DOING;
    stack.push((root, 0));
    while let Some(&(class, idx)) = stack.last() {
      let node = &g.nodes[chosen(g, choices, class)];
      if idx == node.children.len() {
        status[class] = DONE;
        stack.pop();
        continue;
      }
      stack.last_mut().expect("frame on the stack").1 += 1;
      let child = node.children[idx];
      match status[child] {
        DOING => panic!("boole extraction: chosen selection cycles at class {child}"),
        DONE => {}
        _ => {
          status[child] = DOING;
          stack.push((child, 0));
        }
      }
    }
  }
  check_projection_pairs(g, choices);
}

/// The node a class chose, panicking when the selection is incomplete.
fn chosen(g: &FlatGraph, choices: &[Option<Rc<CostSet>>], class: usize) -> usize {
  let set = choices[class]
    .as_ref()
    .unwrap_or_else(|| panic!("boole extraction: class {class} reachable from a root is uncosted"));
  let nid = set
    .choice
    .unwrap_or_else(|| panic!("boole extraction: class {class} has no chosen node"));
  assert_eq!(
    g.nodes[nid].class, class,
    "boole extraction: node {nid} chosen into a class it is not in"
  );
  nid
}

/// Whether `class` chose `nid`; an uncosted class chose nothing.
fn selected(choices: &[Option<Rc<CostSet>>], class: usize, nid: usize) -> bool {
  choices[class].as_ref().and_then(|set| set.choice) == Some(nid)
}

/// An `fst` and the `snd` over the same `fa` should be chosen together.
fn check_projection_pairs(g: &FlatGraph, choices: &[Option<Rc<CostSet>>]) {
  let mut fst_nodes: Vec<usize> = Vec::new();
  let mut snd_of_fa: HashMap<usize, usize> = HashMap::new();
  for class in &g.class_nodes {
    for &nid in class {
      let node = &g.nodes[nid];
      match node.kind {
        Kind::Fst => fst_nodes.push(nid),
        Kind::Snd => {
          snd_of_fa.insert(node.children[0], nid);
        }
        _ => {}
      }
    }
  }
  for fst in fst_nodes {
    let fa = g.nodes[fst].children[0];
    if let Some(&snd) = snd_of_fa.get(&fa) {
      // upstream warns once and stops checking rather than rejecting
      if selected(choices, g.nodes[fst].class, fst) != selected(choices, g.nodes[snd].class, snd) {
        eprintln!("boole extraction: fst {fst} and snd {snd} over fa class {fa} disagree");
        return;
      }
    }
  }
}

/// Upstream's dag cost from the roots: walk the chosen node per class once,
/// summing costs, i.e. counting the fa classes the selection reaches.
fn dag_fa_count(g: &FlatGraph, choices: &[Option<Rc<CostSet>>]) -> i64 {
  let mut visited = vec![false; choices.len()];
  let mut todo: Vec<usize> = g.roots.clone();
  let mut count: i64 = 0;
  while let Some(class) = todo.pop() {
    if visited[class] {
      continue;
    }
    visited[class] = true;
    let set = choices[class].as_ref().expect("reachable class costed");
    let nid = set.choice.expect("reachable class has a choice");
    let node = &g.nodes[nid];
    count += node.cost as i64;
    todo.extend(node.children.iter().copied());
  }
  count
}
