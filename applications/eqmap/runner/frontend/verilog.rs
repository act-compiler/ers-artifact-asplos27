/*!

  Parses structural verilog and convert it into a [SVModule] struct.

*/
use safety_pass::CellType;
use std::{
  collections::{BTreeMap, HashMap, HashSet},
  path::{Path, PathBuf},
  str::FromStr,
};

use egg::{Id, Language, RecExpr};
use sv_parser::{unwrap_node, Identifier, Locate, NodeEvent, RefNode};

use super::logic::Logic;
use crate::domain::LutLang;

/// A wrapper for parsing verilog at file `path` with content `s`
pub fn sv_parse_wrapper(
  s: &str,
  path: Option<PathBuf>,
) -> Result<sv_parser::SyntaxTree, sv_parser::Error> {
  let incl: Vec<std::path::PathBuf> = vec![];
  let path = path.unwrap_or(Path::new("top.v").to_path_buf());
  match sv_parser::parse_sv_str(s, path, &HashMap::new(), &incl, true, false) {
    Ok((ast, _defs)) => Ok(ast),
    Err(e) => Err(e),
  }
}

/// For a `node` in the ast, this returns the source name for modules, nets, and ports (if one exists)
pub fn get_identifier(node: RefNode, ast: &sv_parser::SyntaxTree) -> Result<String, String> {
  let id: Option<Locate> = match unwrap_node!(
    node,
    SimpleIdentifier,
    EscapedIdentifier,
    NetIdentifier,
    PortIdentifier,
    Identifier
  ) {
    Some(RefNode::SimpleIdentifier(x)) => Some(x.nodes.0),
    Some(RefNode::EscapedIdentifier(x)) => Some(x.nodes.0),
    Some(RefNode::NetIdentifier(x)) => match &x.nodes.0 {
      Identifier::SimpleIdentifier(x) => Some(x.nodes.0),
      Identifier::EscapedIdentifier(x) => Some(x.nodes.0),
    },
    Some(RefNode::PortIdentifier(x)) => match &x.nodes.0 {
      Identifier::SimpleIdentifier(x) => Some(x.nodes.0),
      Identifier::EscapedIdentifier(x) => Some(x.nodes.0),
    },
    Some(RefNode::Identifier(x)) => match x {
      Identifier::SimpleIdentifier(x) => Some(x.nodes.0),
      Identifier::EscapedIdentifier(x) => Some(x.nodes.0),
    },
    _ => None,
  };

  match id {
    None => Err("Expected a Simple, Escaped, or Net identifier".to_string()),
    Some(x) => match ast.get_str(&x) {
      None => Err("Expected an identifier".to_string()),
      Some(x) => Ok(x.to_string()),
    },
  }
}

/// Parse a literal `node` in the `ast` into a four-state logic value
fn parse_literal_as_logic(node: RefNode, ast: &sv_parser::SyntaxTree) -> Result<Logic, String> {
  let value = unwrap_node!(node, BinaryValue, HexValue, UnsignedNumber);

  if value.is_none() {
    return Err(
      "Expected a BinaryValue, HexValue, or UnsignedNumber Node under the Literal".to_string(),
    );
  }

  match value.unwrap() {
    RefNode::BinaryValue(b) => {
      let loc = b.nodes.0;
      let val = ast.get_str(&loc).unwrap();
      if val == "x" {
        return Ok(Logic::X);
      }
      let num = u64::from_str_radix(val, 2)
        .map_err(|_e| format!("Could not parse binary value {val} as bool"))?;
      match num {
        1 => Ok(true.into()),
        0 => Ok(false.into()),
        _ => Err(format!("Expected a 1 bit constant. Found {num}")),
      }
    }
    RefNode::HexValue(b) => {
      let loc = b.nodes.0;
      let val = ast.get_str(&loc).unwrap();
      if val == "x" {
        return Ok(Logic::X);
      }
      let num = u64::from_str_radix(val, 16)
        .map_err(|_e| format!("Could not parse hex value {val} as bool"))?;
      match num {
        1 => Ok(true.into()),
        0 => Ok(false.into()),
        _ => Err(format!("Expected a 1 bit constant. Found {num}")),
      }
    }
    RefNode::UnsignedNumber(b) => {
      let loc = b.nodes.0;
      let val = ast.get_str(&loc).unwrap();
      if val == "x" {
        return Ok(Logic::X);
      }
      let num = val
        .parse::<u64>()
        .map_err(|_e| format!("Could not parse decimal value {val} as bool"))?;
      match num {
        1 => Ok(true.into()),
        0 => Ok(false.into()),
        _ => Err(format!("Expected a 1 bit constant. Found {num}")),
      }
    }
    _ => unreachable!(),
  }
}

