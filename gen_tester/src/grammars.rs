use crate::automata::{
    LR0CharacteristicMachine, LR0Item, LR0State, NFA, Production,
};

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

use std::io::{BufRead, BufReader};

use std::path::Path;

use std::fs::File;

use rand::prelude::IndexedRandom;

pub struct Grammar {
    pub productions: Vec<Production>,
    pub start_symbol: String,
    pub terminals: HashSet<String>,
    pub nonterminals: HashSet<String>,
}

impl Grammar {
    pub fn read_cfg(filename: &str) -> Result<Self, String> {
        let path = Path::new(filename);
        let file = match File::open(&path) {
            Ok(f) => f,
            Err(e) => return Err(format!("Error opening file '{filename}': {e}")),
        };

        let reader = BufReader::new(file);
        let mut productions: Vec<Production> = Vec::new();
        let mut start_symbol = String::new();
        let mut terminals = HashSet::new();
        let mut nonterminals = HashSet::new();

        for (index, line) in reader.lines().enumerate() {
            let line = match line {
                Ok(l) => l,
                Err(e) => {
                    eprintln!("Error reading line {}: {}", index, e);
                    continue;
                }
            };

            let trim_line = line.trim();
            if trim_line.is_empty() {
                continue;
            }

            let parts: Vec<&str> = trim_line.split("->").collect();
            if parts.len() != 2 {
                eprintln!("Skipping malformed line (missing '->'): {}", trim_line);
                continue;
            }

            let lhs = parts[0].trim().to_string();
            nonterminals.insert(lhs.clone());

            let rhs_str = parts[1].trim();

            if index == 0 {
                start_symbol = lhs.clone();
            }

            let epsilon_synonyms = ["", "ε", r"\varepsilon", "epsilon"];

            let rhs: Vec<String> = if rhs_str.is_empty() || epsilon_synonyms.contains(&rhs_str) {
                Vec::new()
            } else {
                rhs_str.split_whitespace().map(|s| s.to_string()).collect()
            };

            for symbol in &rhs {
                terminals.insert(symbol.clone());
            }

            productions.push(Production { lhs, rhs });
        }

        terminals.retain(|x| !nonterminals.contains(x));

        Ok(Grammar {
            productions,
            start_symbol,
            terminals,
            nonterminals,
        })
    }

    pub fn print_cfg(&self) {
        println!("Set of non-terminal symbols:");
        for nt in &self.nonterminals {
            println!("{}", nt);
        }
        println!("Set of terminal symbols:");
        for nt in &self.terminals {
            println!("{}", nt);
        }
        println!("Start symbol: {}", &self.start_symbol);
        println!("Productions:");
        for (i, prod) in self.productions.iter().enumerate() {
            let rhs_stringify = if prod.rhs.is_empty() {
                "ε".to_string()
            } else {
                prod.rhs.join(" ")
            };
            println!("{}. {} -> {}", i, prod.lhs, rhs_stringify);
        }
    }

    pub fn augment(&mut self) {
        let aug = self.start_symbol.clone() + "'";
        self.productions.insert(
            0,
            Production {
                lhs: aug.clone(),
                rhs: vec![self.start_symbol.clone()],
            },
        );
        self.nonterminals.insert(aug.clone());
        self.start_symbol = aug;
    }

    // Compute closure of a set of LR(0) items
    pub fn closure(&self, items: &BTreeSet<LR0Item>) -> BTreeSet<LR0Item> {
        let mut closure_set = items.clone();
        let mut worklist: VecDeque<LR0Item> = items.iter().cloned().collect();

        while let Some(item) = worklist.pop_front() {
            if let Some(next_symbol) = item.next_symbol(self) {
                if self.nonterminals.contains(next_symbol) {
                    // Find all productions with this nonterminal as LHS
                    for (prod_idx, production) in self.productions.iter().enumerate() {
                        if production.lhs == *next_symbol {
                            let new_item = LR0Item::new(prod_idx, 0);
                            if !closure_set.contains(&new_item) {
                                closure_set.insert(new_item.clone());
                                worklist.push_back(new_item);
                            }
                        }
                    }
                }
            }
        }

        closure_set
    }

    // Compute goto from a state for a given symbol
    pub fn goto(&self, state: &LR0State, symbol: &str) -> BTreeSet<LR0Item> {
        let mut moved_items = BTreeSet::new();

        for item in &state.items {
            if let Some(next_sym) = item.next_symbol(self) {
                if next_sym == symbol {
                    moved_items.insert(LR0Item::new(item.production_idx, item.dot_position + 1));
                }
            }
        }

        self.closure(&moved_items)
    }

