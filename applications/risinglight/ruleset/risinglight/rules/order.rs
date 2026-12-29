use egg::{rewrite as rw, Id, Subst};

use crate::domain::{var, EGraph, Rewrite};

#[rustfmt::skip]
pub fn order_rules() -> Vec<Rewrite> { vec![
    rw!("useless-order";
        "(order ?keys ?child)" => "?child"
        if is_orderby("?keys", "?child")
    ),
    rw!("merge-join";
        "(hashjoin ?type ?cond ?lkey ?rkey ?left ?right)" =>
        "(mergejoin ?type ?cond ?lkey ?rkey ?left ?right)"
        if is_orderby("?lkey", "?left")
        if is_orderby("?rkey", "?right")
    ),
    rw!("sort-agg";
        "(hashagg ?keys ?aggs ?child)" =>
        "(sortagg ?keys ?aggs ?child)"
        if is_orderby("?keys", "?child")
    ),
]}

/// Returns true if the plan is ordered by the keys.
fn is_orderby(keys: &str, plan: &str) -> impl Fn(&mut EGraph, Id, &Subst) -> bool {
  let keys = var(keys);
  let plan = var(plan);
  move |egraph, _, subst| {
    let keys = &egraph[subst[keys]].data.orderby;
    let plan_keys = &egraph[subst[plan]].data.orderby;
    plan_keys.starts_with(keys)
  }
}
