use crate::{
    At, Error, Id, Node, NodePosition,
    iter::{
        Ancestors, Children, Descendants, Drain, FollowingSiblings, Iter, IterMut, Keys, Nodes,
        NodesMut, PrecedingSiblings, Predecessors, ReverseTraverse, Traverse,
    },
};
use derive_more::IntoIterator;
use smallvec::SmallVec;
use std::fmt::Debug;
use std::iter::FusedIterator;
use std::ops::{Deref, Index, IndexMut};

/// An arena-allocated tree with O(1) node access and linked-list child ordering.
///
/// Nodes are stored in a [`slotmap::SlotMap`] keyed by `K` (any type
/// implementing [`Id`]). Each node maintains parent, first/last child,
/// and prev/next sibling pointers so that structural queries and mutations
/// are constant-time.
///
/// # Insertion
///
/// Nodes can be inserted as detached roots, as children (first or last),
/// or as siblings relative to an existing node — see [`At`] for details.
///
/// # Removal
///
/// [`Tree::remove`] removes a node **and all of its descendants**.
/// [`Tree::detach`] unlinks a node from its parent without removing it.
///
/// # Iteration
///
/// Rich iterators are available for children, ancestors, descendants,
/// siblings, and full pre-/post-order traversal.
#[derive(IntoIterator)]
#[into_iterator(owned, ref, ref_mut)]
#[repr(transparent)]
pub struct Tree<K: Id, V> {
    pub(crate) inner: slotmap::SlotMap<K, Node<K, V>>,
}

impl<K: Id, V> Tree<K, V> {
    /// Creates a new tree with a default capacity of 16 nodes.
    #[must_use]
    pub fn new() -> Self {
        Self::with_capacity(16)
    }