    // Build the canonical collection of LR(0) items
    pub fn build_canonical_collection(&self) -> LR0CharacteristicMachine {
        let mut states = Vec::new();
        let mut transitions = HashMap::new();

        // Create initial state: closure of {[S' -> .S]}
        let initial_items = {
            let mut set = BTreeSet::new();
            set.insert(LR0Item::new(0, 0)); // First production is S' -> S after augmentation
            self.closure(&set)
        };

        let mut state_id_counter = 0;
        let start_state = LR0State {
            items: initial_items.clone(),
            id: state_id_counter,
        };
        states.push(start_state);

        let mut state_map = HashMap::new();
        state_map.insert(initial_items, state_id_counter);

        let mut worklist = VecDeque::new();
        worklist.push_back(state_id_counter);
        state_id_counter += 1;

        // All symbols in the grammar
        let all_symbols: HashSet<String> = self
            .terminals
            .iter()
            .chain(self.nonterminals.iter())
            .cloned()
            .collect();

        while let Some(current_state_id) = worklist.pop_front() {
            let computed_transitions: Vec<(String, BTreeSet<LR0Item>)> = {
                let current_state = &states[current_state_id];
                let mut results = Vec::new();

                for symbol in &all_symbols {
                    let goto_set = self.goto(current_state, symbol);

                    if !goto_set.is_empty() {
                        results.push((symbol.clone(), goto_set));
                    }
                }
                results
            }; 

            for (symbol, goto_set) in computed_transitions {
                if let Some(&existing_state_id) = state_map.get(&goto_set) {
                    // State already exists
                    transitions.insert((current_state_id, symbol), existing_state_id);
                } else {
                    // Create new state
                    let new_state = LR0State {
                        items: goto_set.clone(),
                        id: state_id_counter,
                    };
                    states.push(new_state);
                    transitions.insert((current_state_id, symbol), state_id_counter);
                    state_map.insert(goto_set, state_id_counter);
                    worklist.push_back(state_id_counter);
                    state_id_counter += 1;
                }
            }
        }

        LR0CharacteristicMachine {
            states,
            transitions,
            start_state_id: 0,
        }
    }

    // Helper function to print LR(0) items in a readable format
    pub fn format_item(&self, item: &LR0Item) -> String {
        let production = &self.productions[item.production_idx];
        let mut rhs_with_dot = Vec::new();

        for (i, symbol) in production.rhs.iter().enumerate() {
            if i == item.dot_position {
                rhs_with_dot.push("•".to_string());
            }
            rhs_with_dot.push(symbol.clone());
        }

        if item.dot_position >= production.rhs.len() {
            rhs_with_dot.push("•".to_string());
        }

        if rhs_with_dot.is_empty() {
            format!("{} → •", production.lhs)
        } else {
            format!("{} → {}", production.lhs, rhs_with_dot.join(" "))
        }
    }

