mod automata;

use crate::automata::{DFA, NFA};

mod grammars;

use crate::grammars::Grammar;

mod tester;

use crate::tester::check_approximation;

// Helper function to process the full NFA pipeline
fn process_nfa_pipeline(g: &Grammar, nfa: NFA, prefix: &str, skip: bool) -> DFA {
    let dfa: DFA;
    if !skip {
        // Step 1: Remove epsilon transitions
        println!("\nRemoving epsilon transitions from {} NFA...", prefix);
        let nfa_without_epsilons = nfa.remove_epsilon_transitions();

        // Step 2: Remove unreachable states
        println!("Removing unreachable states from {} NFA...", prefix);
        let trimmed_nfa = nfa_without_epsilons.remove_unreachable_states();

        // Step 3: Determinize the NFA to create a DFA
        println!("Determinizing {} NFA to create a DFA...", prefix);
        dfa = DFA::from_nfa(&trimmed_nfa);
    } else {
        // LL(1) machines don't have all of those above
        // so we can start from here

        println!("Determinizing {} NFA to create a DFA...", prefix);
        dfa = DFA::from_nfa(&nfa);
    }

    // Step 4: Minimize the DFA
    println!("Minimizing {} DFA...", prefix);
    let minimized_dfa = dfa.minimize();

    // Write minimized DFA to DOT file
    let dot_output = minimized_dfa.to_graphviz();
    let filename = format!("{}_minimized_dfa.dot", prefix);
    match std::fs::write(&filename, dot_output) {
        Ok(_) => println!(
            "{} minimized DFA DOT source written to '{}'.",
            prefix.to_uppercase(),
            filename
        ),
        Err(e) => eprintln!(
            "Error writing {} minimized DFA DOT file: {}",
            prefix.to_uppercase(),
            e
        ),
    }
    println!("Visualize with: dot -Tpng {} -o {}.png", filename, prefix);

    minimized_dfa
}

fn main() {
    let grammar_string = "files/cfg.txt";

    let mut g = match Grammar::read_cfg(&grammar_string) {
        Ok(cfg) => cfg,
        Err(msg) => panic!("Failed to read file: {}", msg),
    };

    println!("Original Grammar:");
    g.print_cfg();
    g.augment();

    // Build LR(0) machine and NFA
    let machine = g.build_canonical_collection();

    println!("\nBuilding NFA from LR(0) machine...");
    let lr0_nfa = NFA::from_lr0_machine(&g, &machine);

    // Build LL(1) NFA directly
    println!("\nBuilding LL(1) NFA directly from grammar...");
    let ll1_nfa = g.build_ll1_nfa();

    // Write LR(0) machine to DOT file
    let dot_output = machine.to_graphviz(&g);
    match std::fs::write("lr0_machine.dot", dot_output) {
        Ok(_) => println!("\nLR(0) machine DOT source written to 'lr0.dot'."),
        Err(e) => eprintln!("Error writing LR(0) DOT file: {}", e),
    }
    println!("Visualize with: dot -Tpng lr0_machine.dot -o lr0_machine.png");
    // Write LL(1) machine to DOT file
    let dot_output = ll1_nfa.to_graphviz(&g);
    match std::fs::write("ll1_nfa.dot", dot_output) {
        Ok(_) => println!("\nLL(1) machine DOT source written to 'lr0.dot'."),
        Err(e) => eprintln!("Error writing LL(1) DOT file: {}", e),
    }
    println!("Visualize with: dot -Tpng ll1_nfa.dot -o ll1_nfa.png");

    // Complete pipeline for both NFAs
    let dfa1 = process_nfa_pipeline(&g, lr0_nfa, "LR(0)", false);
    let dfa2 = process_nfa_pipeline(&g, ll1_nfa, "LL(1)", true);

    // Checks both approximations for 1000 strings (maximum 50 expansions)
    check_approximation(&g, &dfa1, &dfa2, 1000, 50);
}


