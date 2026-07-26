/// Represents abstrace menu (with arbitrary values in the nodes) that can be
/// traversed backward, forward, and switched between.
pub struct NodeMenu<T, const N: usize> {
    /// ID of the node is its index in the nodes array.
    nodes: [Node<T>; N],
}

impl<T, const N: usize> NodeMenu<T, N> {
    pub fn builder() -> NodeMenuBuilder<T, N> {
        NodeMenuBuilder::new()
    }

    /// Starting cursor for navigation.
    pub fn get_init_node_id(&self) -> NodeId {
        NodeId(0)
    }

    /// Node the cursor currently points at.
    pub fn get_node_value(&self, node_id: NodeId) -> &Option<T> {
        &self.nodes[node_id.0].value
    }

    // If node cannot be moved, then do not modify node_id.
    // Return `true` if moved.
    pub fn move_node(&self, current: &mut NodeId, dir: Dir) -> bool {
        match dir {
            Dir::Backward => {
                let s = &self.nodes[current.0];
                if let Some(s) = s.backward_node_id {
                    *current = s;
                    true
                } else {
                    false
                }
            }
            Dir::Foreward => {
                let s = &self.nodes[current.0];
                if let Some(s) = s.foreward_node_id {
                    *current = s;
                    true
                } else {
                    false
                }
            }
            Dir::Switch => {
                let s = &self.nodes[current.0];
                if let Some(s) = s.switch_node_id {
                    *current = s;
                    true
                } else {
                    false
                }
            }
        }
    }

    /// Iterate in forward direction. The first node of the iterator is the
    /// starting node.
    pub fn iter_foreward(&self, node_id: NodeId) -> NodeForwardIterator<'_, T, N> {
        NodeForwardIterator {
            menu: self,
            node_to_be_returned: Some(node_id),
        }
    }

    /// Itearte backward. The start node is skipped.
    pub fn iter_backward(&self, node_id: NodeId) -> NodeBackwardIterator<'_, T, N> {
        NodeBackwardIterator {
            menu: self,
            current_node: Some(node_id),
        }
    }
}

pub struct NodeForwardIterator<'a, T, const N: usize> {
    menu: &'a NodeMenu<T, N>,
    node_to_be_returned: Option<NodeId>,
}

impl<'a, T, const N: usize> Iterator for NodeForwardIterator<'a, T, N> {
    type Item = NodeId;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(n) = self.node_to_be_returned {
            let mut next_node = n;
            if self.menu.move_node(&mut next_node, Dir::Foreward) {
                self.node_to_be_returned = Some(next_node);
            } else {
                self.node_to_be_returned = None;
            }
            Some(n)
        } else {
            None
        }
    }
}

pub struct NodeBackwardIterator<'a, T, const N: usize> {
    menu: &'a NodeMenu<T, N>,
    current_node: Option<NodeId>,
}