    // Limit deep recursion
    const MAX_ITERATIONS: usize = 1000;
    // Build LL(1) NFA with proper linearization of terminal symbols
    pub fn build_ll1_nfa(&self) -> NFA {
        let mut nfa = NFA {
            alphabet: self.terminals.clone(),
            ..Default::default()
        };

        // Step 1: Linearize the grammar - assign unique indices to each terminal occurrence
        let (linearized_productions, terminal_map) = self.linearize_grammar();

        // Step 2: Compute FIRST and LAST sets for linearized grammar
        let first_sets = self.compute_first_sets_linearized(&linearized_productions);

        let last_sets = self.compute_last_sets_linearized(&linearized_productions, &first_sets);

        // Step 3: Compute FOLLOW pairs for linearized grammar
        let follow_pairs =
            self.compute_follow_pairs(&linearized_productions, &first_sets, &last_sets);

        println!("Firsts: {:?}", first_sets);
        println!("Lasts: {:?}", last_sets);
        println!("Follows: {:?}", follow_pairs);

        // Step 4: Create states for all symbols that appear in any set or pair
        let mut position_to_state = HashMap::new();

        // Create a start state
        let start_state_id = nfa.add_state(LR0Item::new(0, 0), vec!["START".to_string()]);
        nfa.start_state = start_state_id;
        position_to_state.insert("START".to_string(), start_state_id);

        // Collect all symbols that need states
        let mut all_symbols = HashSet::new();

        // Add symbols from terminal_map
        for symbol in terminal_map.keys() {
            all_symbols.insert(symbol.clone());
        }

        // Add symbols from FIRST sets
        for set in first_sets.values() {
            for symbol in set {
                if symbol != "ε" {
                    all_symbols.insert(symbol.clone());
                }
            }
        }

        // Add symbols from LAST sets
        for set in last_sets.values() {
            for symbol in set {
                if symbol != "ε" {
                    all_symbols.insert(symbol.clone());
                }
            }
        }

        // Add symbols from FOLLOW pairs
        for (from, to) in &follow_pairs {
            all_symbols.insert(from.clone());
            all_symbols.insert(to.clone());
        }

        // Create states for each symbol
        for symbol in &all_symbols {
            if !position_to_state.contains_key(symbol) {
                let state_id = nfa.add_state(LR0Item::new(0, 0), vec![symbol.clone()]);
                position_to_state.insert(symbol.clone(), state_id);
            }
        }

        // Step 5: Add transitions from start state to FIRST set terminals
        let start_symbol = &self.start_symbol;
        if let Some(start_first) = first_sets.get(start_symbol) {
            for terminal in start_first {
                if terminal != "ε" && position_to_state.contains_key(terminal) {
                    let from_state = *position_to_state.get("START").unwrap();
                    let to_state = *position_to_state.get(terminal).unwrap();

                    if let Some(original_symbol) = terminal_map.get(terminal) {
                        nfa.add_transition(from_state, original_symbol.clone(), to_state);
                    } else if self.terminals.contains(terminal) {
                        // Handle terminals that weren't linearized but appear in FIRST sets
                        nfa.add_transition(from_state, terminal.clone(), to_state);
                    }
                }
            }
        }

        // Step 6: Add transitions for FOLLOW pairs
        for (from_symbol, to_symbol) in &follow_pairs {
            if position_to_state.contains_key(from_symbol)
                && position_to_state.contains_key(to_symbol)
            {
                let from_state = *position_to_state.get(from_symbol).unwrap();
                let to_state = *position_to_state.get(to_symbol).unwrap();

                if let Some(original_symbol) = terminal_map.get(to_symbol) {
                    nfa.add_transition(from_state, original_symbol.clone(), to_state);
                } else if self.terminals.contains(to_symbol) {
                    // Handle terminals that weren't linearized but appear in FOLLOW pairs
                    nfa.add_transition(from_state, to_symbol.clone(), to_state);
                }
            }
        }

        // Step 7: Determine accept states based on LAST sets of start symbol
        if let Some(start_last) = last_sets.get(start_symbol) {
            for terminal in start_last {
                if terminal != "ε" && position_to_state.contains_key(terminal) {
                    let state_id = *position_to_state.get(terminal).unwrap();
                    nfa.accept_states.insert(state_id);
                }
            }

            // Handle epsilon case - if start symbol can derive epsilon, start state is accepting
            if let Some(start_first) = first_sets.get(start_symbol) {
                if start_first.contains("ε") {
                    nfa.accept_states.insert(start_state_id);
                }
            }
        }

        // Special case: If there are no accept states but the grammar can derive epsilon,
        // make the start state accepting
        if nfa.accept_states.is_empty() {
            if let Some(start_first) = first_sets.get(start_symbol) {
                if start_first.contains("ε") {
                    nfa.accept_states.insert(start_state_id);
                }
            }
        }

        nfa
    }

    // Linearize the grammar by assigning unique indices to each terminal occurrence
    pub fn linearize_grammar(&self) -> (Vec<Production>, HashMap<String, String>) {
        let mut linearized_productions = Vec::new();
        let mut terminal_map = HashMap::new(); // Maps t1, t2, ... to original terminals
        let mut terminal_counter = 1;

        for production in &self.productions {
            let mut new_rhs = Vec::new();

            for symbol in &production.rhs {
                if self.terminals.contains(symbol) {
                    let linearized_terminal = format!("t{}", terminal_counter);
                    terminal_map.insert(linearized_terminal.clone(), symbol.clone());
                    new_rhs.push(linearized_terminal);
                    terminal_counter += 1;
                } else {
                    new_rhs.push(symbol.clone());
                }
            }

            linearized_productions.push(Production {
                lhs: production.lhs.clone(),
                rhs: new_rhs,
            });
        }

        (linearized_productions, terminal_map)
    }