    /// Creates a new tree pre-allocated for `capacity` nodes.
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            inner: slotmap::SlotMap::with_capacity_and_key(capacity),
        }
    }

    /// Returns `true` if a node with the given key exists in the tree.
    pub fn contains(&self, key: K) -> bool {
        self.inner.contains_key(key)
    }

    #[must_use]
    pub fn node(&self, key: K) -> Option<&Node<K, V>> {
        self.inner.get(key)
    }

    pub fn node_mut(&mut self, key: K) -> Option<&mut Node<K, V>> {
        self.inner.get_mut(key)
    }

    pub fn get(&self, key: K) -> Option<&V> {
        self.inner.get(key).map(|n| &n.value)
    }

    pub fn get_mut(&mut self, key: K) -> Option<&mut V> {
        self.inner.get_mut(key).map(|n| &mut n.value)
    }

    /// Returns the node currently occupying the position described by `at`,
    /// if any. [`At::Detached`] has no occupant.
    #[must_use]
    pub fn resolve(&self, at: At<K>) -> Option<K> {
        match at {
            At::Detached => None,
            At::FirstChild(parent) => self.first_child(parent),
            At::Child(parent) => self.last_child(parent),
            At::Before(sibling) => self.prev_sibling(sibling),
            At::After(sibling) => self.next_sibling(sibling),
        }
    }

    pub fn try_insert_keyed<F>(&mut self, f: F) -> Result<K, Error<K>>
    where
        F: FnOnce(K) -> Result<V, Error<K>>,
    {
        self.inner.try_insert_with_key(|k| f(k).map(Node::new))
    }

    /// Inserts a new detached node and returns its key.
    pub fn insert(&mut self, value: V) -> K {
        self.inner.insert(Node::new(value))
    }

    /// Inserts multiple new detached nodes and returns their keys.
    pub fn insert_many(&mut self, values: impl IntoIterator<Item = V>) -> impl Iterator<Item = K> {
        values.into_iter().map(|v| self.insert(v))
    }

    /// Inserts a node at the specified position, returning an error on failure.
    ///
    /// The tree is left untouched if `at` is invalid.
    pub fn try_insert_at(&mut self, value: V, at: At<K>) -> Result<K, Error<K>> {
        let parent = self.resolve_at(None, at)?;
        let id = self.insert(value);
        self.link_at(id, at, parent);
        Ok(id)
    }

    /// Inserts a node at the specified position.
    ///
    /// # Panics
    ///
    /// Panics if the position references a missing node or would create a cycle.
    /// Use [`try_insert_at`](Self::try_insert_at) for a fallible version.
    pub fn insert_at(&mut self, value: V, at: At<K>) -> K {
        self.try_insert_at(value, at).unwrap()
    }

    /// Replaces an existing node's value, returning the previous one.
    pub fn set(&mut self, key: K, value: V) -> Option<V> {
        self.inner
            .get_mut(key)
            .map(|n| std::mem::replace(&mut n.value, value))
    }

    // --- Mutation ----------------------------------------------------------

    /// Fallible version of [`move_to`](Self::move_to).
    ///
    /// Returns an error if the source or target node is missing, the target
    /// sibling has no parent, or the move would create a cycle. On error the
    /// node is left where it was.
    pub fn try_move_to(&mut self, id: K, at: At<K>) -> Result<(), Error<K>> {
        self.ensure_exists(id)?;

        // Moving a node next to itself is a no-op, not an error.
        if matches!(at, At::Before(s) | At::After(s) if s == id) {
            return Ok(());
        }

        let parent = self.resolve_at(Some(id), at)?;
        self.try_detach(id)?;
        self.link_at(id, at, parent);

        Ok(())
    }

    /// Moves an existing node to a new position in the tree.
    ///
    /// The node is first detached from its current parent (if any), then
    /// re-linked at `to`. Panics on error — see [`try_move_to`](Self::try_move_to).
    pub fn move_to(&mut self, id: K, to: At<K>) {
        self.try_move_to(id, to).unwrap();
    }

    /// Fallible version of [`detach`](Self::detach).
    pub fn try_detach(&mut self, id: K) -> Result<(), Error<K>> {
        self.ensure_exists(id)?;

        let parent = self.inner[id].parent();
        if parent.is_null() {
            return Ok(());
        }

        let prev = self.inner[id].prev_sibling();
        let next = self.inner[id].next_sibling();

        if prev.is_null() {
            self.inner[parent].first_child = next;
        } else {
            self.inner[prev].next_sibling = next;
        }

        if next.is_null() {
            self.inner[parent].last_child = prev;
        } else {
            self.inner[next].prev_sibling = prev;
        }

        let n = &mut self.inner[id];
        n.parent = K::null();
        n.prev_sibling = K::null();
        n.next_sibling = K::null();

        Ok(())
    }

    /// Detaches a node from its parent, making it a root.
    ///
    /// The node and its subtree remain in the tree but are no longer reachable
    /// from the former parent's child list. Panics if the node is missing —
    /// see [`try_detach`](Self::try_detach).
    pub fn detach(&mut self, id: K) {
        self.try_detach(id).unwrap();
    }

    /// Replaces the children of `id` with `children`, in order.
    ///
    /// Nodes in `children` that currently have a parent are moved. The
    /// previous children are detached and returned; they remain in the tree
    /// as roots, so the caller must [`remove`](Self::remove) them if they are
    /// no longer wanted.
    ///
    /// Validation happens up front: if any entry is missing or would create a
    /// cycle, the tree is left untouched.
    pub fn try_replace(&mut self, id: K, children: &[K]) -> Result<SmallVec<K, 4>, Error<K>> {
        self.ensure_exists(id)?;
        for &child in children {
            self.ensure_exists(child)?;
            self.ensure_no_cycle(child, id)?;
        }

        let previous: SmallVec<K, 4> = self.children(id).collect();
        for &child in &previous {
            self.detach(child);
        }
        for &child in children {
            self.detach(child); // may still be parented elsewhere
            self.link_as_last_child(id, child);
        }

        Ok(previous)
    }

    /// Panicking version of [`try_replace_children`](Self::try_replace).
    pub fn replace(&mut self, id: K, children: &[K]) -> SmallVec<K, 4> {
        self.try_replace(id, children).unwrap()
    }

    /// Removes a node **and all of its descendants** from the tree.
    ///
    /// Returns the removed keys.
    pub fn try_remove(&mut self, id: K) -> Result<SmallVec<K, 4>, Error<K>> {
        self.ensure_exists(id)?;
        self.try_detach(id)?;

        let removed: SmallVec<K, 4> = self.descendants(id).collect();

        for key in &removed {
            self.inner.remove(*key);
        }

        Ok(removed)
    }

    /// Removes a node **and all of its descendants** from the tree.
    ///
    /// Returns the removed keys.
    pub fn remove(&mut self, id: K) -> Option<SmallVec<K, 4>> {
        self.try_remove(id).ok()
    }

    /// Retains only the nodes specified by the predicate.
    pub fn retain<F>(&mut self, f: F)
    where
        F: FnMut(K, &mut Node<K, V>) -> bool,
    {
        self.inner.retain(f);
    }

    // --- Navigation --------------------------------------------------------

    /// Returns the parent of the given node, or `None` if it is a root.
    pub fn parent(&self, id: K) -> Option<K> {
        self.inner.get(id)?.parent().maybe()
    }

    /// Returns the first child of the given node, or `None` if it is a leaf.
    pub fn first_child(&self, id: K) -> Option<K> {
        self.inner.get(id)?.first_child().maybe()
    }

    /// Returns the last child of the given node, or `None` if it is a leaf.
    pub fn last_child(&self, id: K) -> Option<K> {
        self.inner.get(id)?.last_child().maybe()
    }

    /// Returns the next sibling, or `None` if this is the last child.
    pub fn next_sibling(&self, id: K) -> Option<K> {
        self.inner.get(id)?.next_sibling().maybe()
    }

    /// Returns the previous sibling, or `None` if this is the first child.
    pub fn prev_sibling(&self, id: K) -> Option<K> {
        self.inner.get(id)?.prev_sibling().maybe()
    }

    /// Returns `true` if the node exists and has no children.
    pub fn is_leaf(&self, id: K) -> bool {
        self.inner
            .get(id)
            .is_some_and(|n| n.first_child().is_none())
    }

    /// Returns `true` if the node has no parent.
    pub fn is_top_level(&self, id: K) -> bool {
        self.inner.get(id).is_some_and(|n| n.parent().is_none())
    }

    // --- Capacity & bulk operations ----------------------------------------

    /// Returns the number of nodes in the tree.
    #[must_use]
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// Returns `true` if the tree contains no nodes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// Returns the position of a node in its parent's children.
    pub fn position(&self, id: K) -> Option<NodePosition> {
        let node = self.parent(id)?;
        let first = self.first_child(node)?;
        let last = self.last_child(node)?;

        if id == first && id == last {
            // Only child – map to Start (you could also choose End)
            Some(NodePosition::Alone)
        } else if id == first {
            Some(NodePosition::Start)
        } else if id == last {
            Some(NodePosition::End)
        } else {
            Some(NodePosition::Inbetween)
        }
    }
    // --- Iteration ---------------------------------------------------------

    /// Iterates over all `(key, node)` pairs in insertion order.
    #[must_use]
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

    /// Returns a double-ended iterator over the direct children of a node.
    pub fn children(&self, id: K) -> Children<'_, K, V> {
        Children::new(self, id)
    }

    /// Returns an iterator over all descendants in pre-order (depth-first).
    pub fn descendants(&self, id: K) -> Descendants<'_, K, V> {
        Descendants::new(self, id)
    }

    /// Returns an iterator that walks upward through the node's ancestors.
    pub fn ancestors(&self, id: K) -> Ancestors<'_, K, V> {
        Ancestors::new(self, id)
    }

    /// Returns an iterator over this node, its preceding siblings, then ancestors.
    pub fn predecessors(&self, id: K) -> Predecessors<'_, K, V> {
        Predecessors::new(self, id)
    }

    /// Returns a double-ended iterator over the node and its following siblings.
    pub fn following_siblings(&self, id: K) -> FollowingSiblings<'_, K, V> {
        FollowingSiblings::new(self, id)
    }

    /// Returns a double-ended iterator over the node and its preceding siblings.
    pub fn preceding_siblings(&self, id: K) -> PrecedingSiblings<'_, K, V> {
        PrecedingSiblings::new(self, id)
    }

    /// Returns a pre-order traversal iterator yielding [`crate::NodeEdge`] events.
    pub fn traverse(&self, id: K) -> Traverse<'_, K, V> {
        Traverse::new(self, id)
    }

    /// Returns a reverse (post-order) traversal iterator yielding [`crate::NodeEdge`] events.
    pub fn reverse_traverse(&self, id: K) -> ReverseTraverse<'_, K, V> {
        ReverseTraverse::new(self, id)
    }

    /// Removes all nodes from the tree, yielding them as `(key, node)` pairs.
    pub fn drain(&mut self) -> Drain<'_, K, Node<K, V>> {
        self.inner.drain()
    }

    /// Removes all nodes from the tree.
    pub fn clear(&mut self) {
        self.inner.clear();
    }

    // --- internals ---------------------------------------------------------

    fn ensure_exists(&self, k: K) -> Result<(), Error<K>> {
        if self.contains(k) {
            Ok(())
        } else {
            Err(Error::Missing(k))
        }
    }

    fn ensure_no_cycle(&self, node: K, target_parent: K) -> Result<(), Error<K>> {
        if node == target_parent || self.is_ancestor(node, target_parent) {
            Err(Error::Cycle {
                node,
                target: target_parent,
            })
        } else {
            Ok(())
        }
    }

    fn is_ancestor(&self, maybe_ancestor: K, mut node: K) -> bool {
        while let Some(p) = self.parent(node) {
            if p == maybe_ancestor {
                return true;
            }
            node = p;
        }
        false
    }

    /// Validates `at` and returns the parent the node would end up under.
    ///
    /// Returns a null key for [`At::Detached`]. `moving` is `Some(id)` only
    /// when relocating a node already in the tree — a freshly inserted node
    /// cannot close a cycle, so the check is skipped.
    fn resolve_at(&self, moving: Option<K>, at: At<K>) -> Result<K, Error<K>> {
        let parent = match at {
            At::Detached => return Ok(K::null()),
            At::FirstChild(parent) | At::Child(parent) => {
                self.ensure_exists(parent)?;
                parent
            }
            At::Before(sibling) | At::After(sibling) => {
                self.ensure_exists(sibling)?;
                let parent = self.inner[sibling].parent();
                if parent.is_null() {
                    return Err(Error::NoParent(sibling));
                }
                parent
            }
        };

        if let Some(id) = moving {
            self.ensure_no_cycle(id, parent)?;
        }

        Ok(parent)
    }

    /// Links a **detached** `id` into the position described by `at`.
    ///
    /// Infallible: `at` must already have been validated by
    /// [`resolve_at`](Self::resolve_at), which yields `parent`.
    fn link_at(&mut self, id: K, at: At<K>, parent: K) {
        debug_assert!(
            self.inner[id].parent().is_null(),
            "link_at requires a detached node",
        );

        match at {
            At::Detached => {}
            At::FirstChild(p) => self.link_as_first_child(p, id),
            At::Child(p) => self.link_as_last_child(p, id),
            At::Before(s) => self.link_before(id, s, parent),
            At::After(s) => self.link_after(id, s, parent),
        }
    }
    fn link_as_last_child(&mut self, parent: K, child: K) {
        let old_tail = self.inner[parent].last_child;

        if old_tail.is_null() {
            self.inner[parent].first_child = child;
        } else {
            self.inner[old_tail].next_sibling = child;
        }

        self.inner[parent].last_child = child;

        let n = &mut self.inner[child];
        n.parent = parent;
        n.prev_sibling = old_tail;
        n.next_sibling = K::null();
    }

    fn link_as_first_child(&mut self, parent: K, child: K) {
        let old_head = self.inner[parent].first_child;

        if old_head.is_null() {
            self.inner[parent].last_child = child;
        } else {
            self.inner[old_head].prev_sibling = child;
        }

        self.inner[parent].first_child = child;

        let n = &mut self.inner[child];
        n.parent = parent;
        n.prev_sibling = K::null();
        n.next_sibling = old_head;
    }

    fn link_before(&mut self, node: K, before: K, parent: K) {
        let prev = self.inner[before].prev_sibling;

        if prev.is_null() {
            self.inner[parent].first_child = node;
        } else {
            self.inner[prev].next_sibling = node;
        }

        self.inner[before].prev_sibling = node;

        let n = &mut self.inner[node];
        n.parent = parent;
        n.prev_sibling = prev;
        n.next_sibling = before;
    }

    fn link_after(&mut self, node: K, after: K, parent: K) {
        let next = self.inner[after].next_sibling;

        if next.is_null() {
            self.inner[parent].last_child = node;
        } else {
            self.inner[next].prev_sibling = node;
        }

        self.inner[after].next_sibling = node;

        let n = &mut self.inner[node];
        n.parent = parent;
        n.prev_sibling = after;
        n.next_sibling = next;
    }
}

