use crate::{
    At, Error, Id, Node, Tree,
    iter::{
        Ancestors, Children, Descendants, Drain, FollowingSiblings, Iter, IterMut, Keys, Nodes,
        NodesMut, PrecedingSiblings, Predecessors, ReverseTraverse, Traverse,
    },
};
use derive_more::{Deref, DerefMut, IntoIterator};
use smallvec::SmallVec;
use std::fmt::Debug;

/// A [`Tree`] with a permanently rooted node.
///
/// The root **cannot** be detached, moved, or removed through the safe
/// methods provided by `RootTree`.  Direct access via [`Deref`] /
/// [`DerefMut`] is available, but it is your responsibility not to
/// violate the root invariant when calling raw [`Tree`] methods.
///
/// Inserting new nodes via [`insert`](RootTree::insert) always adds
/// them as a child of the root.
#[derive(IntoIterator)]
pub struct RootTree<K: Id, V> {
    #[into_iterator(owned, ref, ref_mut)]
    inner: Tree<K, V>,
    root: K,
}

// ---------------------------------------------------------------------------
// Construction
// ---------------------------------------------------------------------------
impl<K: Id, V> RootTree<K, V> {
    /// Creates a new tree with a default capacity of 16 nodes.
    #[must_use]
    pub fn new(root: V) -> Self {
        Self::with_capacity(root, 16)
    }

    /// Creates a new tree pre-allocated for `capacity` nodes.
    #[must_use]
    pub fn with_capacity(root: V, capacity: usize) -> Self {
        let mut tree = Tree::with_capacity(capacity);
        let id = tree.insert(root);
        Self {
            inner: tree,
            root: id,
        }
    }

    /// Returns the key of the root node.
    pub fn root_id(&self) -> K {
        self.root
    }

    /// Returns a shared reference to the root’s value.
    pub fn root(&self) -> &V {
        &self.inner[self.root]
    }

    /// Returns a mutable reference to the root’s value.
    pub fn root_mut(&mut self) -> &mut V {
        &mut self.inner[self.root]
    }
    /// Inserts a new node as a child of the root (appended to the children list).
    pub fn insert(&mut self, value: V) -> K {
        self.inner.insert_at(value, At::Child(self.root))
    }

    pub fn try_insert_at(&mut self, value: V, at: At<K>) -> Result<K, Error<K>> {
        self.inner.try_insert_at(value, at)
    }

    /// Inserts a new node at the given position.
    ///
    /// Position [`At::Before`] / [`At::After`] with the root is rejected
    /// because the root has no parent.
    pub fn insert_at(&mut self, value: V, at: At<K>) -> K {
        self.inner.insert_at(value, at)
    }

    pub fn insert_many(&mut self, values: impl IntoIterator<Item = V>) -> impl Iterator<Item = K> {
        values.into_iter().map(|v| self.insert(v))
    }

    /// Fallible version of [`move_to`](Self::move_to).
    /// Fails if `id` is the root, or if the move would create a cycle.
    pub fn try_move_to(&mut self, id: K, at: At<K>) -> Result<(), Error<K>> {
        self.ensure_rootless(id)?;
        self.inner.try_move_to(id, at)
    }

    /// Moves an existing node to a new position.
    ///
    /// # Panics
    /// Panics if `id` is the root or the move is invalid.
    pub fn move_to(&mut self, id: K, at: At<K>) {
        self.try_move_to(id, at).unwrap();
    }

    /// Fallible version of [`detach`](Self::detach).
    /// Fails if `id` is the root.
    pub fn try_detach(&mut self, id: K) -> Result<(), Error<K>> {
        self.ensure_rootless(id)?;
        self.inner.try_detach(id)
    }

    /// Detaches a node from its parent, making it a root.
    ///
    /// # Panics
    /// Panics if `id` is the root.
    pub fn detach(&mut self, id: K) {
        self.try_detach(id).unwrap();
    }

    /// Tries to remove `id` and all its descendants.
    /// Returns the set of removed keys, or an error if `id` is the root.
    pub fn try_remove(&mut self, id: K) -> Result<SmallVec<K, 4>, Error<K>> {
        self.ensure_rootless(id)?;
        self.inner.try_remove(id)
    }

    /// Removes `id` and its descendants.
    ///
    /// # Panics
    /// Panics if `id` is the root.
    pub fn remove(&mut self, id: K) -> SmallVec<K, 4> {
        self.try_remove(id).unwrap()
    }

    pub fn retain<F>(&mut self, f: F)
    where
        F: FnMut(K, &mut Node<K, V>) -> bool,
    {
        self.inner.retain(f);
    }

    /// Replaces the children of `id` with `children` (in order).
    ///
    /// This is safe to call on the root; only the root’s children are affected.
    pub fn try_replace_children(
        &mut self,
        id: K,
        children: &[K],
    ) -> Result<SmallVec<K, 4>, Error<K>> {
        self.inner.try_replace(id, children)
    }

    /// Panicking version of [`try_replace_children`](Self::try_replace_children).
    pub fn replace_children(&mut self, id: K, children: &[K]) -> SmallVec<K, 4> {
        self.try_replace_children(id, children).unwrap()
    }

    pub fn parent(&self, id: K) -> Option<K> {
        self.inner.parent(id)
    }