fn init_format(program: u64, k: usize) -> Result<String, ()> {
  let w = 1 << k;
  match k {
    1 => Ok(format!("{w}'h{program:01x}")),
    2 => Ok(format!("{w}'h{program:01x}")),
    3 => Ok(format!("{w}'h{program:02x}")),
    4 => Ok(format!("{w}'h{program:04x}")),
    5 => Ok(format!("{w}'h{program:08x}")),
    6 => Ok(format!("{w}'h{program:016x}")),
    _ => Err(()),
  }
}

fn init_parser(v: &str) -> Result<u64, String> {
  let split = v.split("'").collect::<Vec<&str>>();
  if split.len() != 2 {
    return Err("Expected a literal with specific bitwidth/format".to_string());
  }
  let literal = split[1];
  if let Some(l) = split[1].strip_prefix('h') {
    u64::from_str_radix(l, 16).map_err(|e| e.to_string())
  } else if let Some(l) = literal.strip_prefix('d') {
    l.parse::<u64>().map_err(|e| e.to_string())
  } else {
    Err("Expected a literal with specific bitwidth/format".to_string())
  }
}

const REG_NAME: &str = "FDRE";
const LUT_ROOT: &str = "LUT";

#[derive(Debug, Clone, PartialEq, Eq)]
/// Represents a signal declaration in the verilog
struct SVSignal {
  /// The bitwidth of the signal
  bw: usize,
  /// The decl name of the signal
  name: String,
}

impl SVSignal {
  /// Create a new signal with a bitwidth `bw` and name
  pub fn new(bw: usize, name: String) -> Self {
    SVSignal { bw, name }
  }

  /// Get the name of the signal
  pub fn get_name(&self) -> &str {
    &self.name
  }
}

/// The [SVPrimitive] struct represents a primitive instance within a netlist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SVPrimitive {
  /// The type of the primitive
  prim: String,
  /// The logic of the primitive
  logic: Option<CellType>,
  /// The name of the instance
  name: String,
  /// Number of inputs when this primitive is fully connected
  n_inputs: usize,
  /// Maps input ports to their signal driver
  /// E.g. (I0, a) means I0 is driven by signal a.
  inputs: BTreeMap<String, String>,
  /// Maps output signals to their port driver
  /// E.g. (y, O) means signal y is driven by output O.
  outputs: BTreeMap<String, String>,
  /// Stores arguments to module parameters as well as any other attribute
  attributes: BTreeMap<String, String>,
}

impl SVPrimitive {
  /// Read an attribute from the primitive
  pub fn get_attribute(&self, key: &str) -> Option<&String> {
    self.attributes.get(key)
  }

  /// Set an attribute on the primitive
  pub fn set_attribute(&mut self, key: String, val: String) -> Option<String> {
    self.attributes.insert(key, val)
  }

  /// Drive `signal` with named `port` of the primitive
  pub fn connect_output(&mut self, port: String, signal: String) -> Result<(), String> {
    if !self.outputs.is_empty() {
      let (y, o) = self.outputs.first_key_value().unwrap();
      return Err(format!("Signal {y} is already driven by {o}"));
    }
    self.outputs.insert(signal, port);
    Ok(())
  }
  /// Returns the logic function of the primitive if it exists
  pub fn get_logic(&self) -> Option<CellType> {
    self.logic
  }

