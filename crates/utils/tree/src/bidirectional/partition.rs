use crate::{Id, Secondary};
use std::fmt::{self, Debug};
use std::ops::Index;

/// A bidirectional key ↔ group index, rebuilt in bulk.
///
/// `key -> group` is O(1); `group -> keys` returns a contiguous slice in
/// insertion order, also O(1). Rebuilding is O(n) with no comparisons and no
/// allocation after the first warm frame.
///
/// Use this when the whole assignment is derived from some source each pass
/// (a tree walk, a query, a scene graph). For scattered O(1) mutation between
/// reads, see [`super::Buckets`].
pub struct Partition<K: Id, V: Id> {
    of: Secondary<K, V>,
    input: Vec<K>,
    output: Vec<K>,
    /// Per-group counts during fill, then write cursors during scatter.
    cursors: Vec<u32>,
    /// CSR offsets: group `g` is `output[starts[g]..starts[g + 1]]`.
    starts: Vec<u32>,
}

impl<K: Id, G: Id> Partition<K, G> {
    /// Discards the current contents and refills from `fill`.
    pub fn reindex(&mut self, fill: impl FnOnce(&mut Sink<'_, K, G>)) {
        self.of.clear();
        self.input.clear();
        self.cursors.clear();
        self.starts.clear();

        fill(&mut Sink {
            of: &mut self.of,
            input: &mut self.input,
            cursors: &mut self.cursors,
        });

        // Exclusive prefix sum; `cursors` becomes per-group write heads.
        self.starts.reserve(self.cursors.len() + 1);
        let mut total = 0;
        for count in &mut self.cursors {
            let start = total;
            total += *count;
            *count = start;
            self.starts.push(start);
        }
        self.starts.push(total);

        // Scatter. Cursors only move forward, so within a group the keys keep
        // the order they were pushed in.
        self.output.clear();
        self.output.resize(total as usize, K::null());
        for &key in &self.input {
            let Some(&group) = self.of.get(key) else {
                continue;
            };
            let cursor = &mut self.cursors[group.into()];
            self.output[*cursor as usize] = key;
            *cursor += 1;
        }
    }

    /// Convenience for when the source is already an iterator.
    pub fn rebuild_from(&mut self, pairs: impl IntoIterator<Item = (K, G)>) {
        self.reindex(|sink| {
            for (key, group) in pairs {
                sink.push(key, group);
            }
        });
    }

    /// O(1).
    pub fn get(&self, key: K) -> Option<&G> {
        self.of.get(key)
    }

    /// O(1). Empty slice for unknown or empty groups.
    pub fn get_related(&self, group: G) -> &[K] {
        let g = group.into();
        match (self.starts.get(g), self.starts.get(g + 1)) {
            (Some(&start), Some(&end)) => &self.output[start as usize..end as usize],
            _ => &[],
        }
    }

    /// Non-empty groups, ascending.
    pub fn iter(&self) -> impl Iterator<Item = (G, &[K])> + '_ {
        self.starts
            .windows(2)
            .enumerate()
            .filter(|(_, w)| w[0] != w[1])
            .map(|(g, w)| (G::from(g), &self.output[w[0] as usize..w[1] as usize]))
    }

    pub fn len(&self) -> usize {
        self.output.len()
    }

    /// Every key, groups ascending, push order within each group.
    ///
    /// This is the flat form the groups were laid out into — one contiguous
    /// walk, no per-group indirection.
    pub fn as_slice(&self) -> &[K] {
        &self.output
    }
    pub fn is_empty(&self) -> bool {
        self.output.is_empty()
    }

    pub fn count(&self) -> usize {
        self.starts.len().saturating_sub(1)
    }
}

impl<K: Id, G: Id> Index<K> for Partition<K, G> {
    type Output = G;

    #[inline]
    fn index(&self, key: K) -> &Self::Output {
        &self.of[key]
    }
}

// Hand-written rather than derived: the derives would demand `K: Default`
// / `K: Clone` / `K: Debug` on the *key* types, which an `Id` is under no
// obligation to be beyond what `Id` already guarantees (`Copy`).
impl<K: Id, G: Id> Default for Partition<K, G> {
    fn default() -> Self {
        Self {
            of: Secondary::default(),
            input: Vec::new(),
            output: Vec::new(),
            cursors: Vec::new(),
            starts: Vec::new(),
        }
    }
}

impl<K: Id, G: Id> Clone for Partition<K, G> {
    fn clone(&self) -> Self {
        Self {
            of: self.of.clone(),
            input: self.input.clone(),
            output: self.output.clone(),
            cursors: self.cursors.clone(),
            starts: self.starts.clone(),
        }
    }
}

impl<K: Id, G: Id> Debug for Partition<K, G> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map()
            .entries(self.iter().map(|(group, keys)| (group, keys.len())))
            .finish()
    }
}

/// Receives assignments during [`Partition::reindex`].
pub struct Sink<'a, K: Id, G: Id> {
    of: &'a mut Secondary<K, G>,
    input: &'a mut Vec<K>,
    cursors: &'a mut Vec<u32>,
}

impl<K: Id, G: Id> Sink<'_, K, G> {
    /// Assigns `key` to `group`. Each key may be pushed at most once per rebuild.
    pub fn push(&mut self, key: K, group: G) {
        debug_assert!(!self.of.contains(key), "key assigned twice in one rebuild");

        let g = group.into();
        if self.cursors.len() <= g {
            self.cursors.resize(g + 1, 0);
        }
        self.cursors[g] += 1;

        self.of.insert(key, group);
        self.input.push(key);
    }

    pub fn reserve(&mut self, additional: usize) {
        self.input.reserve(additional);
    }
}