impl<K: Id, V> Index<K> for Tree<K, V> {
    type Output = V;

    fn index(&self, index: K) -> &Self::Output {
        &self.inner[index]
    }
}

impl<K: Id, V> IndexMut<K> for Tree<K, V> {
    fn index_mut(&mut self, index: K) -> &mut Self::Output {
        self.inner[index].value_mut()
    }
}
impl<K: Id, V> Clone for Tree<K, V>
where
    V: Clone,
{
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }

    fn clone_from(&mut self, source: &Self) {
        self.inner.clone_from(&source.inner);
    }
}

impl<K: Id, V> Default for Tree<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Id, V: Debug> Debug for Tree<K, V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use derive_more::{Index, IndexMut};

    // Setup
    crate::id!(Id);
    #[derive(Debug, derive_more::Deref, derive_more::DerefMut, IndexMut, Index)]
    pub struct Test {
        pub root: Id,
        pub a: Id,
        pub b: Id,
        pub c: Id,
        #[deref]
        #[deref_mut]
        #[index]
        #[index_mut]
        pub tree: Tree<Id, &'static str>,
    }

    impl Test {
        pub fn empty() -> Self {
            Self {
                root: Id::null(),
                a: Id::null(),
                b: Id::null(),
                c: Id::null(),
                tree: Tree::new(),
            }
        }
        pub fn default() -> Self {
            let mut tree = Tree::new();
            let root = tree.insert("root");
            let a = tree.insert_at("a", At::Child(root));
            let b = tree.insert_at("b", At::Child(root));
            let c = tree.insert_at("c", At::Child(root));

            Self {
                root,
                a,
                b,
                c,
                tree,
            }
        }
    }

    #[test]
    fn append_child_relationships() {
        let Test {
            root,
            a,
            b,
            c,
            tree,
        } = Test::default();

        assert_eq!(tree.parent(a), Some(root));
        assert_eq!(tree.parent(b), Some(root));
        assert_eq!(tree.parent(c), Some(root));
        assert_eq!(tree.parent(root), None);

        assert_eq!(tree.first_child(root), Some(a));
        assert_eq!(tree.last_child(root), Some(c));

        assert_eq!(tree.next_sibling(a), Some(b));
        assert_eq!(tree.next_sibling(b), Some(c));
        assert_eq!(tree.next_sibling(c), None);

        assert_eq!(tree.prev_sibling(c), Some(b));
        assert_eq!(tree.prev_sibling(b), Some(a));
        assert_eq!(tree.prev_sibling(a), None);
    }

    #[test]
    fn prepend_child() {
        let Test {
            root,
            a,
            b,
            c,
            mut tree,
        } = Test::default();

        let z = tree.insert("z");
        tree.move_to(z, At::FirstChild(root));

        assert_eq!(tree.first_child(root), Some(z));
        assert_eq!(tree.next_sibling(z), Some(a));
        assert_eq!(tree.prev_sibling(a), Some(z));
    }

    #[test]
    fn insert_before_after() {
        let Test {
            root,
            a,
            b,
            c,
            mut tree,
        } = Test::default();

        let x = tree.insert_at("x", At::Before(b));
        let y = tree.insert_at("y", At::After(b));

        let kids: Vec<_> = tree.children(root).map(|id| tree[id].clone()).collect();
        assert_eq!(kids, vec!["a", "x", "b", "y", "c"]);
    }

    #[test]
    fn detach_middle() {
        let Test {
            root,
            a,
            b,
            c,
            mut tree,
        } = Test::default();

        tree.try_detach(b).unwrap();

        assert_eq!(tree.parent(b), None);
        assert_eq!(tree.next_sibling(a), Some(c));
        assert_eq!(tree.prev_sibling(c), Some(a));

        let kids: Vec<_> = tree.children(root).collect();
        assert_eq!(kids, vec![a, c]);

        // b still exists
        assert_eq!(tree.contains(b), true);

        assert!(tree.get(b).is_some());
        assert_eq!(tree.get(b).unwrap(), &"b");
    }

    #[test]
    fn detach_first_and_last() {
        let Test {
            root,
            a,
            b,
            c,
            mut tree,
        } = Test::default();

        tree.detach(a);
        assert_eq!(tree.first_child(root), Some(b));
        assert_eq!(tree.prev_sibling(b), None);

        tree.detach(c);
        assert_eq!(tree.last_child(root), Some(b));
        assert_eq!(tree.next_sibling(b), None);
    }

    #[test]
    fn remove_subtree() {
        //       root
        //      / | \
        //    a   b   c
        //        |
        //        d
        let Test {
            root,
            a,
            b,
            c,
            mut tree,
        } = Test::default();
        let d = tree.insert("d");
        tree.move_to(d, At::Child(b));

        tree.remove(b).unwrap();

        assert!(!tree.contains(b));
        assert!(!tree.contains(d));

        let kids: Vec<_> = tree.children(root).collect();
        assert_eq!(kids, vec![a, c]);
        assert_eq!(tree.next_sibling(a), Some(c));
    }

    #[test]
    fn reparent_child() {
        let Test {
            root,
            a,
            b,
            c,
            mut tree,
        } = Test::default();
        let other = tree.insert("other");

        // Move b under `other`
        tree.move_to(b, At::Child(other));

        assert_eq!(tree.parent(b), Some(other));
        let root_kids: Vec<_> = tree.children(root).collect();
        assert_eq!(root_kids, vec![a, c]);
        assert_eq!(tree.next_sibling(a), Some(c));
    }

    #[test]
    fn empty_tree_and_leaf() {
        let mut tree = Test::empty();
        assert!(tree.is_empty());

        let leaf = tree.insert("leaf");
        assert!(tree.is_leaf(leaf));
        assert_eq!(tree.first_child(leaf), None);
        assert_eq!(tree.last_child(leaf), None);
        assert_eq!(tree.children(leaf).next(), None);
    }
    #[test]
    fn replace_children_unlinks_from_old_parent() {
        let Test {
            root,
            a,
            b,
            c,
            mut tree,
        } = Test::default();
        let other = tree.insert("other");

        let previous = tree.replace(other, &[a, b]);

        assert!(previous.is_empty());
        assert_eq!(tree.children(other).collect::<Vec<_>>(), vec![a, b]);

        // root's list must no longer reference a or b
        assert_eq!(tree.children(root).collect::<Vec<_>>(), vec![c]);
        assert_eq!(tree.first_child(root), Some(c));
        assert_eq!(tree.last_child(root), Some(c));
        assert_eq!(tree.prev_sibling(c), None);
        assert_eq!(tree.next_sibling(c), None);
    }

    #[test]
    fn replace_children_returns_previous_detached() {
        let Test {
            root,
            a,
            b,
            c,
            mut tree,
        } = Test::default();
        let d = tree.insert_at("d", At::Child(a));

        let previous = tree.replace(root, &[c]);

        assert_eq!(previous.into_vec(), vec![a, b, c]);
        assert_eq!(tree.children(root).collect::<Vec<_>>(), vec![c]);

        // detached, not removed — subtrees intact
        assert!(tree.contains(a) && tree.contains(d));
        assert_eq!(tree.parent(a), None);
        assert_eq!(tree.parent(d), Some(a));
    }

    #[test]
    fn replace_children_rejects_cycles_without_mutating() {
        let Test {
            root,
            a,
            b,
            c,
            mut tree,
        } = Test::default();

        assert!(matches!(
            tree.try_replace(a, &[root]),
            Err(Error::Cycle { .. })
        ));
        assert!(matches!(
            tree.try_replace(a, &[a]),
            Err(Error::Cycle { .. })
        ));

        assert_eq!(tree.children(root).collect::<Vec<_>>(), vec![a, b, c]);
        assert!(tree.is_leaf(a));
    }

    #[test]
    fn remove_yields_each_key_once() {
        let Test { b, mut tree, .. } = Test::default();
        let d = tree.insert_at("d", At::Child(b));
        let e = tree.insert_at("e", At::Child(d));

        let removed = tree.remove(b).unwrap();

        assert_eq!(removed.len(), 3, "keys must not be yielded twice");
        assert!(removed.contains(&b) && removed.contains(&d) && removed.contains(&e));
    }

    #[test]
    fn stale_keys_return_none_not_panic() {
        let Test { a, mut tree, .. } = Test::default();
        tree.remove(a).unwrap();

        assert!(tree.node(a).is_none());
        assert!(tree.node_mut(a).is_none());
        assert!(tree.get(a).is_none());
        assert!(!tree.is_leaf(a));
        assert!(!tree.is_top_level(a));
    }

    #[test]
    fn failed_insert_allocates_nothing() {
        let Test { root, mut tree, .. } = Test::default();
        let len = tree.len();

        assert!(matches!(
            tree.try_insert_at("x", At::Before(root)),
            Err(Error::NoParent(_))
        ));
        assert_eq!(tree.len(), len);
    }

    #[test]
    fn move_next_to_self_is_noop() {
        let Test {
            root,
            a,
            b,
            c,
            mut tree,
        } = Test::default();

        tree.move_to(b, At::Before(b));
        tree.move_to(b, At::After(b));

        assert_eq!(tree.children(root).collect::<Vec<_>>(), vec![a, b, c]);
    }

    #[test]
    fn move_into_own_descendant_is_rejected() {
        let Test {
            root, b, mut tree, ..
        } = Test::default();
        let d = tree.insert_at("d", At::Child(b));

        assert!(matches!(
            tree.try_move_to(b, At::Child(d)),
            Err(Error::Cycle { .. })
        ));
        assert!(matches!(
            tree.try_move_to(b, At::After(d)),
            Err(Error::Cycle { .. })
        ));

        // failed move must not have left b detached
        assert_eq!(tree.parent(b), Some(root));
        assert_eq!(tree.parent(d), Some(b));
    }

    mod iter {
        use super::*;
        use crate::NodeEdge;

        #[test]
        fn children_iter() {
            let Test {
                root,
                a,
                b,
                c,
                mut tree,
            } = Test::default();

            let mut children = tree.children(root);
            assert_eq!(children.next(), Some(a));
            assert_eq!(children.next_back(), Some(c));

            let reversed: Vec<_> = tree.children(root).rev().collect();
            assert_eq!(reversed, vec![c, b, a]);
        }

        #[test]
        fn ancestors_iter() {
            let Test {
                root,
                a,
                b,
                c,
                mut tree,
            } = Test::default();

            let d = tree.insert("d");
            tree.move_to(d, At::Child(b));

            let ancs: Vec<_> = tree.ancestors(d).collect();
            assert_eq!(ancs, vec![b, root]);
        }

        #[test]
        fn descendants() {
            //       root
            //      / | \
            //    a   b   c
            //       / \
            //      d   e
            let Test {
                root,
                a,
                b,
                c,
                mut tree,
            } = Test::default();

            let d = tree.insert("d");
            let e = tree.insert("e");
            tree.move_to(d, At::Child(b));
            tree.move_to(e, At::Child(b));

            let names: Vec<_> = tree
                .descendants(root)
                .map(|id| tree.get(id).unwrap())
                .collect();

            assert_eq!(names, vec![&"root", &"a", &"b", &"d", &"e", &"c"]);
        }

        #[test]
        fn following_siblings() {
            let Test {
                root,
                a,
                b,
                c,
                mut tree,
            } = Test::default();

            let fwd: Vec<_> = tree.following_siblings(b).collect();
            assert_eq!(fwd, vec![b, c]);
        }

        #[test]
        fn preceding_siblings() {
            let Test {
                root,
                a,
                b,
                c,
                mut tree,
            } = Test::default();

            let bwd: Vec<_> = tree.preceding_siblings(b).collect();
            assert_eq!(bwd, vec![b, a]);
        }

        #[test]
        fn traverse() {
            let Test {
                root,
                a,
                b,
                c,
                mut tree,
            } = Test::default();
            let mut iter = tree.traverse(root);

            assert_eq!(iter.next().unwrap(), NodeEdge::Start(root));
            assert_eq!(iter.next().unwrap(), NodeEdge::Start(a));
            assert_eq!(iter.next().unwrap(), NodeEdge::End(a));
            assert_eq!(iter.next().unwrap(), NodeEdge::Start(b));
            assert_eq!(iter.next().unwrap(), NodeEdge::End(b));
            assert_eq!(iter.next().unwrap(), NodeEdge::Start(c));
            assert_eq!(iter.next().unwrap(), NodeEdge::End(c));
            assert_eq!(iter.next().unwrap(), NodeEdge::End(root));
            assert_eq!(iter.next(), None);
        }

        #[test]
        fn reverse_traverse_mirrors_traverse() {
            let Test {
                root, b, mut tree, ..
            } = Test::default();
            let _d = tree.insert_at("d", At::Child(b));

            let forward: Vec<_> = tree.traverse(root).collect();
            let mut backward: Vec<_> = tree.reverse_traverse(root).collect();
            backward.reverse();

            assert_eq!(backward, forward);
            assert_eq!(forward.len(), tree.len() * 2, "every node opens and closes");
        }

        #[test]
        fn reverse_traverse_visits_leaves() {
            let Test {
                root,
                a,
                b,
                c,
                tree,
            } = Test::default();
            let edges: Vec<_> = tree.reverse_traverse(root).collect();

            assert_eq!(
                edges,
                vec![
                    NodeEdge::End(root),
                    NodeEdge::End(c),
                    NodeEdge::Start(c),
                    NodeEdge::End(b),
                    NodeEdge::Start(b),
                    NodeEdge::End(a),
                    NodeEdge::Start(a),
                    NodeEdge::Start(root),
                ]
            );
        }

        #[test]
        fn predecessors_reaches_the_root() {
            let Test {
                root,
                a,
                b,
                mut tree,
                ..
            } = Test::default();
            let d = tree.insert_at("d", At::Child(b));

            assert_eq!(tree.predecessors(b).collect::<Vec<_>>(), vec![b, a, root]);
            assert_eq!(
                tree.predecessors(d).collect::<Vec<_>>(),
                vec![d, b, a, root]
            );
            assert_eq!(tree.predecessors(root).collect::<Vec<_>>(), vec![root]);
        }

        #[test]
        fn children_mixed_ends_meet_once() {
            let Test {
                root,
                a,
                b,
                c,
                tree,
            } = Test::default();
            let mut kids = tree.children(root);

            assert_eq!(kids.next(), Some(a));
            assert_eq!(kids.next_back(), Some(c));
            assert_eq!(kids.next(), Some(b));
            assert_eq!(kids.next(), None);
            assert_eq!(kids.next_back(), None, "must stay fused");
        }

        #[test]
        fn sibling_iters_on_a_root() {
            let mut tree = Tree::<Id, &str>::new();
            let lone = tree.insert("lone");

            assert_eq!(
                tree.following_siblings(lone).collect::<Vec<_>>(),
                vec![lone]
            );
            assert_eq!(
                tree.preceding_siblings(lone).collect::<Vec<_>>(),
                vec![lone]
            );
            assert_eq!(tree.ancestors(lone).next(), None);
        }
    }
}