  /// Create a unconnected primitive `prim` with instance name `name` and `n_inputs` inputs
  pub fn new(prim: String, name: String, n_inputs: usize) -> Self {
    let mut prim = SVPrimitive {
      prim: prim.clone(),
      logic: CellType::from_str(prim.as_str()).ok(),
      name,
      n_inputs,
      inputs: BTreeMap::new(),
      outputs: BTreeMap::new(),
      attributes: BTreeMap::new(),
    };

    if let Some(l) = prim.logic {
      match l {
        CellType::VCC => {
          prim.set_attribute("VAL".to_string(), "1'b1".to_string());
          return prim;
        }
        CellType::GND => {
          prim.set_attribute("VAL".to_string(), "1'b0".to_string());
          return prim;
        }
        CellType::FDRE | CellType::FDSE | CellType::FDPE | CellType::FDCE => {
          prim.set_attribute("INIT".to_string(), "1'hx".to_string());
        }
        _ => {}
      }
      prim.n_inputs = l.get_num_inputs();
    }

    prim
  }

  /// Sets the INIT attribute for a LUT primitive
  pub fn set_init(&mut self, val: u64) {
    let k = self.n_inputs;
    self.set_attribute("INIT".to_string(), init_format(val, k).unwrap());
  }

  /// Create a new unconnected LUT primitive with size `k`, instance name `name`, and program `program`
  pub fn new_lut(k: usize, name: String, program: u64) -> Self {
    let mut prim = Self::new(format!("{LUT_ROOT}{k}"), name, k);
    prim.set_init(program);
    prim
  }
  /// Create a new constant with name `name` and drive `signal` with it
  pub fn new_const(val: Logic, signal: String, name: String) -> Self {
    let mut prim = Self::new("CONST".to_string(), name, 0);
    prim.connect_output("Y".to_string(), signal).unwrap();
    prim.set_attribute("VAL".to_string(), val.as_str().to_string());
    prim
  }

  /// Create a new wire assignment with name `name` driven by `driver`
  pub fn new_wire(driver: String, signal: String, name: String) -> Self {
    let mut prim = Self::new("WIRE".to_string(), name, 0);
    prim.connect_output("Y".to_string(), signal).unwrap();
    prim.set_attribute("VAL".to_string(), driver);
    prim
  }

  /// Connect `signal` to `port` on the primitive
  pub fn connect_input(&mut self, port: String, signal: String) -> Result<(), String> {
    match self.inputs.insert(port.clone(), signal) {
      Some(d) => Err(format!(
        "Port {} is already driven on instance {} of {} by {}",
        port, self.name, self.prim, d
      )),
      None => Ok(()),
    }
  }

  /// Create an IO connection to the primitive based on port name. This is based on the Xilinx port naming conventions.
  pub fn connect_signal(&mut self, port: String, signal: String) -> Result<(), String> {
    match port.as_str() {
      "I" | "I0" | "I1" | "I2" | "I3" | "I4" | "I5" | "D" | "A" | "B" | "S" | "A1" | "A2"
      | "A3" | "A4" | "B1" | "B2" | "B3" | "C1" | "C2" | "C3" => self.connect_input(port, signal),
      "O" | "Y" | "Q" | "G" | "P" | "Z" | "ZN" => self.connect_output(port, signal),
      "C" | "CE" | "R" => self.connect_input(port, signal),
      _ => Err(format!("Unknown port name {port}")),
    }
  }

  fn is_gate(&self) -> bool {
    match &self.logic {
      Some(logic) => logic.is_gate(),
      None => CellType::from_str(&self.prim).is_ok_and(|p| p.is_gate()),
    }
  }

  fn is_lut(&self) -> bool {
    match &self.logic {
      Some(logic) => logic.is_lut(),
      None => CellType::from_str(&self.prim).is_ok_and(|p| p.is_lut()),
    }
  }

  fn is_reg(&self) -> bool {
    match &self.logic {
      Some(logic) => logic.is_reg(),
      None => CellType::from_str(&self.prim).is_ok_and(|p| p.is_reg()),
    }
  }

