use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::File;
use std::io::{self, BufRead, BufReader};

use indexmap::{IndexMap, IndexSet};

use super::analysis::BooleAnalysis;
use super::language::SimpleLanguage;

pub type EGraph = egg::EGraph<SimpleLanguage, BooleAnalysis>;
pub type Rewrite = egg::Rewrite<SimpleLanguage, BooleAnalysis>;

fn topological_sort_or_cycle(
  vertices: IndexSet<String>,
  map_edge_output_node: HashMap<String, IndexSet<String>>,
  out_pairs: HashMap<String, Vec<String>>,
) -> Result<IndexSet<String>, Vec<String>> {
  let mut graph = HashMap::new();
  let mut in_degree: IndexMap<String, usize> = IndexMap::new();
  let mut queue = VecDeque::new();
  let mut order = IndexSet::new();

  // 初始化所有顶点的入度为0
  for vertex in &vertices {
    in_degree.insert(vertex.clone(), 0);
  }

  // 构建图和计算入度
  for vertex in &vertices {
    // 找到由当前顶点产生的所有边，然后找到这些边连接的顶点
    if let Some(edges) = out_pairs.get(vertex) {
      for e in edges {
        // 查找由边e生成的顶点
        // let target_vertices = in_pairs.iter().filter_map(|(v, ed)| if ed == e { Some(v.clone()) } else { None }).collect::<Vec<_>>();
        if let Some(target_vertices) = map_edge_output_node.get(e) {
          for target_vertex in target_vertices {
            graph
              .entry(vertex.clone())
              .or_insert_with(Vec::new)
              .push(target_vertex.clone());
            *in_degree.entry(target_vertex.clone()).or_insert(0) += 1;
          }
        }
      }
    }
  }

  // 将所有入度为0的节点入队列
  for (vertex, deg) in &in_degree {
    if *deg == 0 {
      queue.push_back(vertex.clone());
    }
  }

  // 执行Kahn算法
  while let Some(vertex) = queue.pop_front() {
    order.insert(vertex.clone());
    if let Some(neighbors) = graph.get(&vertex) {
      for neighbor in neighbors {
        let degree = in_degree.get_mut(neighbor).unwrap();
        *degree -= 1;
        if *degree == 0 {
          queue.push_back(neighbor.clone());
        }
      }
    }
  }
  // 检查是否所有的顶点都在排序中，如果不是则存在环
  if order.len() != vertices.len() {
    // 存在环
    return Err(find_cycle(
      vertices.clone(),
      map_edge_output_node,
      out_pairs,
    ));
  }

  Ok(order)
}

fn find_cycle(
  vertices: IndexSet<String>,
  map_edge_output_node: HashMap<String, IndexSet<String>>,
  out_pairs: HashMap<String, Vec<String>>,
) -> Vec<String> {
  let mut visited = HashSet::new();
  let mut stack = HashSet::new();
  let mut parent = HashMap::new();
  let mut graph = HashMap::new();

  // 构建图的映射
  for vertex in &vertices {
    if let Some(edges) = out_pairs.get(vertex) {
      for edge in edges {
        if let Some(next_vertices) = map_edge_output_node.get(edge) {
          for next_vertex in next_vertices {
            graph
              .entry(vertex.clone())
              .or_insert_with(Vec::new)
              .push(next_vertex.clone());
          }
        }
        // if let Some(next_vertex) = in_pairs.iter().find(|&(_, e)| e == edge).map(|(v, _)| v) {
        // graph.entry(vertex.clone()).or_insert_with(Vec::new).push(next_vertex.clone());
        // }
      }
    }
  }

  for vertex in &vertices {
    if !visited.contains(vertex) {
      if let Some(cycle) = dfs(vertex, &mut visited, &mut stack, &mut parent, &graph) {
        return cycle;
      }
    }
  }

  vec![] // 如果没有找到环，返回空向量
}

fn dfs(
  vertex: &String,
  visited: &mut HashSet<String>,
  stack: &mut HashSet<String>,
  parent: &mut HashMap<String, String>,
  graph: &HashMap<String, Vec<String>>,
) -> Option<Vec<String>> {
  visited.insert(vertex.clone());
  stack.insert(vertex.clone());

  if let Some(neighbors) = graph.get(vertex) {
    for neighbor in neighbors {
      if !visited.contains(neighbor) {
        parent.insert(neighbor.clone(), vertex.clone());
        if let Some(cycle) = dfs(neighbor, visited, stack, parent, graph) {
          return Some(cycle);
        }
      } else if stack.contains(neighbor) {
        // 发现环
        return Some(construct_cycle(neighbor, vertex, parent));
      }
    }
  }

  stack.remove(vertex);
  None
}

