use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

use crate::Grammar;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Production {
    pub lhs: String,
    pub rhs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LR0Item {
    pub production_idx: usize,
    pub dot_position: usize,
}

// Implement Ord and PartialOrd for LR0Item to use it in BTreeSet
impl Ord for LR0Item {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.production_idx
            .cmp(&other.production_idx)
            .then_with(|| self.dot_position.cmp(&other.dot_position))
    }
}

impl PartialOrd for LR0Item {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl LR0Item {
    pub fn new(production_idx: usize, dot_position: usize) -> Self {
        Self {
            production_idx,
            dot_position,
        }
    }

    pub fn is_reduce_item(&self, grammar: &Grammar) -> bool {
        let production = &grammar.productions[self.production_idx];
        self.dot_position >= production.rhs.len()
    }

    pub fn next_symbol<'a>(&self, grammar: &'a Grammar) -> Option<&'a str> {
        let production = &grammar.productions[self.production_idx];
        if self.dot_position < production.rhs.len() {
            Some(&production.rhs[self.dot_position])
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LR0State {
    pub items: BTreeSet<LR0Item>,
    pub id: usize,
}

#[derive(Debug)]
pub struct LR0CharacteristicMachine {
    pub states: Vec<LR0State>,
    pub transitions: HashMap<(usize, String), usize>, // (state_id, symbol) -> next_state_id
    pub start_state_id: usize,
}

impl LR0CharacteristicMachine {
    pub fn print_machine(&self, grammar: &Grammar) {
        println!("\nLR(0) Characteristic Machine:");
        println!("=============================");

        for state in &self.states {
            println!("\nState {}:", state.id);
            println!("Items:");
            for item in &state.items {
                println!("  {}", grammar.format_item(item));
            }

            // Print transitions from this state
            let mut transitions_from_state: Vec<_> = self
                .transitions
                .iter()
                .filter(|((source_id, _), _)| *source_id == state.id)
                .collect();

            transitions_from_state.sort_by_key(|((_, symbol), _)| symbol.clone());

            if !transitions_from_state.is_empty() {
                println!("Transitions:");
                for ((_, symbol), target_id) in transitions_from_state {
                    println!("  on {} -> state {}", symbol, target_id);
                }
            }

            // Check if this is a reduce state
            let reduce_items: Vec<_> = state
                .items
                .iter()
                .filter(|item| item.is_reduce_item(grammar))
                .collect();

            if !reduce_items.is_empty() {
                println!("Reduce actions:");
                for item in reduce_items {
                    let production = &grammar.productions[item.production_idx];
                    let rhs_stringify = if production.rhs.is_empty() {
                        "ε".to_string()
                    } else {
                        production.rhs.join(" ")
                    };
                    println!("  reduce by {} -> {}", production.lhs, rhs_stringify);
                }
            }
        }

        println!("\nTotal states: {}", self.states.len());
        println!("Start state: {}", self.start_state_id);
    }

    pub fn to_graphviz(&self, grammar: &Grammar) -> String {
        let mut dot = String::new();

        let used_font = "Times New Roman";
        // Graph Header
        dot.push_str("digraph LR0_Automaton {\n");
        dot.push_str("  rankdir=LR;\n");
        dot.push_str(&format!(
            "  node [shape=box, fontname=\"{}\", fontsize=10];\n",
            used_font
        ));
        dot.push_str(&format!(
            "  edge [fontname=\"{}\", fontsize=10];\n",
            used_font
        ));

        // Define Nodes (States)
        for state in &self.states {
            dot.push_str(&format!("  {} [label=\"", state.id));

            // Format items: use \\l for left-aligned newlines in Graphviz
            let items_str: Vec<String> = state
                .items
                .iter()
                .map(|item| {
                    // Escape double quotes if they appear in grammar symbols
                    grammar.format_item(item).replace("\"", "\\\"")
                })
                .collect();

            dot.push_str(&items_str.join("\\l"));
            dot.push_str("\\l\"];\n"); // Final newline for alignment
        }

        // Define Edges (Transitions)
        for ((source_id, symbol), target_id) in &self.transitions {
            let safe_symbol = symbol.replace("\"", "\\\"");
            dot.push_str(&format!(
                "  {} -> {} [label=\"{}\"]; \n",
                source_id, target_id, safe_symbol
            ));
        }

        dot.push_str("}\n");
        dot
    }

    // Prints the transition table of the LR(0) Machine (Split States)
    pub fn print_transition_table(&self, grammar: &Grammar) {
        println!("\nDeterministic Transition Table (LR(0) States):");
        println!("================================================");

        // Sort terminals for consistent column order
        let mut terminals: Vec<_> = grammar.terminals.iter().cloned().collect();
        terminals.sort();

        print!("State |");
        for t in &terminals {
            print!(" {:^5} |", t);
        }
        println!();
        println!("{:-<}", "-".repeat(7 + terminals.len() * 8));

        // Rows
        for state in &self.states {
            print!("{:^5} |", state.id);

            for t in &terminals {
                match self.transitions.get(&(state.id, t.clone())) {
                    Some(next_id) => print!(" {:^5} |", next_id),
                    None => print!(" {:^5} |", "-"),
                }
            }
            println!();
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NFAState {
    pub item: LR0Item,
    pub left_context: Vec<String>,
}

#[derive(Debug, Default)]
pub struct NFA {
    pub alphabet: HashSet<String>,
    pub epsilon_transitions: HashMap<usize, Vec<usize>>,
    pub transitions: HashMap<(usize, String), Vec<usize>>,
    pub start_state: usize,
    pub accept_states: HashSet<usize>,
    // For debugging: map state IDs to their corresponding LR0Items
    pub state_info: HashMap<usize, NFAState>,
}

impl NFA {
    pub fn from_lr0_machine(grammar: &Grammar, machine: &LR0CharacteristicMachine) -> Self {
        let mut nfa = NFA {
            alphabet: grammar.terminals.clone(),
            ..Default::default()
        };

        // Create states for all LR(0) items
        let mut item_to_state_id = HashMap::new();

        // First, collect all unique LR(0) items from all states
        let mut all_items = BTreeSet::new();
        for state in &machine.states {
            for item in &state.items {
                all_items.insert(item.clone());
            }
        }

        // Create a state for each unique LR(0) item
        for item in all_items.iter() {
            let state_id = nfa.add_state(item.clone(), Vec::new());
            item_to_state_id.insert(item.clone(), state_id);
        }

        // Add transitions
        for item in all_items.iter() {
            let current_state_id = *item_to_state_id.get(item).unwrap();

            // Check if this is a reduce item
            if item.is_reduce_item(grammar) {
                let production = &grammar.productions[item.production_idx];
                let nonterminal = &production.lhs;

                // Find all items that have a dot before this nonterminal
                for from_item in all_items.iter() {
                    if let Some(next_symbol) = from_item.next_symbol(grammar) {
                        if next_symbol == nonterminal {
                            // Create an epsilon transition to the item with the dot advanced
                            let advanced_item =
                                LR0Item::new(from_item.production_idx, from_item.dot_position + 1);
                            if let Some(&to_state_id) = item_to_state_id.get(&advanced_item) {
                                nfa.add_epsilon_transition(current_state_id, to_state_id);
                            }
                        }
                    }
                }

                // If this is the start production and it's reduced, mark as accept state
                if item.production_idx == 0 {
                    nfa.accept_states.insert(current_state_id);
                }
            } else {
                // Not a reduce item, check the symbol after the dot
                if let Some(next_symbol) = item.next_symbol(grammar) {
                    if grammar.terminals.contains(next_symbol) {
                        // Terminal transition
                        let new_item = LR0Item::new(item.production_idx, item.dot_position + 1);
                        if let Some(&next_state_id) = item_to_state_id.get(&new_item) {
                            nfa.add_transition(
                                current_state_id,
                                next_symbol.to_string(),
                                next_state_id,
                            );
                        }
                    } else if grammar.nonterminals.contains(next_symbol) {
                        // Nonterminal transition: epsilon transitions to all productions of that nonterminal
                        for (prod_idx, production) in grammar.productions.iter().enumerate() {
                            if production.lhs == *next_symbol {
                                let new_item = LR0Item::new(prod_idx, 0);
                                if let Some(&next_state_id) = item_to_state_id.get(&new_item) {
                                    nfa.add_epsilon_transition(current_state_id, next_state_id);
                                }
                            }
                        }
                    }
                }
            }
        }
        let start_item = LR0Item::new(0, 0);
        nfa.start_state = *item_to_state_id.get(&start_item).unwrap();

        nfa
    }

    pub fn add_state(&mut self, item: LR0Item, left_context: Vec<String>) -> usize {
        let new_state = NFAState {
            item: item.clone(),
            left_context: left_context,
        };

        // Check if state already exists
        for (&id, state) in &self.state_info {
            if state.item == new_state.item && state.left_context == new_state.left_context {
                return id;
            }
        }

        let new_id = self.state_info.len();
        self.state_info.insert(new_id, new_state);
        new_id
    }

    pub fn add_epsilon_transition(&mut self, from: usize, to: usize) {
        if from == to {
            return; // Avoid self loops on epsilon
        }
        self.epsilon_transitions.entry(from).or_default().push(to);
    }

    pub fn add_transition(&mut self, from: usize, symbol: String, to: usize) {
        self.transitions.entry((from, symbol)).or_default().push(to);
    }

    pub fn epsilon_closure(&self, states: &HashSet<usize>) -> HashSet<usize> {
        let mut closure = states.clone();
        let mut stack: Vec<usize> = states.iter().cloned().collect();

        while let Some(state) = stack.pop() {
            if let Some(transitions) = self.epsilon_transitions.get(&state) {
                for &next_state in transitions {
                    if !closure.contains(&next_state) {
                        closure.insert(next_state);
                        stack.push(next_state);
                    }
                }
            }
        }

        closure
    }

    pub fn accepts(&self, input: &[String]) -> bool {
        let mut current_states = HashSet::new();
        current_states.insert(self.start_state);
        current_states = self.epsilon_closure(&current_states);

        for symbol in input {
            let mut next_states = HashSet::new();

            for &state in &current_states {
                if let Some(transitions) = self.transitions.get(&(state, symbol.clone())) {
                    for &next_state in transitions {
                        next_states.insert(next_state);
                    }
                }
            }

            current_states = self.epsilon_closure(&next_states);
        }

        !current_states.is_disjoint(&self.accept_states)
    }

   /*  pub fn to_graphviz(&self, grammar: &Grammar) -> String {
        let mut dot = String::new();
        dot.push_str("digraph NFA {\n");
        dot.push_str("  rankdir=LR;\n");
        dot.push_str("  node [shape=circle, fontname=\"Times New Roman\"];\n");

        // Add states
        for (&state_id, state) in &self.state_info {
            let label = grammar.format_item(&state.item).replace("\"", "\\\"");
            if self.accept_states.contains(&state_id) {
                dot.push_str(&format!(
                    "  s{} [label=\"{}\", shape=doublecircle];\n",
                    state_id, label
                ));
            } else {
                dot.push_str(&format!("  s{} [label=\"{}\"];\n", state_id, label));
            }
        }

        // Add transitions
        for ((from, symbol), to_states) in &self.transitions {
            let safe_symbol = symbol.replace("\"", "\\\"");
            for &to in to_states {
                dot.push_str(&format!(
                    "  s{} -> s{} [label=\"{}\"];\n",
                    from, to, safe_symbol
                ));
            }
        }

        // Add epsilon transitions
        for (from, to_states) in &self.epsilon_transitions {
            for &to in to_states {
                dot.push_str(&format!(
                    "  s{} -> s{} [style=dashed, label=\"ε\"];\n",
                    from, to
                ));
            }
        }

        // Mark start state
        dot.push_str("  start [shape=none, label=\"\"];\n");
        dot.push_str(&format!("  start -> s{};\n", self.start_state));

        dot.push_str("}\n");
        dot
    }
 */

  pub fn to_graphviz(&self, grammar: &Grammar) -> String {
        let mut dot = String::new();
        let used_font = "Times New Roman";
        
        // Graph Header
        dot.push_str("digraph NFA {\n");
        dot.push_str("  rankdir=LR;\n"); // Left to Right graph
        dot.push_str(&format!("  node [fontname=\"{}\", fontsize=10];\n", used_font));
        dot.push_str(&format!("  edge [fontname=\"{}\", fontsize=10];\n", used_font));
        
        // Compute distance from start state using BFS (considering both regular and epsilon transitions)
        let mut distances: HashMap<usize, usize> = HashMap::new();
        let mut queue = VecDeque::new();
        distances.insert(self.start_state, 0);
        queue.push_back(self.start_state);
        
        while let Some(state_id) = queue.pop_front() {
            let current_distance = distances[&state_id];
            
            // Process regular transitions
            for ((source_id, _), targets) in &self.transitions {
                if *source_id == state_id {
                    for &target_id in targets {
                        if !distances.contains_key(&target_id) {
                            distances.insert(target_id, current_distance + 1);
                            queue.push_back(target_id);
                        }
                    }
                }
            }
            
            // Process epsilon transitions
            if let Some(targets) = self.epsilon_transitions.get(&state_id) {
                for &target_id in targets {
                    if !distances.contains_key(&target_id) {
                        distances.insert(target_id, current_distance);
                        queue.push_back(target_id);
                    }
                }
            }
        }
        
        // Sort states by distance, then by ID
        let mut sorted_states: Vec<_> = self.state_info.keys().cloned().collect();
        sorted_states.sort_by(|a, b| {
            let dist_a = distances.get(a).unwrap_or(&usize::MAX);
            let dist_b = distances.get(b).unwrap_or(&usize::MAX);
            dist_a.cmp(dist_b).then_with(|| a.cmp(b))
        });

        // Create mapping from state ID to visual name
        let mut state_names = HashMap::new();
        state_names.insert(self.start_state, "S".to_string()); // Start state is "S"

        let mut next_number = 1;
        for &state_id in &sorted_states {
            if state_id == self.start_state {
                continue;
            }

            state_names.insert(state_id, next_number.to_string());
            next_number += 1;
        }
        
        // Create mapping from state ID to visual name (numbers starting from 1)
        /* let mut state_names = HashMap::new();
        let mut next_number = 1;
        for &state_id in &sorted_states {
            state_names.insert(state_id, next_number.to_string());
            next_number += 1;
        } */
        
        // Define Nodes (States) with proper ordering and naming
        for &state_id in &sorted_states {
            let name = state_names[&state_id].clone();
            let shape = if self.accept_states.contains(&state_id) {
                "doublecircle" 
            } else {
                "circle"
            };
            
            dot.push_str(&format!("  {} [shape={}, label=\"{}\"];\n", name, shape, name));
        }
        
        // Define Edges (Transitions) using new state names
        let mut trans_vec: Vec<_> = self.transitions.iter().collect();
        trans_vec.sort_by_key(|((from, symbol), _)| (*from, symbol.clone()));
        
        for ((source_id, symbol), targets) in trans_vec {
            let source_name = state_names[source_id].clone();

            for &target_id in targets {
                if let Some(target_name) = state_names.get(&target_id) {
                    dot.push_str(&format!(
                        "  {} -> {} [label=\"{}\"];\n",
                        source_name, target_name, symbol
                    ));
                }
            }
        }
        
        // Define epsilon transitions
        let mut eps_vec: Vec<_> = self.epsilon_transitions.iter().collect();
        eps_vec.sort_by_key(|(from, _)| *from);
        
        for (source_id, targets) in eps_vec {
            let source_name = state_names[source_id].clone();
            
            for &target_id in targets {
                if let Some(target_name) = state_names.get(&target_id) {
                    dot.push_str(&format!(
                        "  {} -> {} [style=dashed, label=\"ε\"];\n",
                        source_name, target_name
                    ));
                }
            }
        }
        
        // Mark start state with an invisible node
        dot.push_str("  start [shape=none, label=\"\"];\n");
        dot.push_str(&format!("  start -> {};\n", state_names[&self.start_state]));
        
        dot.push_str("}\n");
        dot
    }

    pub fn remove_epsilon_transitions(&self) -> NFA {
        let mut new_nfa = NFA {
            alphabet: self.alphabet.clone(),
            ..Default::default()
        };

        // Create the same states in the new NFA
        for (&state_id, state) in &self.state_info {
            new_nfa.state_info.insert(state_id, state.clone());
        }

        // Compute epsilon closure for each state
        let mut epsilon_closures = HashMap::new();
        for state_id in self.state_info.keys() {
            let closure = self.epsilon_closure(&[*state_id].into_iter().collect());
            epsilon_closures.insert(*state_id, closure);
        }

        // Create transitions without epsilon
        for (&state_id, closure) in &epsilon_closures {
            for symbol in &self.alphabet {
                let mut target_states = HashSet::new();

                // For each state in the epsilon closure, find where the symbol leads
                for &closure_state in closure {
                    if let Some(targets) = self.transitions.get(&(closure_state, symbol.clone())) {
                        for &target in targets {
                            // Get the epsilon closure of the target state
                            if let Some(target_closure) = epsilon_closures.get(&target) {
                                for &tc_state in target_closure {
                                    target_states.insert(tc_state);
                                }
                            }
                        }
                    }
                }

                // Add transitions to all target states
                for &target_state in &target_states {
                    new_nfa.add_transition(state_id, symbol.clone(), target_state);
                }
            }
        }

        // Determine new accept states - any state whose epsilon closure contains an accept state
        for (&state_id, closure) in &epsilon_closures {
            if closure.iter().any(|s| self.accept_states.contains(s)) {
                new_nfa.accept_states.insert(state_id);
            }
        }

        new_nfa.start_state = self.start_state;
        new_nfa
    }

    pub fn remove_unreachable_states(&self) -> NFA {
        // Find all reachable states using BFS from the start state
        let mut reachable_states = HashSet::new();
        let mut worklist = VecDeque::new();

        reachable_states.insert(self.start_state);
        worklist.push_back(self.start_state);

        while let Some(state) = worklist.pop_front() {
            // Process normal transitions
            for symbol in &self.alphabet {
                if let Some(targets) = self.transitions.get(&(state, symbol.clone())) {
                    for &target in targets {
                        if !reachable_states.contains(&target) {
                            reachable_states.insert(target);
                            worklist.push_back(target);
                        }
                    }
                }
            }

            // Process epsilon transitions (if any remain)
            if let Some(eps_targets) = self.epsilon_transitions.get(&state) {
                for &target in eps_targets {
                    if !reachable_states.contains(&target) {
                        reachable_states.insert(target);
                        worklist.push_back(target);
                    }
                }
            }
        }

        // Create a new NFA with only reachable states
        let mut new_nfa = NFA {
            alphabet: self.alphabet.clone(),
            ..Default::default()
        };

        // Map old state IDs to new state IDs
        let mut state_id_map = HashMap::new();

        // Add reachable states to the new NFA
        for &old_state_id in &reachable_states {
            let new_state_id = new_nfa.state_info.len();
            state_id_map.insert(old_state_id, new_state_id);

            // Copy state info if it exists
            if let Some(state) = self.state_info.get(&old_state_id) {
                new_nfa.state_info.insert(new_state_id, state.clone());
            }
        }

        // Update start state (should always be reachable)
        new_nfa.start_state = *state_id_map.get(&self.start_state).unwrap_or(&0);

        // Add transitions between reachable states
        for ((from, symbol), targets) in &self.transitions {
            if let Some(&new_from) = state_id_map.get(from) {
                for &to in targets {
                    if let Some(&new_to) = state_id_map.get(&to) {
                        new_nfa.add_transition(new_from, symbol.clone(), new_to);
                    }
                }
            }
        }

        // Add epsilon transitions between reachable states (if any remain)
        for (from, targets) in &self.epsilon_transitions {
            if let Some(&new_from) = state_id_map.get(from) {
                for &to in targets {
                    if let Some(&new_to) = state_id_map.get(&to) {
                        new_nfa.add_epsilon_transition(new_from, new_to);
                    }
                }
            }
        }

        // Update accept states - only keep those that are reachable
        for &old_accept_state in &self.accept_states {
            if let Some(&new_accept_state) = state_id_map.get(&old_accept_state) {
                new_nfa.accept_states.insert(new_accept_state);
            }
        }

        new_nfa
    }

    // Add this method to print the NFA without epsilon transitions
    pub fn print_nfa(&self, grammar: &Grammar) {
        println!("\nNFA States:");
        for (&state_id, state) in &self.state_info {
            let item_str = grammar.format_item(&state.item);
            let accept_marker = if self.accept_states.contains(&state_id) {
                "*"
            } else {
                ""
            };
            println!("State {}{}: {}", state_id, accept_marker, item_str);
            if !state.left_context.is_empty() {
                println!("  Left context: {}", state.left_context.join(" "));
            }
        }

        println!("\nTransitions:");
        let mut trans_vec: Vec<_> = self.transitions.iter().collect();
        trans_vec.sort_by_key(|((from, symbol), _)| (*from, symbol.clone()));
        for ((from, symbol), to_states) in trans_vec {
            for to in to_states {
                println!("  {} --{}--> {}", from, symbol, to);
            }
        }

        println!("\nAccept states: {:?}", self.accept_states);
        println!("Start state: {}", self.start_state);
    }
}

#[derive(Debug, Default)]
pub struct DFA {
    pub alphabet: HashSet<String>,
    pub transitions: HashMap<(usize, String), usize>,
    pub start_state: usize,
    pub accept_states: HashSet<usize>,
    // For debugging: map state IDs to sets of NFA states they represent
    pub state_info: HashMap<usize, HashSet<usize>>,
}

impl DFA {
    pub fn from_nfa(nfa: &NFA) -> Self {
        let mut dfa = DFA {
            alphabet: nfa.alphabet.clone(),
            ..Default::default()
        };

        // Map from sorted vector of NFA states to DFA state ID
        let mut state_map = HashMap::new();
        let mut worklist = VecDeque::new();

        // Helper function to get a hashable representation of a state set
        let get_state_key = |states: &HashSet<usize>| -> Vec<usize> {
            let mut vec: Vec<usize> = states.iter().cloned().collect();
            vec.sort();
            vec
        };

        // Start state is the NFA start state (epsilon transitions already removed)
        let start_set: HashSet<usize> = [nfa.start_state].into_iter().collect();
        let start_key = get_state_key(&start_set);
        let start_id = dfa.add_state(start_set.clone());
        state_map.insert(start_key, start_id);
        worklist.push_back(start_set);
        dfa.start_state = start_id;

        while let Some(current_set) = worklist.pop_front() {
            let current_id = *state_map.get(&get_state_key(&current_set)).unwrap();

            // Check if this state should be accepting
            if current_set.iter().any(|s| nfa.accept_states.contains(s)) {
                dfa.accept_states.insert(current_id);
            }

            // For each symbol, compute the next set of states
            for symbol in &nfa.alphabet {
                let mut next_set = HashSet::new();

                for &nfa_state in &current_set {
                    if let Some(targets) = nfa.transitions.get(&(nfa_state, symbol.clone())) {
                        next_set.extend(targets.iter().cloned());
                    }
                }

                if !next_set.is_empty() {
                    // Get or create a DFA state for this set
                    let next_key = get_state_key(&next_set);
                    let next_id = if let Some(&id) = state_map.get(&next_key) {
                        id
                    } else {
                        let id = dfa.add_state(next_set.clone());
                        state_map.insert(next_key.clone(), id);
                        worklist.push_back(next_set.clone());
                        id
                    };

                    dfa.add_transition(current_id, symbol.clone(), next_id);
                }
            }
        }

        dfa
    }

    pub fn add_state(&mut self, nfa_states: HashSet<usize>) -> usize {
        let new_id = self.state_info.len();
        self.state_info.insert(new_id, nfa_states);
        new_id
    }

    pub fn add_transition(&mut self, from: usize, symbol: String, to: usize) {
        self.transitions.insert((from, symbol), to);
    }

    pub fn print_dfa(&self) {
        println!("\nDFA States:");
        for (&state_id, nfa_states) in &self.state_info {
            let accept_marker = if self.accept_states.contains(&state_id) {
                "*"
            } else {
                ""
            };
            let states_str = nfa_states
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            println!("State {}{}: [{}]", state_id, accept_marker, states_str);
        }

        println!("\nTransitions:");
        let mut trans_vec: Vec<_> = self.transitions.iter().collect();
        trans_vec.sort_by_key(|((from, symbol), _)| (*from, symbol.clone()));
        for ((from, symbol), to) in trans_vec {
            println!("  {} --{}--> {}", from, symbol, to);
        }

        println!("\nAccept states: {:?}", self.accept_states);
        println!("Start state: {}", self.start_state);
    }

    pub fn to_graphviz(&self) -> String {
        let mut dot = String::new();
        dot.push_str("digraph DFA {\n");
        dot.push_str("  rankdir=LR;\n");
        dot.push_str("  node [shape=circle, fontname=\"Times New Roman\"];\n");

        // Compute distance from start state using BFS
        let mut distances: HashMap<usize, usize> = HashMap::new();
        let mut queue = VecDeque::new();
        distances.insert(self.start_state, 0);
        queue.push_back(self.start_state);

        while let Some(state) = queue.pop_front() {
            let current_distance = distances[&state];
            for symbol in &self.alphabet {
                if let Some(&next_state) = self.transitions.get(&(state, symbol.clone())) {
                    if !distances.contains_key(&next_state) {
                        distances.insert(next_state, current_distance + 1);
                        queue.push_back(next_state);
                    }
                }
            }
        }

        // Sort states by distance, then by ID
        let mut sorted_states: Vec<_> = self.state_info.keys().cloned().collect();
        sorted_states.sort_by(|a, b| {
            let dist_a = distances.get(a).unwrap_or(&usize::MAX);
            let dist_b = distances.get(b).unwrap_or(&usize::MAX);
            dist_a.cmp(dist_b).then_with(|| a.cmp(b))
        });

        // Create mapping from state ID to visual name
        let mut state_names = HashMap::new();
        state_names.insert(self.start_state, "S".to_string()); // Start state is "S"

        let mut next_number = 1;
        for &state_id in &sorted_states {
            if state_id == self.start_state {
                continue;
            }

            state_names.insert(state_id, next_number.to_string());
            next_number += 1;
        }

        // Add states with proper ordering
        for &state_id in &sorted_states {
            let name = state_names[&state_id].clone();
            if self.accept_states.contains(&state_id) {
                dot.push_str(&format!(
                    "  {} [shape=doublecircle, label=\"{}\"];\n",
                    name, name
                ));
            } else {
                dot.push_str(&format!("  {} [label=\"{}\"];\n", name, name));
            }
        }

        // Add transitions using the new names
        let mut transitions: Vec<_> = self.transitions.iter().collect();
        // Sort transitions for consistent output
        transitions.sort_by_key(|((from, symbol), _)| (*from, symbol.clone()));

        for ((from, symbol), to) in transitions {
            let from_name = state_names[from].clone();
            let to_name = state_names[to].clone();
            dot.push_str(&format!(
                "  {} -> {} [label=\"{}\"];\n",
                from_name, to_name, symbol
            ));
        }

        // Mark start state with an invisible node
        dot.push_str("  start [shape=none, label=\"\"];\n");
        dot.push_str(&format!("  start -> {};\n", state_names[&self.start_state]));

        dot.push_str("}\n");
        dot
    }

    pub fn accepts(&self, input: &[String]) -> bool {
        let mut current_state = self.start_state;

        for symbol in input {
            if let Some(&next_state) = self.transitions.get(&(current_state, symbol.clone())) {
                current_state = next_state;
            } else {
                return false; // No transition for this symbol
            }
        }

        self.accept_states.contains(&current_state)
    }

    pub fn minimize(&self) -> Self {
        // Get all states
        let all_states: HashSet<usize> = self.state_info.keys().cloned().collect();

        // Initial partition: accepting states and non-accepting states
        let mut partition = vec![
            self.accept_states.clone(),
            &all_states - &self.accept_states,
        ];

        // Remove empty sets
        partition.retain(|set| !set.is_empty());

        let mut changed = true;
        while changed {
            changed = false;
            let mut new_partition = Vec::new();

            for current_set in &partition {
                // Group states by their behavior
                let mut groups: HashMap<Vec<Option<usize>>, HashSet<usize>> = HashMap::new();

                for &state in current_set {
                    // Get the behavior signature for this state
                    let mut signature = Vec::new();
                    for symbol in &self.alphabet {
                        let next_state = self.transitions.get(&(state, symbol.clone())).cloned();

                        // Find which set in the current partition the next state belongs to
                        let mut set_index = None;
                        for (i, set) in partition.iter().enumerate() {
                            if let Some(ns) = next_state {
                                if set.contains(&ns) {
                                    set_index = Some(i);
                                    break;
                                }
                            }
                        }
                        signature.push(set_index);
                    }

                    groups.entry(signature).or_default().insert(state);
                }

                // If we split the set, mark that we changed
                if groups.len() > 1 {
                    changed = true;
                }

                // Add all groups to the new partition
                for (_, group) in groups {
                    new_partition.push(group);
                }
            }

            partition = new_partition;
        }
        // Create the minimized DFA
        let mut minimized_dfa = DFA {
            alphabet: self.alphabet.clone(),
            ..Default::default()
        };

        // Map old states to new states
        let mut old_to_new = HashMap::new();
        let mut representative_states = HashMap::new();

        for (i, set) in partition.iter().enumerate() {
            // Create a new state for this equivalence class
            let new_state_id = minimized_dfa.add_state(set.clone());

            // Store a representative state for debugging
            if let Some(&representative) = set.iter().next() {
                representative_states.insert(new_state_id, representative);
            }

            // Set as accepting if any state in the set was accepting
            if set.iter().any(|s| self.accept_states.contains(s)) {
                minimized_dfa.accept_states.insert(new_state_id);
            }

            // Map all old states to this new state
            for &old_state in set {
                old_to_new.insert(old_state, new_state_id);
            }
        }

        // Set start state
        minimized_dfa.start_state = *old_to_new.get(&self.start_state).unwrap();

        // Add transitions
        for ((from, symbol), to) in &self.transitions {
            let new_from = old_to_new[from];
            let new_to = old_to_new[to];
            minimized_dfa.add_transition(new_from, symbol.clone(), new_to);
        }

        // Representative NFA states (for debugging)
        let mut simplified_state_info = HashMap::new();
        for (&state_id, &representative) in &representative_states {
            if let Some(nfa_states) = self.state_info.get(&representative) {
                simplified_state_info.insert(state_id, nfa_states.clone());
            }
        }
        minimized_dfa.state_info = simplified_state_info;

        minimized_dfa
    }
}