  fn is_const(&self) -> bool {
    matches!(self.prim.as_str(), "CONST" | "VCC" | "GND")
  }

  fn is_assign(&self) -> bool {
    self.is_const() || matches!(self.prim.as_str(), "WIRE")
  }
}
#[derive(Debug, Clone, PartialEq, Eq)]
/// Represents the connectivity of a Verilog module.
pub struct SVModule {
  /// The file name of the module
  fname: Option<String>,
  /// The name of the module
  name: String,
  /// All nets declared by the module (including inputs and outputs)
  signals: Vec<SVSignal>,
  /// All primitive instances in the module
  instances: Vec<SVPrimitive>,
  /// All input signals to the module
  inputs: Vec<SVSignal>,
  /// All output signals from the module
  outputs: Vec<SVSignal>,
  /// Returns the index of the primitive instance that drives a particular net
  driving_module: HashMap<String, usize>,
  /// Sequential and hence needs a clk
  clk: bool,
}
/// A trait for compiling Verilog code to a [Language] expression
pub trait VerilogParsing
where
  Self: Language + std::fmt::Display,
{
  /// Compile the Verilog signal `signal` in `module` into the `expr`.
  fn get_expr<'a>(
    signal: &'a str,
    module: &'a SVModule,
    expr: &mut RecExpr<Self>,
    map: &mut HashMap<&'a str, Id>,
  ) -> Result<Id, String>;

  /// Returns a mapping of the inputs to `prim` while also updating the root `map` as wel
  fn map_inputs<'a>(
    prim: &'a SVPrimitive,
    module: &'a SVModule,
    expr: &mut RecExpr<Self>,
    map: &mut HashMap<&'a str, Id>,
  ) -> Result<HashMap<&'a str, Id>, String> {
    let mut subexpr: HashMap<&'a str, Id> = HashMap::new();
    for (port, signal) in prim.inputs.iter() {
      subexpr.insert(port, Self::get_expr(signal, module, expr, map)?);
    }
    Ok(subexpr)
  }
}
impl VerilogParsing for LutLang {
  fn get_expr<'a>(
    signal: &'a str,
    module: &'a SVModule,
    expr: &mut RecExpr<LutLang>,
    map: &mut HashMap<&'a str, Id>,
  ) -> Result<Id, String> {
    if map.contains_key(signal) {
      return Ok(map[signal]);
    }

    let id = match module.get_driving_primitive(signal) {
      Ok(primitive) => {
        if primitive.is_gate() || primitive.is_lut() || primitive.is_reg() {
          // Update the mapping
          let subexpr = Self::map_inputs(primitive, module, expr, map)?;
          let logic = primitive.get_logic().unwrap();
          let ids: Vec<Result<Id, String>> = if matches!(logic, CellType::INV) {
            if let Some(a) = subexpr.get("A") {
              vec![Ok(*a)]
            } else if let Some(i) = subexpr.get("I") {
              vec![Ok(*i)]
            } else {
              vec![Err("Expected A or I as input to NOT primitive".to_string())]
            }
          } else {
            logic
              .get_input_ports()
              .iter()
              .map(|x| {
                subexpr.get(x.to_string().as_str()).cloned().ok_or(format!(
                  "Missing input {} on {} {}",
                  x, logic, primitive.name
                ))
              })
              .collect()
          };
          let mut ids = ids.into_iter().collect::<Result<Vec<Id>, String>>()?;
          match logic {
            CellType::AND | CellType::AND2 => Ok(expr.add(LutLang::And([ids[0], ids[1]]))),
            CellType::XOR | CellType::XOR2 => Ok(expr.add(LutLang::Xor([ids[0], ids[1]]))),
            CellType::NOR | CellType::NOR2 => Ok(expr.add(LutLang::Nor([ids[0], ids[1]]))),
            CellType::MUX | CellType::MUXF7 | CellType::MUXF8 | CellType::MUXF9 => {
              Ok(expr.add(LutLang::Mux([ids[0], ids[1], ids[2]])))
            }
            CellType::INV | CellType::NOT => Ok(expr.add(LutLang::Not([ids[0]]))),
            CellType::FDRE => Ok(expr.add(LutLang::Fdre([ids[0], ids[1], ids[2], ids[3]]))),
            CellType::FDSE => Ok(expr.add(LutLang::Fdse([ids[0], ids[1], ids[2], ids[3]]))),
            CellType::FDPE => Ok(expr.add(LutLang::Fdpe([ids[0], ids[1], ids[2], ids[3]]))),
            CellType::FDCE => Ok(expr.add(LutLang::Fdce([ids[0], ids[1], ids[2], ids[3]]))),
            CellType::LUT1
            | CellType::LUT2
            | CellType::LUT3
            | CellType::LUT4
            | CellType::LUT5
            | CellType::LUT6 => {
              let program = primitive
                .get_attribute("INIT")
                .ok_or(format!("LUT {signal} has no INIT attribute"))?;
              let program = init_parser(program)?;
              let mut c = vec![expr.add(LutLang::Program(program))];
              c.append(&mut ids);
              Ok(expr.add(LutLang::Lut(c.into())))
            }
            _ => Err(format!(
              "Unsupported gate primitive {} with logic {}",
              primitive.prim, logic
            )),
          }
        } else if primitive.is_assign() {
          let val = primitive.attributes.get("VAL").unwrap();
          if primitive.is_const() {
            let val = val.parse::<Logic>()?;
            if val.is_dont_care() {
              Ok(expr.add(LutLang::DC))
            } else {
              Ok(expr.add(LutLang::Const(val.unwrap())))
            }
          } else {
            Self::get_expr(val.as_str(), module, expr, map)
          }
        } else {
          Err(format!("Unsupported gate primitive {}", primitive.prim))
        }
      }
      Err(e) => {
        if module.is_an_input(signal) {
          Ok(expr.add(LutLang::Var(signal.into())))
        } else {
          Err(e)
        }
      }
    }?;

    map.insert(signal, id);
    Ok(id)
  }
}
impl SVModule {
  /// Create an empty module with name `name`
  pub fn new(name: String) -> Self {
    SVModule {
      fname: None,
      name,
      signals: vec![],
      instances: vec![],
      inputs: vec![],
      outputs: vec![],
      driving_module: HashMap::new(),
      clk: false,
    }
  }

