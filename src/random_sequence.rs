// Define the random sequence - Purpose: The SplitMix64 method, so that a seed means the same everywhere
pub struct RandomSequence {
    // Field with the state - Purpose: Advanced on every draw
    state: u64,
}

// Implement the sequence - Purpose: Three small operations
impl RandomSequence {
    // Define a function called random_sequence_new with a seed - Purpose: Start the sequence
    pub fn random_sequence_new(seed: u64) -> Self {
        // Return the start - Purpose: The seed is the state
        RandomSequence { state: seed }
    }

    // Define a function called random_sequence_below with a bound - Purpose: Draw a number from zero up to the bound
    pub fn random_sequence_below(&mut self, bound: usize) -> usize {
        // Advance the state - Purpose: The fixed SplitMix64 step
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        // Mix the first time - Purpose: Spread the bits
        let z = (self.state ^ (self.state >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        // Mix the second time - Purpose: Spread them further
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        // Reduce to the bound - Purpose: A zero bound gives zero
        ((z ^ (z >> 31)) % (bound.max(1) as u64)) as usize
    }

    // Define a function called random_sequence_shuffle with a list - Purpose: Reorder it in place
    pub fn random_sequence_shuffle<T>(&mut self, items: &mut [T]) {
        // Loop block: swap from the back - Purpose: The Fisher-Yates method
        for i in (1..items.len()).rev() {
            // Swap with an earlier or same place - Purpose: Uniform enough for test questions
            items.swap(i, self.random_sequence_below(i + 1));
        }
    }
}
