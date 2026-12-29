// E-graph to model input tensors, shared by training and inference.

use std::collections::HashMap;

use egg::{Analysis, Language, Rewrite};

use crate::model_io::dump::DumpClass;
use crate::model_io::schema::{
  categorize_op, const_value_feats, is_constant_op, is_named_const, OpCategory, Schema,
};

/// Steps of the random-walk features, `rwse_*` in the schema.
const RWSE_K: usize = 4;

#[derive(serde::Serialize, serde::Deserialize)]
pub struct StateTensors {
  /// Columns follow `schema.class_feats`.
  pub class_feats: Vec<Vec<f32>>,
  pub enode_ops: Vec<u32>,
  /// Columns follow `schema.enode_feats`.
  pub enode_feats: Vec<Vec<f32>>,
  pub member_edges: Vec<[u32; 2]>,
  pub child_edges: Vec<[u32; 3]>,
  /// Columns follow `schema.globals`.
  pub globals: Vec<f32>,
  /// `[num_rules, schema.rule_feats.len()]`
  pub rule_feats: Vec<Vec<f32>>,
  /// Per rule, the `class_feats` rows its LHS matched.
  pub rule_match_sites: Vec<Vec<u32>>,
}

pub struct GlobalsIn {
  pub prev_best_cost: Option<f64>,
  pub prev_best_size: Option<usize>,
}

/// `[depth_log, fanin_log, reach_frac]` per class.
fn structural_feats(
  classes: &[&DumpClass],
  class_idx: &HashMap<usize, u32>,
  roots: &[usize],
) -> Vec<[f32; 3]> {
  let n = classes.len();
  let mut children: Vec<Vec<u32>> = vec![Vec::new(); n];
  let mut fanin = vec![0u32; n];
  for (i, class) in classes.iter().enumerate() {
    for node in &class.nodes {
      for child_id in &node.children {
        let c = class_idx[child_id];
        children[i].push(c);
        fanin[c as usize] += 1;
      }
    }
  }

  let mut depth = vec![usize::MAX; n];
  let mut queue = std::collections::VecDeque::new();
  let mut root_idxs: Vec<u32> = roots
    .iter()
    .filter_map(|r| class_idx.get(r).copied())
    .collect();
  root_idxs.sort_unstable();
  root_idxs.dedup();
  for r in root_idxs {
    depth[r as usize] = 0;
    queue.push_back(r as usize);
  }
  while let Some(i) = queue.pop_front() {
    for &c in &children[i] {
      let c = c as usize;
      if depth[c] == usize::MAX {
        depth[c] = depth[i] + 1;
        queue.push_back(c);
      }
    }
  }

  let mut x = vec![1.0f64; n];
  let mut total = vec![0.0f64; n];
  for _ in 0..8 {
    let mut next = vec![0.0f64; n];
    for i in 0..n {
      if !children[i].is_empty() {
        let sum: f64 = children[i].iter().map(|&c| x[c as usize]).sum();
        next[i] = 0.5 * sum / children[i].len() as f64;
      }
    }
    x = next;
    for i in 0..n {
      total[i] += x[i];
    }
  }

  (0..n)
    .map(|i| {
      let hops = if depth[i] == usize::MAX { n } else { depth[i] };
      [
        (1.0 + hops as f64).ln() as f32,
        (1.0 + fanin[i] as f64).ln() as f32,
        (1.0 + total[i]).ln() as f32,
      ]
    })
    .collect()
}

fn class_adjacency(classes: &[&DumpClass], class_idx: &HashMap<usize, u32>) -> Vec<Vec<u32>> {
  let mut adjacency: Vec<Vec<u32>> = vec![Vec::new(); classes.len()];
  for (i, class) in classes.iter().enumerate() {
    for node in &class.nodes {
      for child_id in &node.children {
        let c = class_idx[child_id];
        adjacency[i].push(c);
        adjacency[c as usize].push(i as u32);
      }
    }
  }
  adjacency
}