  /// Append a list of primitive instances to the module
  fn append_insts(&mut self, insts: &mut Vec<SVPrimitive>) {
    let new_index = self.instances.len();
    for (i, inst) in insts.iter().enumerate() {
      for signal in inst.outputs.keys() {
        self.driving_module.insert(signal.clone(), new_index + i);
      }
    }
    self.instances.append(insts);
  }

  /// Append a list of inputs to the module
  fn append_inputs(&mut self, inputs: &mut Vec<SVSignal>) {
    self.inputs.append(inputs);
  }

  /// Append a list of outputs to the module
  fn append_outputs(&mut self, outputs: &mut Vec<SVSignal>) {
    self.outputs.append(outputs);
  }

  /// Append a list of net declarations to the module
  fn append_signals(&mut self, outputs: &mut Vec<SVSignal>) {
    self.signals.append(outputs);
  }

  /// Get the driving primitive for a signal
  fn get_driving_primitive<'a>(&'a self, signal: &'a str) -> Result<&'a SVPrimitive, String> {
    match self.driving_module.get(signal) {
      Some(idx) => Ok(&self.instances[*idx]),
      None => Err(format!(
        "{}: Signal {} is not driven by any primitive in {}",
        self.fname.clone().unwrap_or("".to_string()),
        signal,
        self.name
      )),
    }
  }

  /// An O(n) method to check if a net is an input to the module
  pub fn is_an_input(&self, signal: &str) -> bool {
    self.inputs.iter().any(|x| x.name == signal)
  }

  fn is_lut_prim(name: &str) -> Option<usize> {
    match CellType::from_str(name) {
      Ok(CellType::LUT1) => Some(1),
      Ok(CellType::LUT2) => Some(2),
      Ok(CellType::LUT3) => Some(3),
      Ok(CellType::LUT4) => Some(4),
      Ok(CellType::LUT5) => Some(5),
      Ok(CellType::LUT6) => Some(6),
      _ => None,
    }
  }