fn construct_cycle(
  start: &String,
  current: &String,
  parent: &HashMap<String, String>,
) -> Vec<String> {
  let mut cycle = Vec::new();
  let mut node = current;
  cycle.push(node.clone());
  while node != start {
    if let Some(p) = parent.get(node) {
      node = p;
      cycle.push(node.clone());
    }
  }
  cycle.push(start.clone()); // 完成环
  cycle.reverse(); // 反转使其从开始节点开始
  cycle
}

pub fn parse_graph_w_bench(
  input: &str,
) -> io::Result<(
  IndexSet<String>,
  HashSet<String>,
  HashMap<String, String>,
  HashMap<String, Vec<String>>,
  HashMap<String, Vec<String>>,
  Vec<String>,
  Vec<String>,
)> {
  let file = File::open(input)?;
  let reader = BufReader::new(file);

  let mut output_data: Vec<String> = Vec::new();
  let mut input_data: Vec<String> = Vec::new();
  let mut vertices: IndexSet<String> = IndexSet::new();
  let mut edges: HashSet<String> = HashSet::new();
  let mut operation_index: HashMap<String, usize> = HashMap::<String, usize>::new();
  let mut out_pairs: HashMap<String, Vec<String>> = HashMap::<String, Vec<String>>::new();
  let mut in_pairs: HashMap<String, String> = HashMap::<String, String>::new();
  let mut map_edge_output_node: HashMap<String, IndexSet<String>> =
    HashMap::<String, IndexSet<String>>::new();
  let mut edge_pairs: HashMap<String, Vec<String>> = HashMap::<String, Vec<String>>::new();
  for line in reader.lines() {
    let line = line?;
    if line.starts_with("OUTPUT(") {
      let parts: Vec<_> = line.split('(').collect();
      let var_name = parts[1].trim_end_matches(')');
      vertices.insert(var_name.to_string());
      if !output_data.contains(&var_name.to_string()) {
        output_data.push(var_name.to_string());
      }
      continue;
    }
    if line.starts_with("INPUT(") {
      let parts: Vec<_> = line.split('(').collect();
      let var_name = parts[1].trim_end_matches(')');
      vertices.insert(var_name.to_string());
      if !input_data.contains(&var_name.to_string()) {
        input_data.push(var_name.to_string());
      }
      continue;
    }

    let parts: Vec<_> = line.split(" = ").collect();
    if parts.len() == 2 {
      let left = parts[0].trim();
      let right = parts[1].trim();

      vertices.insert(left.to_string());

      let op_parts: Vec<_> = right.split('(').collect();
      if op_parts.len() == 2 {
        let operation = op_parts[0].trim();
        let operands = op_parts[1]
          .trim()
          .trim_end_matches(')')
          .split(',')
          .map(|s| s.trim().to_string())
          .collect::<Vec<String>>();

        let index = operation_index.entry(operation.to_string()).or_insert(0);
        let edge_name = format!("{}_{}", operation.to_lowercase(), *index);
        edge_pairs.insert(edge_name.clone(), operands.clone());
        edges.insert(edge_name.clone());
        *index += 1;

        for operand in operands.iter() {
          vertices.insert(operand.to_string());
          out_pairs
            .entry(operand.clone())
            .or_insert_with(Vec::new)
            .push(edge_name.clone());
        }
        in_pairs.insert(left.to_string(), edge_name.clone());
        map_edge_output_node
          .entry(edge_name.to_string())
          .or_insert(IndexSet::new())
          .insert(left.to_string());
      }
    }
  }

  // println!("map_edge_output_node: {:?}", map_edge_output_node);
  match topological_sort_or_cycle(
    vertices.clone(),
    map_edge_output_node.clone(),
    out_pairs.clone(),
  ) {
    Ok(sorted) => Ok((
      sorted,
      edges,
      in_pairs,
      out_pairs,
      edge_pairs,
      input_data,
      output_data,
    )),
    Err(cycle) => {
      println!("Detected cycle: {:?}", cycle);
      Err(std::io::Error::new(
        std::io::ErrorKind::Other,
        "Cycle detected",
      ))
    }
  }
}