/// `[arith, transcendental, constant, other, dist_to_const]`, all as `log1p`.
fn richer_structural_feats(classes: &[&DumpClass], adjacency: &[Vec<u32>]) -> Vec<[f32; 5]> {
  let n = classes.len();
  let mut counts = vec![[0u32; 4]; n];
  let mut has_const = vec![false; n];
  for (i, class) in classes.iter().enumerate() {
    for node in &class.nodes {
      let bucket = match categorize_op(&node.op) {
        OpCategory::Arithmetic => 0,
        OpCategory::Transcendental => 1,
        OpCategory::Constant => 2,
        OpCategory::Other => 3,
      };
      counts[i][bucket] += 1;
      if bucket == 2 {
        has_const[i] = true;
      }
    }
  }

  let dist = bfs_from(adjacency, (0..n).filter(|&i| has_const[i]));

  (0..n)
    .map(|i| {
      let hops = if dist[i] == usize::MAX { n } else { dist[i] };
      [
        (1.0 + counts[i][0] as f64).ln() as f32,
        (1.0 + counts[i][1] as f64).ln() as f32,
        (1.0 + counts[i][2] as f64).ln() as f32,
        (1.0 + counts[i][3] as f64).ln() as f32,
        (1.0 + hops as f64).ln() as f32,
      ]
    })
    .collect()
}

/// BFS hops; `usize::MAX` where unreachable.
fn bfs_from(adjacency: &[Vec<u32>], sources: impl Iterator<Item = usize>) -> Vec<usize> {
  let mut dist = vec![usize::MAX; adjacency.len()];
  let mut queue = std::collections::VecDeque::new();
  for i in sources {
    dist[i] = 0;
    queue.push_back(i);
  }
  while let Some(i) = queue.pop_front() {
    for &c in &adjacency[i] {
      let c = c as usize;
      if dist[c] == usize::MAX {
        dist[c] = dist[i] + 1;
        queue.push_back(c);
      }
    }
  }
  dist
}

/// `[fanout_log, rwse_fwd_1..K, rwse_rev_1..K]`; e-node rows start with `owner_indeg_log`.
fn directional_feats(
  classes: &[&DumpClass],
  class_idx: &HashMap<usize, u32>,
) -> (Vec<Vec<f32>>, Vec<Vec<f32>>) {
  let n = classes.len();
  let mut owner_of_enode: Vec<u32> = Vec::new();
  let mut children_of_enode: Vec<Vec<u32>> = Vec::new();
  let mut members_of_class: Vec<Vec<u32>> = vec![Vec::new(); n];
  let mut parents_of_class: Vec<Vec<u32>> = vec![Vec::new(); n];

  let mut e = 0u32;
  for class in classes {
    let ci = class_idx[&class.id];
    for node in &class.nodes {
      owner_of_enode.push(ci);
      members_of_class[ci as usize].push(e);
      let mut kids = Vec::with_capacity(node.children.len());
      for child_id in &node.children {
        let cj = class_idx[child_id];
        kids.push(cj);
        parents_of_class[cj as usize].push(e);
      }
      children_of_enode.push(kids);
      e += 1;
    }
  }
  let m = owner_of_enode.len();

  let mut fwd_class: Vec<Vec<f32>> = vec![Vec::with_capacity(RWSE_K); n];
  let mut fwd_enode: Vec<Vec<f32>> = vec![Vec::with_capacity(RWSE_K); m];
  let mut prev_class = vec![1f64; n];
  let mut prev_enode = vec![1f64; m];
  for _ in 0..RWSE_K {
    let next_class: Vec<f64> = (0..n)
      .map(|ci| {
        let mem = &members_of_class[ci];
        if mem.is_empty() {
          0.0
        } else {
          mem.iter().map(|&ei| prev_enode[ei as usize]).sum::<f64>() / mem.len() as f64
        }
      })
      .collect();
    let next_enode: Vec<f64> = (0..m)
      .map(|ei| {
        let kids = &children_of_enode[ei];
        if kids.is_empty() {
          0.0
        } else {
          kids.iter().map(|&cj| prev_class[cj as usize]).sum::<f64>() / kids.len() as f64
        }
      })
      .collect();
    for ci in 0..n {
      fwd_class[ci].push(next_class[ci] as f32);
    }
    for ei in 0..m {
      fwd_enode[ei].push(next_enode[ei] as f32);
    }
    prev_class = next_class;
    prev_enode = next_enode;
  }

  let mut rev_class: Vec<Vec<f32>> = vec![Vec::with_capacity(RWSE_K); n];
  let mut rev_enode: Vec<Vec<f32>> = vec![Vec::with_capacity(RWSE_K); m];
  let mut prev_class = vec![1f64; n];
  let mut prev_enode = vec![1f64; m];
  for _ in 0..RWSE_K {
    let next_class: Vec<f64> = (0..n)
      .map(|ci| {
        let par = &parents_of_class[ci];
        if par.is_empty() {
          0.0
        } else {
          par.iter().map(|&ep| prev_enode[ep as usize]).sum::<f64>() / par.len() as f64
        }
      })
      .collect();
    let next_enode: Vec<f64> = (0..m)
      .map(|ei| prev_class[owner_of_enode[ei] as usize])
      .collect();
    for ci in 0..n {
      rev_class[ci].push(next_class[ci] as f32);
    }
    for ei in 0..m {
      rev_enode[ei].push(next_enode[ei] as f32);
    }
    prev_class = next_class;
    prev_enode = next_enode;
  }

  let class_dir = (0..n)
    .map(|ci| {
      let mut v = Vec::with_capacity(1 + 2 * RWSE_K);
      v.push((1.0 + members_of_class[ci].len() as f64).ln() as f32);
      v.extend_from_slice(&fwd_class[ci]);
      v.extend_from_slice(&rev_class[ci]);
      v
    })
    .collect();
  let enode_dir = (0..m)
    .map(|ei| {
      let mut v = Vec::with_capacity(1 + 2 * RWSE_K);
      v.push((1.0f64 + 1.0).ln() as f32);
      v.extend_from_slice(&fwd_enode[ei]);
      v.extend_from_slice(&rev_enode[ei]);
      v
    })
    .collect();
  (class_dir, enode_dir)
}