    pub fn compute_first_sets_linearized(
        &self,
        productions: &Vec<Production>,
    ) -> HashMap<String, HashSet<String>> {
        let mut first_sets = HashMap::new();

        // Initialize for nonterminals
        for nonterminal in &self.nonterminals {
            first_sets.insert(nonterminal.clone(), HashSet::new());
        }

        // Fixed-point iteration
        let mut changed = true;
        let mut iteration = 0;
        while changed && iteration < Self::MAX_ITERATIONS {
            changed = false;
            iteration += 1;

            for production in productions {
                let lhs = &production.lhs;

                // Get the current size of the FIRST set for LHS
                let before_size = first_sets.entry(lhs.clone()).or_default().len();

                if production.rhs.is_empty() {
                    // Epsilon production
                    first_sets
                        .entry(lhs.clone())
                        .or_default()
                        .insert("ε".to_string());
                    continue;
                }

                let mut all_derive_epsilon = true;
                for symbol in &production.rhs {
                    if symbol.starts_with('t') {
                        // Linearized terminal
                        first_sets
                            .entry(lhs.clone())
                            .or_default()
                            .insert(symbol.clone());
                        all_derive_epsilon = false;
                        break;
                    } else if self.nonterminals.contains(symbol) {
                        // Clone the FIRST set for this nonterminal to avoid borrowing issues
                        let symbol_first = first_sets.get(symbol).cloned().unwrap_or_default();

                        // Add non-epsilon symbols to the LHS FIRST set
                        for terminal in &symbol_first {
                            if terminal != "ε" {
                                first_sets
                                    .entry(lhs.clone())
                                    .or_default()
                                    .insert(terminal.clone());
                            }
                        }

                        if symbol_first.contains("ε") {
                            // Continue to next symbol
                        } else {
                            all_derive_epsilon = false;
                            break;
                        }
                    } else {
                        all_derive_epsilon = false;
                        break;
                    }
                }

                if all_derive_epsilon {
                    first_sets
                        .entry(lhs.clone())
                        .or_default()
                        .insert("ε".to_string());
                }

                // Check if changes occurred AFTER modifications
                let after_size = first_sets.entry(lhs.clone()).or_default().len();
                if after_size > before_size {
                    changed = true;
                }
            }
        }

        if iteration >= Self::MAX_ITERATIONS {
            println!(
                "WARNING: FIRST set computation reached maximum iterations ({})",
                Self::MAX_ITERATIONS
            );
        }

        first_sets
    }

