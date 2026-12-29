#!/bin/bash
# Slice hgl71964/rmcts src/ into schedulers/mcts-geb/src/.
# Usage: rmcts-split.sh <rmcts checkout root> <schedulers/mcts-geb root>
set -euo pipefail

up="$1"
sch="$2"
src="${up}/src"

extract() { # $1 start, $2 end, $3 file
  local n
  n=$(sed -n "$1,$2p" "$3" | awk 'END{print NR}')
  if [[ "$2" == '$' ]]; then
    [[ "$n" -gt 0 ]] || {
      echo "extract $1,\$ $3: got 0 lines" >&2
      exit 1
    }
  else
    [[ "$n" -eq $(($2 - $1 + 1)) ]] || {
      echo "extract $1,$2 $3: got $n lines, want $(($2 - $1 + 1))" >&2
      exit 1
    }
  fi
  sed -n "$1,$2p" "$3"
}

# Line ranges in rmcts@0b81ace src/:
#   lib.rs:1..end          the seven module declarations
#   eg_env.rs:1..end       EgraphEnv, the egg-side Env impl
#   node.rs:1..end         Node, the tree node
#   pool_manager.rs:1..end PoolManager over the sim workers
#   run.rs:1..end          run_mcts entry point
#   workers.rs:1..end      the simulation workers
#   env.rs:1..154          Env trait and Ckpt
#   tree.rs:1..487         Tree, the MCTS search
#
# main.rs is not emitted: lib.rs does not declare it and Cargo.toml declares no
# [[bin]], so upstream's binary never compiles here.

mkdir -p "${sch}/src"

# -- verbatim modules ----------------------------------------------------------
for f in lib eg_env node pool_manager run workers; do
  extract 1 '$' "${src}/${f}.rs" >"${sch}/src/${f}.rs"
done

# -- env.rs / tree.rs ----------------------------------------------------------
# Upstream's trailing #[cfg(test)] modules are dropped.
extract 1 154 "${src}/env.rs" >"${sch}/src/env.rs"
extract 1 487 "${src}/tree.rs" >"${sch}/src/tree.rs"

# -- Cargo.toml ----------------------------------------------------------------
# [dev-dependencies] (lines 14-end) served upstream's tests/ and this slice's
# dropped test modules; nothing left references them.
extract 1 13 "${up}/Cargo.toml" >"${sch}/Cargo.toml"
