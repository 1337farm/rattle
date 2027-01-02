//! `WP-5g` format slice `w5g_i13`: Directed graph cycle detector over adjacency lists.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice13 { pub index: u32 }
impl FormatSlice13 { pub const fn new() -> Self { Self { index: 13 } } }
impl Default for FormatSlice13 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn has_cycle(adj: &[Vec<usize>]) -> bool {
    let n = adj.len();
    let mut state = vec![0u8; n]; // 0=unvisited, 1=visiting, 2=done
    for start in 0..n {
        if state[start] != 0 { continue; }
        let mut stack = vec![(start, 0usize)];
        state[start] = 1;
        while let Some((u, idx)) = stack.last_mut() {
            let u_val = *u;
            if *idx < adj[u_val].len() {
                let v = adj[u_val][*idx];
                *idx += 1;
                if v >= n { continue; }
                if state[v] == 1 { return true; }
                if state[v] == 0 {
                    state[v] = 1;
                    stack.push((v, 0));
                }
            } else {
                state[u_val] = 2;
                stack.pop();
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cycle_detector_distinguishes_dag_and_cycle() {
        assert!(!has_cycle(&[vec![1], vec![2], vec![]]));
        assert!(has_cycle(&[vec![1], vec![2], vec![0]]));
    }
}