impl<'a, T, const N: usize> Iterator for NodeBackwardIterator<'a, T, N> {
    type Item = NodeId;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(n) = self.current_node {
            let mut next_node = n;
            if self.menu.move_node(&mut next_node, Dir::Backward) {
                self.current_node = Some(next_node);
            } else {
                self.current_node = None;
            }
            self.current_node
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Dir {
    Backward,
    Foreward,
    Switch,
}

type Result<T = ()> = core::result::Result<T, ()>;

pub struct NodeMenuBuilder<T, const N: usize> {
    slots: [Option<Node<T>>; N],
}

impl<T, const N: usize> NodeMenuBuilder<T, N> {
    fn new() -> NodeMenuBuilder<T, N> {
        NodeMenuBuilder {
            slots: [const { None }; N],
        }
    }

    /// Create new node, insert it in the inner conainer, if there is space.
    pub fn node(&mut self) -> Result<NodeId> {
        let i = if let Some(i) = self.find_empty_slot() {
            i
        } else {
            return Err(());
        };

        self.slots[i] = Some(Node::new());
        Ok(NodeId(i))
    }

    pub fn set_value(&mut self, node_id: NodeId, value: T) -> Result {
        let node = if let Some(ref mut node) = self.slots[node_id.0] {
            node
        } else {
            return Err(());
        };
        node.value.replace(value);
        Ok(())
    }

    /// Arrange nodes sideways.
    pub fn arrange_backward_forward(&mut self, backward_id: NodeId, forward_id: NodeId) -> Result {
        let mut node_back = self.slots[backward_id.0].take().ok_or(())?;
        let mut node_fore = self.slots[forward_id.0].take().ok_or(())?;
        if node_back.foreward_node_id.is_some() {
            return Err(());
        }
        if node_fore.backward_node_id.is_some() {
            return Err(());
        }
        node_back.foreward_node_id = Some(forward_id);
        node_fore.backward_node_id = Some(backward_id);
        self.slots[backward_id.0].replace(node_back);
        self.slots[forward_id.0].replace(node_fore);
        Ok(())
    }

    /// Arrange nodes up-down.
    pub fn arrange_upper_lower(&mut self, upper: NodeId, lower: NodeId) -> Result {
        let mut node_upper = self.slots[upper.0].take().ok_or(())?;
        let mut node_lower = self.slots[lower.0].take().ok_or(())?;
        if node_upper.switch_node_id.is_some() {
            return Err(());
        }
        if node_lower.switch_node_id.is_some() {
            return Err(());
        }
        node_upper.switch_node_id = Some(lower);
        node_lower.switch_node_id = Some(upper);
        self.slots[upper.0].replace(node_upper);
        self.slots[lower.0].replace(node_lower);
        Ok(())
    }

    /// Err when a slot is None.
    pub fn build(self) -> Result<NodeMenu<T, N>> {
        if self.slots.iter().any(|slot| slot.is_none()) {
            return Err(());
        }
        let nodes = self.slots.map(|slot| slot.unwrap());
        Ok(NodeMenu { nodes })
    }

    fn find_empty_slot(&self) -> Option<usize> {
        for (i, val) in self.slots.iter().enumerate() {
            if val.is_none() {
                return Some(i);
            }
        }
        return None;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodeId(usize);

/// `T` is the content of the node. The content can be anything that
/// the display menchanism uses for display
pub struct Node<T> {
    /// id MUST match the index in [NodeMenu].
    value: Option<T>,
    backward_node_id: Option<NodeId>,
    foreward_node_id: Option<NodeId>,
    switch_node_id: Option<NodeId>,
}

impl<T> Node<T> {
    fn new() -> Node<T> {
        Self {
            value: None,
            backward_node_id: None,
            foreward_node_id: None,
            switch_node_id: None,
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate alloc;
    use alloc::vec;
    use alloc::vec::Vec;
    use core::array;

    use super::*;

    #[test]
    fn test_backward_forward() -> Result {
        let mut builder = NodeMenu::<(), 2>::builder();
        let node1 = builder.node()?;
        let node2 = builder.node()?;
        builder.arrange_backward_forward(node1, node2)?;
        let menu = builder.build()?;
        let mut current_node = menu.get_init_node_id();
        menu.move_node(&mut current_node, Dir::Backward);
        assert_eq!(current_node, node1);
        menu.move_node(&mut current_node, Dir::Switch);
        assert_eq!(current_node, node1);
        menu.move_node(&mut current_node, Dir::Foreward);
        assert_eq!(current_node, node2);
        menu.move_node(&mut current_node, Dir::Foreward);
        assert_eq!(current_node, node2);
        menu.move_node(&mut current_node, Dir::Switch);
        assert_eq!(current_node, node2);
        menu.move_node(&mut current_node, Dir::Backward);
        assert_eq!(current_node, node1);
        Ok(())
    }

    #[test]
    fn test_up_down() -> Result {
        let mut builder = NodeMenu::<(), 2>::builder();
        let node1 = builder.node()?;
        let node2 = builder.node()?;
        builder.arrange_upper_lower(node1, node2)?;
        let menu = builder.build()?;
        let mut current_node = menu.get_init_node_id();
        menu.move_node(&mut current_node, Dir::Backward);
        assert_eq!(current_node, node1);
        menu.move_node(&mut current_node, Dir::Switch);
        assert_eq!(current_node, node2);
        menu.move_node(&mut current_node, Dir::Foreward);
        assert_eq!(current_node, node2);
        menu.move_node(&mut current_node, Dir::Switch);
        assert_eq!(current_node, node1);
        menu.move_node(&mut current_node, Dir::Backward);
        assert_eq!(current_node, node1);
        Ok(())
    }

    #[test]
    fn test_iterate_forward() -> Result {
        let mut builder = NodeMenu::<(), 4>::builder();
        let nodes: [NodeId; 4] = array::from_fn(|_| builder.node().unwrap());
        for i in 0..(nodes.len() - 1) {
            builder.arrange_backward_forward(nodes[i], nodes[i + 1])?;
        }
        let menu = builder.build()?;
        let mut actual_nodes: Vec<NodeId> = Vec::new();
        for n in menu.iter_foreward(nodes[1]) {
            actual_nodes.push(n);
        }
        assert_eq!(actual_nodes, vec![nodes[1], nodes[2], nodes[3]]);
        Ok(())
    }
    #[test]
    fn test_iterate_backward() -> Result {
        let mut builder = NodeMenu::<(), 4>::builder();
        let nodes: [NodeId; 4] = array::from_fn(|_| builder.node().unwrap());
        for i in 0..(nodes.len() - 1) {
            builder.arrange_backward_forward(nodes[i], nodes[i + 1])?;
        }
        let menu = builder.build()?;
        let mut actual_nodes: Vec<NodeId> = Vec::new();
        for n in menu.iter_backward(nodes[2]) {
            actual_nodes.push(n);
        }
        assert_eq!(actual_nodes, vec![nodes[1], nodes[0]]);
        Ok(())
    }
}
