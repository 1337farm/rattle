use crate::t07::{MutationOperator, MutationScore, Mutator, TokenMutant};

#[derive(Debug, Default, Clone, Copy)]
pub struct ArithmeticTokenMutator;

impl Mutator for ArithmeticTokenMutator {
    fn generate(&self, tokens: &[&str]) -> Vec<TokenMutant> {
        let mut out = Vec::new();
        for (idx, &tok) in tokens.iter().enumerate() {
            let repl = match tok {
                "+" => Some(("-", "OP_ADD_TO_SUB")),
                "-" => Some(("+", "OP_SUB_TO_ADD")),
                "==" => Some(("!=", "OP_EQ_TO_NE")),
                "<" => Some(("<=", "OP_LT_TO_LE")),
                _ => None,
            };
            if let Some((mutated, op)) = repl {
                out.push(TokenMutant {
                    operator_id: op,
                    token_index: idx,
                    original: tok.to_string(),
                    mutated: mutated.to_string(),
                });
            }
        }
        out
    }
}

pub const EXTENDED_OPERATORS: [MutationOperator; 16] = [
    MutationOperator { id: "OP_ADD_TO_SUB", target: "+", replacement: "-" },
    MutationOperator { id: "OP_SUB_TO_ADD", target: "-", replacement: "+" },
    MutationOperator { id: "OP_EQ_TO_NE", target: "==", replacement: "!=" },
    MutationOperator { id: "OP_LT_TO_LE", target: "<", replacement: "<=" },
    MutationOperator { id: "OP_MUL_TO_DIV", target: "*", replacement: "/" },
    MutationOperator { id: "OP_DIV_TO_MUL", target: "/", replacement: "*" },
    MutationOperator { id: "OP_NE_TO_EQ", target: "!=", replacement: "==" },
    MutationOperator { id: "OP_LE_TO_LT", target: "<=", replacement: "<" },
    MutationOperator { id: "OP_GT_TO_GE", target: ">", replacement: ">=" },
    MutationOperator { id: "OP_GE_TO_GT", target: ">=", replacement: ">" },
    MutationOperator { id: "OP_AND_TO_OR", target: "&&", replacement: "||" },
    MutationOperator { id: "OP_OR_TO_AND", target: "||", replacement: "&&" },
    MutationOperator { id: "OP_TRUE_TO_FALSE", target: "true", replacement: "false" },
    MutationOperator { id: "OP_FALSE_TO_TRUE", target: "false", replacement: "true" },
    MutationOperator { id: "OP_ZERO_TO_ONE", target: "0", replacement: "1" },
    MutationOperator { id: "OP_ONE_TO_ZERO", target: "1", replacement: "0" },
];

#[derive(Debug, Default, Clone, Copy)]
pub struct CatalogTokenMutator;

impl Mutator for CatalogTokenMutator {
    fn generate(&self, tokens: &[&str]) -> Vec<TokenMutant> {
        let mut out = Vec::new();
        for (idx, &tok) in tokens.iter().enumerate() {
            for op in &EXTENDED_OPERATORS {
                if tok == op.target {
                    out.push(TokenMutant {
                        operator_id: op.id,
                        token_index: idx,
                        original: tok.to_string(),
                        mutated: op.replacement.to_string(),
                    });
                }
            }
        }
        out
    }
}

/// Candidate B (Zero-Alloc Token Mutator): borrows slices directly with 0 String allocations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenMutantRef<'a> {
    pub operator_id: &'static str,
    pub token_index: usize,
    pub original: &'a str,
    pub mutated: &'static str,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct SliceTokenMutator;

impl SliceTokenMutator {
    pub fn generate_into<'a>(&self, tokens: &[&'a str], out: &mut Vec<TokenMutantRef<'a>>) {
        out.clear();
        for (idx, &tok) in tokens.iter().enumerate() {
            let repl = match tok {
                "+" => Some(("-", "OP_ADD_TO_SUB")),
                "-" => Some(("+", "OP_SUB_TO_ADD")),
                "==" => Some(("!=", "OP_EQ_TO_NE")),
                "<" => Some(("<=", "OP_LT_TO_LE")),
                _ => None,
            };
            if let Some((mutated, op)) = repl {
                out.push(TokenMutantRef {
                    operator_id: op,
                    token_index: idx,
                    original: tok,
                    mutated,
                });
            }
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct MutationRunner;

impl MutationRunner {
    pub fn evaluate<M: Mutator, F: Fn(&TokenMutant) -> bool>(
        mutator: &M,
        tokens: &[&str],
        is_killed: F,
    ) -> MutationScore {
        let mutants = mutator.generate(tokens);
        let killed = mutants.iter().filter(|m| is_killed(m)).count();
        MutationScore::new(killed, mutants.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidate_a_and_b_token_mutators_identical() {
        let tokens = ["let", "x", "=", "a", "+", "b", "-", "c", "==", "d", "<", "e"];
        let a = ArithmeticTokenMutator.generate(&tokens);
        let mut b = Vec::new();
        SliceTokenMutator.generate_into(&tokens, &mut b);
        assert_eq!(a.len(), b.len());
        for (ma, mb) in a.iter().zip(b.iter()) {
            assert_eq!(ma.operator_id, mb.operator_id);
            assert_eq!(ma.token_index, mb.token_index);
            assert_eq!(ma.original.as_str(), mb.original);
            assert_eq!(ma.mutated.as_str(), mb.mutated);
        }
        SliceTokenMutator.generate_into(&["noop"], &mut b);
        assert!(b.is_empty());
    }

    #[test]
    fn catalog_mutator_and_runner() {
        let tokens = ["true", "&&", "0", "*", "1"];
        let score = MutationRunner::evaluate(&CatalogTokenMutator, &tokens, |_| true);
        assert_eq!(score, MutationScore::new(5, 5));
        assert_eq!(score.kill_rate_percent(), 100);
    }
}