fn pattern_depth<L: Language>(ast: &egg::PatternAst<L>) -> usize {
  fn go<L: Language>(ast: &egg::PatternAst<L>, id: egg::Id) -> usize {
    let children = ast[id].children();
    1 + children.iter().map(|&c| go(ast, c)).max().unwrap_or(0)
  }
  go(ast, egg::Id::from(ast.as_ref().len() - 1))
}

/// `[lhs_size_log, rhs_size_log, rhs_introduces_const, lhs_depth_log, rhs_depth_log]`.
pub fn rule_shape_feats<L, N>(rules: &[Rewrite<L, N>]) -> Vec<[f32; 5]>
where
  L: Language + std::fmt::Display,
  N: Analysis<L>,
{
  rules
    .iter()
    .map(|r| {
      let (Some(lhs), Some(rhs)) = (r.searcher.get_pattern_ast(), r.applier.get_pattern_ast())
      else {
        return [0.0; 5];
      };
      let lhs_size = lhs.as_ref().len();
      let rhs_size = rhs.as_ref().len();
      let lhs_depth = pattern_depth(lhs);
      let rhs_depth = pattern_depth(rhs);
      let rhs_introduces_const = rhs.as_ref().iter().any(|n| match n {
        egg::ENodeOrVar::ENode(node) => {
          let op = node.to_string();
          is_constant_op(&op) || is_named_const(&op)
        }
        egg::ENodeOrVar::Var(_) => false,
      });
      [
        (1.0 + lhs_size as f64).ln() as f32,
        (1.0 + rhs_size as f64).ln() as f32,
        if rhs_introduces_const { 1.0 } else { 0.0 },
        (1.0 + lhs_depth as f64).ln() as f32,
        (1.0 + rhs_depth as f64).ln() as f32,
      ]
    })
    .collect()
}

/// `[min_size_log, mean_size_log, max_depth_log]` of the matched classes.
fn match_site_agg(
  sites: &[usize],
  classes: &[&DumpClass],
  class_idx: &HashMap<usize, u32>,
  struct_feats: &[[f32; 3]],
) -> [f32; 3] {
  if sites.is_empty() {
    return [0.0; 3];
  }
  let mut min_size = usize::MAX;
  let mut sum_size = 0u64;
  let mut max_depth_log = 0f32;
  for &id in sites {
    let row = class_idx[&id] as usize;
    let size = classes[row].nodes.len();
    min_size = min_size.min(size);
    sum_size += size as u64;
    max_depth_log = max_depth_log.max(struct_feats[row][0]);
  }
  let mean_size = sum_size as f64 / sites.len() as f64;
  [
    (1.0 + min_size as f64).ln() as f32,
    (1.0 + mean_size).ln() as f32,
    max_depth_log,
  ]
}