  /// From a parsed verilog ast, create a new module and fill it with its primitives and connections.
  /// This method only works on structural verilog.
  pub fn from_ast(ast: &sv_parser::SyntaxTree) -> Result<Self, String> {
    let mut modules = vec![];
    // Current primitive instances in current module
    let mut cur_insts: Vec<SVPrimitive> = vec![];
    // Inputs to current module
    let mut cur_inputs: Vec<SVSignal> = vec![];
    // Outputs to current module
    let mut cur_outputs: Vec<SVSignal> = vec![];
    // All declared nets in the module (including inputs and outputs)
    let mut cur_signals: Vec<SVSignal> = vec![];

    for node_event in ast.into_iter().event() {
      match node_event {
        // Hande module definitions
        NodeEvent::Enter(RefNode::ModuleDeclarationAnsi(decl)) => {
          let id = unwrap_node!(decl, ModuleIdentifier).unwrap();
          let name = get_identifier(id, ast).unwrap();
          modules.push(SVModule::new(name));
        }
        NodeEvent::Enter(RefNode::ModuleDeclarationNonansi(decl)) => {
          let id = unwrap_node!(decl, ModuleIdentifier).unwrap();
          let name = get_identifier(id, ast).unwrap();
          modules.push(SVModule::new(name));
        }
        NodeEvent::Leave(RefNode::ModuleDeclarationAnsi(_decl)) => {
          modules.last_mut().unwrap().append_insts(&mut cur_insts);
          cur_insts.clear();
          modules.last_mut().unwrap().append_inputs(&mut cur_inputs);
          cur_inputs.clear();
          modules.last_mut().unwrap().append_outputs(&mut cur_outputs);
          cur_outputs.clear();
          modules.last_mut().unwrap().append_signals(&mut cur_signals);
          cur_signals.clear();
        }
        NodeEvent::Leave(RefNode::ModuleDeclarationNonansi(_decl)) => {
          modules.last_mut().unwrap().append_insts(&mut cur_insts);
          cur_insts.clear();
          modules.last_mut().unwrap().append_inputs(&mut cur_inputs);
          cur_inputs.clear();
          modules.last_mut().unwrap().append_outputs(&mut cur_outputs);
          cur_outputs.clear();
          modules.last_mut().unwrap().append_signals(&mut cur_signals);
          cur_signals.clear();
        }

        // Handle module instantiation
        NodeEvent::Enter(RefNode::ModuleInstantiation(inst)) => {
          let id = unwrap_node!(inst, ModuleIdentifier).unwrap();
          let mod_name = get_identifier(id, ast).unwrap();
          let id = unwrap_node!(inst, InstanceIdentifier).unwrap();
          let inst_name = get_identifier(id, ast).unwrap();

          if let Some(k) = Self::is_lut_prim(&mod_name) {
            let id = unwrap_node!(inst, NamedParameterAssignment).unwrap();
            let program: u64 = match unwrap_node!(id, HexValue, UnsignedNumber) {
              Some(RefNode::HexValue(v)) => {
                let loc = v.nodes.0;
                let loc = ast.get_str(&loc).unwrap();
                match u64::from_str_radix(loc, 16) {
                  Ok(x) => x,
                  Err(_) => {
                    return Err(format!("Could not parse hex value from INIT string {loc}"));
                  }
                }
              }
              Some(RefNode::UnsignedNumber(v)) => {
                let loc = v.nodes.0;
                let loc = ast.get_str(&loc).unwrap();
                match loc.parse::<u64>() {
                  Ok(x) => x,
                  Err(_) => {
                    return Err(format!(
                      "Could not parse decimal value from INIT string {loc}"
                    ));
                  }
                }
              }
              _ => {
                return Err(format!(
                  "{LUT_ROOT} {mod_name} should have INIT value written in hexadecimal"
                ));
              }
            };
            cur_insts.push(SVPrimitive::new_lut(k, inst_name, program));
            continue;
          }

          if let Ok(p) = CellType::from_str(&mod_name) {
            cur_insts.push(SVPrimitive::new(mod_name, inst_name, p.get_num_inputs()));
            continue;
          }

          return Err(format!(
            "Expected a {LUT_ROOT} or {REG_NAME} primitive. Found primitive {mod_name} {inst:?}"
          ));
        }
        NodeEvent::Leave(RefNode::ModuleInstantiation(_inst)) => (),

        // Handle input decl
        // TODO(mrh259): Handle bitwidth. Different declaration styles will need to be handled
        NodeEvent::Enter(RefNode::InputDeclarationNet(output)) => {
          let id = unwrap_node!(output, PortIdentifier).unwrap();
          let name = get_identifier(id, ast).unwrap();
          cur_inputs.push(SVSignal::new(1, name));
        }

        NodeEvent::Leave(RefNode::InputDeclarationNet(_output)) => (),

        // Handle output decl
        // TODO(mrh259): Handle bitwidth. Different declaration styles will need to be handled
        NodeEvent::Enter(RefNode::OutputDeclarationNet(output)) => {
          let id = unwrap_node!(output, PortIdentifier).unwrap();
          let name = get_identifier(id, ast).unwrap();
          cur_outputs.push(SVSignal::new(1, name));
        }

        NodeEvent::Leave(RefNode::OutputDeclarationNet(_output)) => (),

        // Handle instance args
        NodeEvent::Enter(RefNode::NamedPortConnection(connection)) => {
          let port = unwrap_node!(connection, PortIdentifier).unwrap();
          let port_name = get_identifier(port, ast).unwrap();
          let arg = unwrap_node!(connection, Expression).unwrap();
          let arg_i = unwrap_node!(arg.clone(), HierarchicalIdentifier);

          match arg_i {
            Some(n) => {
              let arg_name = get_identifier(n, ast);
              cur_insts
                .last_mut()
                .unwrap()
                .connect_signal(port_name, arg_name.unwrap())?;
            }
            None => {
              // If we don't have a identifier, it must be a constant connection
              let arg_name = cur_insts.last().unwrap().name.clone() + port_name.as_str() + "_const";
              cur_signals.push(SVSignal::new(1, arg_name.clone()));
              cur_insts
                .last_mut()
                .unwrap()
                .connect_signal(port_name.clone(), arg_name.clone())?;

              // Create the constant
              let literal = unwrap_node!(arg, PrimaryLiteral);
              if literal.is_none() {
                return Err(format!(
                  "Expected a literal for connection on port {port_name}"
                ));
              }
              let value = parse_literal_as_logic(literal.unwrap(), ast)?;
              let const_inst =
                SVPrimitive::new_const(value, arg_name.clone(), arg_name.clone() + "_inst");

              // Insert the constant before the current instance
              cur_insts.insert(cur_insts.len() - 1, const_inst);
            }
          }
        }
        NodeEvent::Leave(RefNode::NamedPortConnection(_connection)) => (),

        // Handle wire/net decl
        NodeEvent::Enter(RefNode::NetDeclAssignment(net_decl)) => {
          let id = unwrap_node!(net_decl, NetIdentifier).unwrap();
          if unwrap_node!(net_decl, UnpackedDimension).is_some() {
            panic!("Only support 1 bit signals!");
          }
          let name = get_identifier(id, ast).unwrap();
          cur_signals.push(SVSignal::new(1, name));
        }
        NodeEvent::Leave(RefNode::NetDeclAssignment(_net_decl)) => (),

        // Handle wire assignment
        // TODO(mrh259): Refactor this branch of logic and this function in general
        NodeEvent::Enter(RefNode::NetAssignment(net_assign)) => {
          let lhs = unwrap_node!(net_assign, NetLvalue).unwrap();
          let lhs_id = unwrap_node!(lhs, Identifier).unwrap();
          let lhs_name = get_identifier(lhs_id, ast).unwrap();
          let rhs = unwrap_node!(net_assign, Expression).unwrap();
          let rhs_id = unwrap_node!(rhs, Identifier, PrimaryLiteral).unwrap();
          let assignment = unwrap_node!(net_assign, Symbol).unwrap();
          match assignment {
            RefNode::Symbol(sym) => {
              let loc = sym.nodes.0;
              let eq = ast.get_str(&loc).unwrap();
              if eq != "=" {
                return Err(format!("Expected an assignment operator, got {eq}"));
              }
            }
            _ => {
              return Err("Expected an assignment operator".to_string());
            }
          }
          if matches!(rhs_id, RefNode::Identifier(_)) {
            let rhs_name = get_identifier(rhs_id, ast).unwrap();
            cur_insts.push(SVPrimitive::new_wire(
              rhs_name.clone(),
              lhs_name.clone(),
              lhs_name + "_wire_" + &rhs_name,
            ));
          } else {
            let val = parse_literal_as_logic(rhs_id, ast)?;
            cur_insts.push(SVPrimitive::new_const(
              val,
              lhs_name.clone(),
              lhs_name + "_const_binary",
            ));
          }
        }
        NodeEvent::Leave(RefNode::NetAssignment(_net_assign)) => (),

        // The stuff we definitely don't support
        NodeEvent::Enter(RefNode::BinaryOperator(_)) => {
          return Err("Binary operators are not supported".to_string());
        }
        NodeEvent::Enter(RefNode::UnaryOperator(_)) => {
          return Err("Unary operators are not supported".to_string());
        }
        NodeEvent::Enter(RefNode::Concatenation(_)) => {
          return Err("Concatenation not supported".to_string());
        }
        NodeEvent::Enter(RefNode::AlwaysConstruct(_)) => {
          return Err("Always block not supported".to_string());
        }
        NodeEvent::Enter(RefNode::ConditionalStatement(_)) => {
          return Err("If/else block not supported".to_string());
        }
        _ => (),
      }
    }

    if modules.len() != 1 {
      return Err("Expected exactly one module".to_string());
    }

    Ok(modules.pop().unwrap())
  }