    pub fn first_child(&self, id: K) -> Option<K> {
        self.inner.first_child(id)
    }

    pub fn last_child(&self, id: K) -> Option<K> {
        self.inner.last_child(id)
    }

    pub fn next_sibling(&self, id: K) -> Option<K> {
        self.inner.next_sibling(id)
    }

    pub fn prev_sibling(&self, id: K) -> Option<K> {
        self.inner.prev_sibling(id)
    }

    pub fn is_leaf(&self, id: K) -> bool {
        self.inner.is_leaf(id)
    }

    /// Returns `true` if the node has no parent (i.e., it is the root).
    pub fn is_top_level(&self, id: K) -> bool {
        self.inner.is_top_level(id)
    }

    pub fn iter(&self) -> Iter<'_, K, Node<K, V>> {
        self.inner.iter()
    }

    /// Mutably iterates over all `(key, node)` pairs.
    pub fn iter_mut(&mut self) -> IterMut<'_, K, Node<K, V>> {
        self.inner.iter_mut()
    }

    /// Iterates over all keys in insertion order.
    #[must_use]
    pub fn keys(&self) -> Keys<'_, K, Node<K, V>> {
        self.inner.keys()
    }

    /// Iterates over all node values in insertion order.
    #[must_use]
    pub fn values(&self) -> Nodes<'_, K, Node<K, V>> {
        self.inner.values()
    }

    /// Mutably iterates over all node values.
    pub fn values_mut(&mut self) -> NodesMut<'_, K, Node<K, V>> {
        self.inner.values_mut()
    }

    /// Iterates over direct children of a node.
    pub fn children(&self, id: K) -> Children<K, V> {
        self.inner.children(id)
    }

    /// Pre-order depth-first iterator over descendants.
    pub fn descendants(&self, id: K) -> Descendants<K, V> {
        self.inner.descendants(id)
    }

    /// Iterates upward through ancestors.
    pub fn ancestors(&self, id: K) -> Ancestors<K, V> {
        self.inner.ancestors(id)
    }

    /// Iterates node, preceding siblings, and then ancestors (useful for
    /// reverse document order).
    pub fn predecessors(&self, id: K) -> Predecessors<K, V> {
        self.inner.predecessors(id)
    }

    /// Iterates the node and all its following siblings.
    pub fn following_siblings(&self, id: K) -> FollowingSiblings<K, V> {
        self.inner.following_siblings(id)
    }

    /// Iterates the node and all its preceding siblings.
    pub fn preceding_siblings(&self, id: K) -> PrecedingSiblings<K, V> {
        self.inner.preceding_siblings(id)
    }

    /// Pre-order traversal yielding [`NodeEdge`] events.
    pub fn traverse(&self, id: K) -> Traverse<K, V> {
        self.inner.traverse(id)
    }

    /// Reverse (post-order) traversal yielding [`NodeEdge`] events.
    pub fn reverse_traverse(&self, id: K) -> ReverseTraverse<K, V> {
        self.inner.reverse_traverse(id)
    }

    pub fn contains(&self, key: K) -> bool {
        self.inner.contains(key)
    }

    pub fn get(&self, key: K) -> Option<&V> {
        self.inner.get(key)
    }

    pub fn get_mut(&mut self, key: K) -> Option<&mut V> {
        self.inner.get_mut(key)
    }

    pub fn node(&self, key: K) -> Option<&crate::Node<K, V>> {
        self.inner.node(key)
    }

    pub fn node_mut(&mut self, key: K) -> Option<&mut crate::Node<K, V>> {
        self.inner.node_mut(key)
    }

    /// Sets the value of any node (including the root). Returns the old value.
    pub fn set(&mut self, key: K, value: V) -> Option<V> {
        self.inner.set(key, value)
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }

    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// Removes all nodes from the tree, except for the root.
    pub fn clear(&mut self)
    where
        V: Clone,
    {
        self.inner.retain(|id, _| id == self.root);
    }

    /// Returns `Ok(())` if `id` is **not** the root.
    fn ensure_rootless(&mut self, id: K) -> Result<(), Error<K>> {
        if id == self.root {
            Err(Error::Root)
        } else {
            Ok(())
        }
    }
}

// ---------------------------------------------------------------------------
// Trait implementations
// ---------------------------------------------------------------------------
impl<K: Id, V> Clone for RootTree<K, V>
where
    V: Clone,
{
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            root: self.root,
        }
    }

    fn clone_from(&mut self, source: &Self) {
        self.inner.clone_from(&source.inner);
        self.root = source.root;
    }
}

impl<K: Id, V: Default> Default for RootTree<K, V> {
    fn default() -> Self {
        Self::new(Default::default())
    }
}

impl<K: Id, V: Debug> Debug for RootTree<K, V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DefaultId;

    #[test]
    fn clear() {
        let mut tree: RootTree<DefaultId, i32> = RootTree::new(15);

        tree.insert(1);
        tree.insert(2);
        tree.insert(3);
        assert_eq!(tree.len(), 4);

        let before = tree.clone();
        tree.clear();

        assert_eq!(tree.len(), 1);
        assert_eq!(tree.root_id(), before.root_id());
        assert_eq!(tree.root(), before.root());
    }
}
