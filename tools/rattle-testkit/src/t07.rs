#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenMutant {
    pub operator_id: &'static str,
    pub token_index: usize,
    pub original: String,
    pub mutated: String,
}

pub trait Mutator {
    fn generate(&self, tokens: &[&str]) -> Vec<TokenMutant>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MutationOperator {
    pub id: &'static str,
    pub target: &'static str,
    pub replacement: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MutationScore {
    pub killed: usize,
    pub total: usize,
}

impl MutationScore {
    pub const fn new(killed: usize, total: usize) -> Self {
        Self { killed, total }
    }

    pub fn kill_rate_percent(&self) -> usize {
        if self.total == 0 {
            return 100;
        }
        let capped = if self.killed > self.total {
            self.total
        } else {
            self.killed
        };
        match capped.checked_mul(100) {
            Some(num) => num / self.total,
            None => 100,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mutation_score_bounds_and_zero_total() {
        assert_eq!(MutationScore::new(0, 0).kill_rate_percent(), 100);
        assert_eq!(MutationScore::new(0, 4).kill_rate_percent(), 0);
        assert_eq!(MutationScore::new(3, 4).kill_rate_percent(), 75);
        assert_eq!(MutationScore::new(4, 4).kill_rate_percent(), 100);
        assert_eq!(MutationScore::new(9, 4).kill_rate_percent(), 100);
    }
}