  /// Get a single [LutLang] expression for the module as a bus
  pub fn to_single_lut_expr(&self) -> Result<RecExpr<LutLang>, String> {
    if let Err(s) = self.contains_cycles() {
      return Err(format!("Cannot convert module with feedback on signal {s}"));
    }

    let mut expr: RecExpr<LutLang> = RecExpr::default();
    let mut map = HashMap::new();
    let mut outputs: Vec<Id> = vec![];
    for output in self.outputs.iter() {
      outputs.push(LutLang::get_expr(&output.name, self, &mut expr, &mut map)?);
    }
    if outputs.len() > 1 {
      expr.add(LutLang::Bus(outputs.into()));
    }
    // TODO(matth2k): Add an option to run subexpression elimination here
    Ok(expr)
  }
  fn contains_cycles_rec<'a>(
    &'a self,
    signal: &'a str,
    walk: &mut HashSet<&'a str>,
    visited: &mut HashSet<&'a str>,
  ) -> Result<(), &'a str> {
    if walk.contains(signal) {
      return Err(signal);
    }
    if visited.contains(signal) {
      return Ok(());
    }
    walk.insert(signal);
    let driving = self.get_driving_primitive(signal);
    if driving.is_err() {
      walk.remove(signal);
      return Ok(());
    }
    let driving = driving.unwrap();
    for driver in driving.inputs.values() {
      self.contains_cycles_rec(driver, walk, visited)?
    }
    walk.remove(signal);
    visited.insert(signal);
    Ok(())
  }

  /// We cannot lower verilog with cycles in it to LutLang expressions.
  /// This function returns [Ok] when there are no cycles in the module
  pub fn contains_cycles<'a>(&'a self) -> Result<(), &'a str> {
    let mut visited = HashSet::new();
    for output in self.outputs.iter() {
      let mut stack: HashSet<&'a str> = HashSet::new();
      self.contains_cycles_rec(output.get_name(), &mut stack, &mut visited)?
    }
    Ok(())
  }
}
