use crate::t07::MutationScore;
use crate::t08::{ArithmeticTokenMutator, MutationRunner};

pub fn eval_sample_expr(op: &str, a: i64, b: i64) -> Option<i64> {
    match op {
        "+" => a.checked_add(b),
        "-" => a.checked_sub(b),
        "==" => Some(i64::from(a == b)),
        "!=" => Some(i64::from(a != b)),
        "<" => Some(i64::from(a < b)),
        "<=" => Some(i64::from(a <= b)),
        _ => None,
    }
}

pub fn run_mutation_validation() -> MutationScore {
    let tokens = ["a", "+", "b", "-", "c", "==", "d", "<", "e"];
    MutationRunner::evaluate(&ArithmeticTokenMutator, &tokens, |m| {
        eval_sample_expr(&m.original, 2, 2) != eval_sample_expr(&m.mutated, 2, 2)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mutation_validation_achieves_100_percent_kill_rate() {
        let score = run_mutation_validation();
        assert_eq!(score, MutationScore::new(4, 4));
        assert_eq!(score.kill_rate_percent(), 100);
        assert_eq!(eval_sample_expr("?", 1, 2), None);
    }
}
