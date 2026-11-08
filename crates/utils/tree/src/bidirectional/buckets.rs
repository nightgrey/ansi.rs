use crate::{Id, Secondary};

/// A bidirectional key ↔ group index with O(1) reassignment.
///
/// Unlike [`super::Partition`], `members` returns an **unordered** set —
/// mutation swap-removes. Prefer `Partition` when you consume groups in a
/// fixed order.
pub struct Buckets<K: Id, G: Id> {
    of: Secondary<K, Slot<G>>,
    buckets: Vec<Vec<K>>,
}

impl<K: Id, V: Id> Buckets<K, V> {
    /// O(1). Returns the previous group, if any.
    pub fn assign(&mut self, key: K, group: V) -> Option<V> {
        let previous = self.clear(key);

        let g = group.into();
        if self.buckets.len() <= g {
            self.buckets.resize_with(g + 1, Vec::new);
        }

        let index = self.buckets[g].len() as u32;
        self.buckets[g].push(key);
        self.of.insert(key, Slot { group, index });

        previous
    }

    /// O(1) — swap-removes and backpatches the key that moved into the hole.
    pub fn clear(&mut self, key: K) -> Option<V> {
        let Slot { group, index } = self.of.remove(key)?;
        let bucket = &mut self.buckets[group.into()];

        bucket.swap_remove(index as usize);
        if let Some(&moved) = bucket.get(index as usize) {
            self.of.get_mut(moved)?.index = index;
        }

        Some(group)
    }

    pub fn group_of(&self, key: K) -> Option<V> {
        self.of.get(key).map(|slot| slot.group)
    }

    pub fn members(&self, group: V) -> &[K] {
        self.buckets.get(group.into()).map_or(&[], Vec::as_slice)
    }
}

#[derive(Clone, Copy)]
struct Slot<G> {
    group: G,
    index: u32,
}
