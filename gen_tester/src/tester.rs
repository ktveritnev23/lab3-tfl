use crate::automata::DFA;
use crate::grammars::Grammar;

pub fn check_approximation(
    cfg: &Grammar, 
    dfa1: &DFA, 
    dfa2: &DFA, 
    num_tests: usize, 
    max_depth: usize
) {
    println!("Checking over-approximation: L(CFG) ⊆ L(DFA1) && L(CFG) ⊆ L(DFA2)");
    println!("Running {} random tests (max depth {})...\n", num_tests, max_depth);

    for i in 0..num_tests {
        // 1. Generate a random string from the CFG
        let word = match cfg.generate_random_word(max_depth) {
            Some(w) => w,
            None => {
                continue;
            }
        };

        let symbols: Vec<String> = word.chars().map(|c| c.to_string()).collect();

        // 2. Check acceptance in both DFAs
        let accepted_by_dfa1 = dfa1.accepts(&symbols);
        let accepted_by_dfa2 = dfa2.accepts(&symbols);

        // 3. Verify equivalence
        // If the word is valid for CFG by generation, it must be valid for both DFAs
        if   !accepted_by_dfa1 || !accepted_by_dfa2 {
            println!("❌ Counterexample found at test #{}:", i + 1);
            println!("   Word: '{}'", word);
            println!("   Accepted by CFG:    true (by generation)");
            println!("   Accepted by DFA 1 (based on LR(0) Pereira-Wright approximation):  {}", accepted_by_dfa1);
            println!("   Accepted by DFA 2 (automaton based on LL(1) NFA):  {}", accepted_by_dfa2);
            
            println!("\n   Conclusion: The DFAs are NOT an over-approximation.");
            println!("   (The intersection rejects a word that the CFG accepts).");
            return;
        }
    }

    println!("Verification passed for {} tests.", num_tests);
    println!("No counterexamples found. The DFAs likely over-approximate the CFG.");
}

