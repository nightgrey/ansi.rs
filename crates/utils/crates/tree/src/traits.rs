use crate::Id;

const trait TreeLike<K: Id, V> {
    /// Creates a new secondary map with a default capacity of 16.
    fn empty() -> Self;

    /// Creates a new secondary map pre-allocated for `capacity` entries.
    fn with_capacity(capacity: usize) -> Self;

    /// Returns `true` if the map contains an entry for the given id.
    fn contains(&self, id: K) -> bool;

    /// Inserts a value at the given id, returning the previous value if any.
    fn set(&mut self, id: K, value: V) -> Option<V>;

    /// Returns a reference to the value associated with `id`, or `None`.
    fn get(&self, id: K) -> Option<&V>;

    /// Returns a mutable reference to the value associated with `id`, or `None`.
    fn get_mut(&mut self, id: K) -> Option<&mut V>;

    /// Removes the entry at `id`, returning the removed value.
    fn remove(&mut self, id: K) -> Option<V>;

    /// Returns the number of entries in the map.
    fn len(&self) -> usize;

    /// Returns `true` if the map contains no entries.
    fn is_empty(&self) -> bool;

    /// Removes all entries from the map.
    fn clear(&mut self);

    /// Iterates over all `(key, &value)` pairs.
    fn iter<'a>(&'a self) -> impl Iterator<Item = (K, &'a V)>
    where
        V: 'a;

    /// Mutably iterates over all `(key, &mut value)` pairs.
    fn iter_mut<'a>(&'a mut self) -> impl Iterator<Item = (K, &'a mut V)>
    where
        V: 'a;

    /// Iterates over all keys.
    fn keys<'a>(&'a self) -> impl Iterator<Item = K>
    where
        V: 'a;

    /// Iterates over all values.
    fn values<'a>(&'a self) -> impl Iterator<Item = &'a V>
    where
        V: 'a;

    /// Mutably iterates over all values.
    fn values_mut<'a>(&'a mut self) -> impl Iterator<Item = &'a mut V>
    where
        V: 'a;

    /// Removes all entries, yielding them as `(key, value)` pairs.
    fn drain(&mut self) -> impl Iterator<Item = (K, V)>;
}