/// The three `rule_*` slices are in schema rule order.
#[allow(clippy::too_many_arguments)]
pub fn featurize_state(
  classes: &[DumpClass],
  roots: &[usize],
  globals: GlobalsIn,
  schema: &Schema,
  rule_match_counts: &[u32],
  rule_match_sites: &[Vec<usize>],
  rule_shape_feats: &[[f32; 5]],
) -> StateTensors {
  let mut classes: Vec<&DumpClass> = classes.iter().collect();
  classes.sort_by_key(|c| c.id);

  let class_idx: HashMap<usize, u32> = classes
    .iter()
    .enumerate()
    .map(|(idx, c)| (c.id, idx as u32))
    .collect();
  let root_set: std::collections::HashSet<usize> = roots.iter().copied().collect();

  let struct_feats = structural_feats(&classes, &class_idx, roots);
  let adjacency = class_adjacency(&classes, &class_idx);
  let richer_feats = richer_structural_feats(&classes, &adjacency);
  let (class_dir, enode_dir) = directional_feats(&classes, &class_idx);

  let mut class_feats = Vec::with_capacity(classes.len());
  let mut enode_ops = Vec::new();
  let mut enode_feats = Vec::new();
  let mut member_edges = Vec::new();
  let mut child_edges = Vec::new();

  let is_const_op = |op: &str| is_constant_op(op) || is_named_const(op);

  for class in &classes {
    let this_class_idx = class_idx[&class.id];

    let const_node = class.nodes.iter().find(|node| is_const_op(&node.op));
    let has_const = if const_node.is_some() { 1.0 } else { 0.0 };
    let is_root = if root_set.contains(&class.id) {
      1.0
    } else {
      0.0
    };

    let mut feats = vec![is_root, has_const];
    let cf = const_node
      .map(|n| const_value_feats(&n.op))
      .unwrap_or([0.0; 7]);
    feats.extend_from_slice(&cf);
    // The schema fixes the column order.
    let row = this_class_idx as usize;
    feats.extend_from_slice(&struct_feats[row]);
    feats.extend_from_slice(&class_dir[row]);
    feats.extend_from_slice(&richer_feats[row]);
    class_feats.push(feats);

    for node in &class.nodes {
      let enode_idx = enode_ops.len() as u32;
      enode_ops.push(schema.op_id(&node.op));
      let mut ef = vec![node.children.len() as f32];
      ef.extend_from_slice(&const_value_feats(&node.op));
      ef.extend_from_slice(&enode_dir[enode_idx as usize]);
      enode_feats.push(ef);
      member_edges.push([this_class_idx, enode_idx]);
      for (pos, &child_id) in node.children.iter().enumerate() {
        child_edges.push([enode_idx, class_idx[&child_id], pos as u32]);
      }
    }
  }

  let has_prev_best = if globals.prev_best_cost.is_some() {
    1.0
  } else {
    0.0
  };
  let prev_best_cost_log = globals.prev_best_cost.map_or(0.0, |c| (1.0 + c).ln()) as f32;
  let prev_best_size_log = globals
    .prev_best_size
    .map_or(0.0, |s| (1.0 + s as f64).ln()) as f32;
  let n_classes_log = (1.0 + classes.len() as f64).ln() as f32;
  let n_nodes_log = (1.0 + enode_ops.len() as f64).ln() as f32;

  let globals_row = vec![
    has_prev_best,
    prev_best_cost_log,
    prev_best_size_log,
    n_classes_log,
    n_nodes_log,
  ];

  let rule_feats = rule_match_counts
    .iter()
    .enumerate()
    .map(|(i, &c)| {
      let mut row = vec![(1.0 + c as f64).ln() as f32];
      row.extend_from_slice(&match_site_agg(
        &rule_match_sites[i],
        &classes,
        &class_idx,
        &struct_feats,
      ));
      row.extend_from_slice(&rule_shape_feats[i]);
      row
    })
    .collect();
  let rule_match_sites = rule_match_sites
    .iter()
    .map(|ids| ids.iter().map(|id| class_idx[id]).collect())
    .collect();

  StateTensors {
    class_feats,
    enode_ops,
    enode_feats,
    member_edges,
    child_edges,
    globals: globals_row,
    rule_feats,
    rule_match_sites,
  }
}
