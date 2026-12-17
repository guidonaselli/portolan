//! Layered left-to-right layout for the small neighbourhood graph: longest-path ranks, barycentre ordering, then a relaxation of the vertical positions.
use std::collections::HashMap;

pub struct Placed {
    /// centre of the node
    pub x: f32,
    pub y: f32,
}

pub struct Params {
    pub node_w: f32,
    pub node_h: f32,
    pub node_sep: f32,
    pub rank_sep: f32,
}

/// `edges` go from what comes first (left) to what follows. Returns one position per node, in the same order.
pub fn layered(n: usize, edges: &[(usize, usize)], p: &Params) -> Vec<Placed> {
    let mut rank = vec![0usize; n];
    // longest path with a bounded number of passes: a cycle stops growing instead of looping
    for _ in 0..n {
        let mut changed = false;
        for &(a, b) in edges {
            if a != b && rank[b] < rank[a] + 1 && rank[a] + 1 < n {
                rank[b] = rank[a] + 1;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let ranks = rank.iter().copied().max().unwrap_or(0) + 1;
    let mut layers: Vec<Vec<usize>> = vec![vec![]; ranks];
    for (i, &r) in rank.iter().enumerate() {
        layers[r].push(i);
    }
    let mut neigh: Vec<Vec<usize>> = vec![vec![]; n];
    for &(a, b) in edges {
        neigh[a].push(b);
        neigh[b].push(a);
    }
    let mut order = vec![0.0f32; n];
    for l in &layers {
        for (k, &i) in l.iter().enumerate() {
            order[i] = k as f32;
        }
    }
    for pass in 0..6 {
        let layer_ids: Vec<usize> = if pass % 2 == 0 { (1..ranks).collect() } else { (0..ranks.saturating_sub(1)).rev().collect() };
        for r in layer_ids {
            let want = if pass % 2 == 0 { r.wrapping_sub(1) } else { r + 1 };
            let mut keyed: Vec<(f32, usize)> = layers[r]
                .iter()
                .map(|&i| {
                    let ns: Vec<f32> = neigh[i].iter().filter(|&&j| rank[j] == want).map(|&j| order[j]).collect();
                    (if ns.is_empty() { order[i] } else { ns.iter().sum::<f32>() / ns.len() as f32 }, i)
                })
                .collect();
            keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            for (k, (_, i)) in keyed.iter().enumerate() {
                order[*i] = k as f32;
            }
            layers[r] = keyed.into_iter().map(|(_, i)| i).collect();
        }
    }
    let step = p.node_h + p.node_sep;
    let mut y = vec![0.0f32; n];
    for l in &layers {
        let h = (l.len() as f32 - 1.0) * step;
        for (k, &i) in l.iter().enumerate() {
            y[i] = k as f32 * step - h / 2.0;
        }
    }
    // pull each node toward the mean of its neighbours, then push apart what overlaps
    for _ in 0..8 {
        for l in &layers {
            for &i in l {
                if !neigh[i].is_empty() {
                    let m = neigh[i].iter().map(|&j| y[j]).sum::<f32>() / neigh[i].len() as f32;
                    y[i] = (y[i] + m) / 2.0;
                }
            }
            for k in 1..l.len() {
                let (a, b) = (l[k - 1], l[k]);
                if y[b] - y[a] < step {
                    let push = (step - (y[b] - y[a])) / 2.0;
                    y[a] -= push;
                    y[b] += push;
                }
            }
            for k in 1..l.len() {
                let (a, b) = (l[k - 1], l[k]);
                if y[b] - y[a] < step {
                    y[b] = y[a] + step;
                }
            }
        }
    }
    let by: HashMap<usize, f32> = y.iter().copied().enumerate().collect();
    (0..n).map(|i| Placed { x: rank[i] as f32 * (p.node_w + p.rank_sep), y: by[&i] }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: Params = Params { node_w: 176.0, node_h: 100.0, node_sep: 34.0, rank_sep: 110.0 };

    #[test]
    fn what_comes_first_sits_left_of_what_follows() {
        let pos = layered(4, &[(0, 1), (1, 2), (0, 3)], &P);
        assert!(pos[0].x < pos[1].x && pos[1].x < pos[2].x && pos[0].x < pos[3].x);
    }

    #[test]
    fn nodes_in_one_rank_never_overlap() {
        let edges: Vec<(usize, usize)> = (1..9).map(|i| (0, i)).collect();
        let pos = layered(9, &edges, &P);
        let mut ys: Vec<f32> = (1..9).map(|i| pos[i].y).collect();
        ys.sort_by(f32::total_cmp);
        assert!(ys.windows(2).all(|w| w[1] - w[0] >= 134.0 - 0.01));
    }

    #[test]
    fn a_cycle_terminates() {
        assert_eq!(layered(3, &[(0, 1), (1, 2), (2, 0)], &P).len(), 3);
        assert_eq!(layered(0, &[], &P).len(), 0);
    }
}