    pub fn compute_follow_pairs(
        &self,
        productions: &Vec<Production>,
        first_sets: &HashMap<String, HashSet<String>>,
        last_sets: &HashMap<String, HashSet<String>>,
    ) -> Vec<(String, String)> {
    let mut follow_pairs = HashSet::new();

    // Precompute nullable nonterminals
    let nullable: HashSet<String> = first_sets
        .iter()
        .filter_map(|(nt, first)| {
            if self.nonterminals.contains(nt) && first.contains("ε") {
                Some(nt.clone())
            } else {
                None
            }
        })
        .collect();

    // Process each production
    for production in productions {
        let rhs = &production.rhs;
        
        // For each position in the production
        for i in 0..rhs.len() {
            let current = &rhs[i];
            
            // Look ahead to find the next non-nullable symbol
            let mut j = i + 1;
            let mut following_terminals = HashSet::new();
            
            // Skip over nullable nonterminals
            while j < rhs.len() {
                let next = &rhs[j];
                
                if next.starts_with('t') {
                    // Found a terminal symbol
                    following_terminals.insert(next.clone());
                    break;
                } else if self.nonterminals.contains(next) {
                    // Found a nonterminal
                    if let Some(first_set) = first_sets.get(next) {
                        for terminal in first_set {
                            if terminal.starts_with('t') {
                                following_terminals.insert(terminal.clone());
                            }
                        }
                    }
                    
                    // If this nonterminal is nullable, continue looking
                    if nullable.contains(next) {
                        j += 1;
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
            
            // Add follow pairs based on what can follow the current symbol
            if !following_terminals.is_empty() {
                if current.starts_with('t') {
                    // Current symbol is a terminal - can be followed by any following terminal
                    for terminal in &following_terminals {
                        follow_pairs.insert((current.clone(), terminal.clone()));
                    }
                } else if self.nonterminals.contains(current) {
                    // Current symbol is a nonterminal - LAST set can be followed by any following terminal
                    if let Some(last_set) = last_sets.get(current) {
                        for last_terminal in last_set {
                            if last_terminal.starts_with('t') {
                                for terminal in &following_terminals {
                                    follow_pairs.insert((last_terminal.clone(), terminal.clone()));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    follow_pairs.into_iter().collect()
    }


    pub fn compute_last_sets_linearized(
        &self,
        productions: &Vec<Production>,
        first_sets: &HashMap<String, HashSet<String>>,
    ) -> HashMap<String, HashSet<String>> {
        let mut last_sets = HashMap::new();

        // Initialize LAST sets for nonterminals
        for nonterminal in &self.nonterminals {
            last_sets.insert(nonterminal.clone(), HashSet::new());
        }

        // Fixed-point iteration
        let mut changed = true;
        let mut iteration = 0;

        while changed && iteration < Self::MAX_ITERATIONS {
            changed = false;
            iteration += 1;

            for production in productions {
                let lhs = &production.lhs;
                let rhs = &production.rhs;

                if rhs.is_empty() {
                    continue; // Epsilon production doesn't contribute to LAST
                }

                // Store current size before modifications
                let before_size = last_sets.entry(lhs.clone()).or_default().len();

                // Start from the end of the production and work backwards
                let mut position = rhs.len() - 1;
                let mut all_derive_epsilon = true;

                while position > 0 && all_derive_epsilon {
                    let symbol = &rhs[position];

                    if symbol.starts_with('t') {
                        // Linearized terminal
                        // Terminal can't derive epsilon
                        last_sets
                            .entry(lhs.clone())
                            .or_default()
                            .insert(symbol.clone());
                        all_derive_epsilon = false;
                        break;
                    } else if self.nonterminals.contains(symbol) {
                        let symbol_last = last_sets.get(symbol).cloned().unwrap_or_default();
                        // Get the LAST set for this nonterminal
                        for terminal in &symbol_last {
                            last_sets
                                .entry(lhs.clone())
                                .or_default()
                                .insert(terminal.clone());
                        }

                        // Check if this nonterminal can derive epsilon
                        if let Some(symbol_first) = first_sets.get(symbol) {
                            if !symbol_first.contains("ε") {
                                all_derive_epsilon = false;
                            }
                        } else {
                            all_derive_epsilon = false;
                        }
                    }

                    if all_derive_epsilon {
                        position -= 1;
                    }
                }

                // Handle the first symbol separately
                if all_derive_epsilon {
                    let first_symbol = &rhs[0];

                    if first_symbol.starts_with('t') {
                        // Linearized terminal
                        last_sets
                            .entry(lhs.clone())
                            .or_default()
                            .insert(first_symbol.clone());
                    } else if self.nonterminals.contains(first_symbol) {
                        let symbol_last = last_sets.get(first_symbol).cloned().unwrap_or_default();
                        //if let Some(symbol_last) = last_sets.get(first_symbol) {
                        for terminal in &symbol_last {
                            last_sets
                                .entry(lhs.clone())
                                .or_default()
                                .insert(terminal.clone());
                        }
                        //}
                    }
                }

                // Check if changes occurred
                let after_size = last_sets.entry(lhs.clone()).or_default().len();
                if after_size > before_size {
                    changed = true;
                }
            }
        }

        if iteration >= Self::MAX_ITERATIONS {
            println!(
                "WARNING: LAST set computation reached maximum iterations ({})",
                Self::MAX_ITERATIONS
            );
        }

        last_sets
    }

    pub fn generate_random_word(&self, max_depth: usize) -> Option<String> {
        let mut rng = rand::rng();

        // Internal recursive function to expand symbols
        fn expand(
            symbol: &str,
            grammar: &Grammar,
            depth: usize,
            max_depth: usize,
            rng: &mut rand::rngs::ThreadRng,
        ) -> Option<String> {
            if depth > max_depth {
                return None;
            }

            // If symbol is not a non-terminal, it is a terminal (base case)
            if !grammar.nonterminals.contains(symbol) {
                return Some(symbol.to_string());
            }

            // Find all productions for the current LHS (symbol)
            let applicable_productions: Vec<_> = grammar
                .productions
                .iter()
                .filter(|p| p.lhs == symbol)
                .collect();

            if applicable_productions.is_empty() {
                return None;
            }

            // Pick a random production
            let production = applicable_productions.choose(rng)?;

            let mut result = String::new();
            // Expand all symbols in the RHS of the chosen production
            for s in &production.rhs {
                match expand(s, grammar, depth + 1, max_depth, rng) {
                    Some(expanded_part) => result.push_str(&expanded_part),
                    None => return None, // Propagate failure up the recursion
                }
            }
            Some(result)
        }

        expand(&self.start_symbol, self, 0, max_depth, &mut rng)
    }
}
