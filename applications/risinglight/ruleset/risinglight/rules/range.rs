use egg::{rewrite as rw, Id, Subst};

use crate::domain::{var, EGraph, Rewrite};

#[rustfmt::skip]
pub fn filter_scan_rule() -> Vec<Rewrite> { vec![
    // pushdown range condition to scan
    rw!("filter-scan";
        "(filter ?cond (scan ?table ?columns true))" =>
        "(scan ?table ?columns ?cond)"
        if is_primary_key_range("?cond")
    ),
    rw!("filter-scan-1";
        "(filter (and ?cond1 ?cond2) (scan ?table ?columns true))" =>
        "(filter ?cond2 (scan ?table ?columns ?cond1))"
        if is_primary_key_range("?cond1")
    ),
]}

/// Returns true if the expression is a primary key range.
fn is_primary_key_range(expr: &str) -> impl Fn(&mut EGraph, Id, &Subst) -> bool {
  let var = var(expr);
  move |egraph, _, subst| {
    let Some((column, _)) = &egraph[subst[var]].data.range else {
      return false;
    };
    if let Some(col) = egraph.analysis.catalog.get_column(column) {
      col.is_primary()
    } else {
      // handle the case that catalog is not initialized, like in test cases
      false
    }
  }
}
