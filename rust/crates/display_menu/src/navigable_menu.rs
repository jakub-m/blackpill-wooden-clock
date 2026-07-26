/// Represents abstrace menu (with arbitrary values in the nodes) that can be
/// traversed left, right and vertically.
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
            Dir::Left => {
                let s = &self.nodes[current.0];
                if let Some(s) = s.left_node_id {
                    *current = s;
                    true
                } else {
                    false
                }
            }
            Dir::Right => {
                let s = &self.nodes[current.0];
                if let Some(s) = s.right_node_id {
                    *current = s;
                    true
                } else {
                    false
                }
            }
            Dir::Vert => {
                let s = &self.nodes[current.0];
                if let Some(s) = s.vert_node_id {
                    *current = s;
                    true
                } else {
                    false
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Dir {
    Left,
    Right,
    Vert,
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

        self.slots[i] = Some(Node::new(i));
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
    pub fn arrange_left_right(&mut self, left_id: NodeId, right_id: NodeId) -> Result {
        let mut node_left = self.slots[left_id.0].take().ok_or(())?;
        let mut node_right = self.slots[right_id.0].take().ok_or(())?;
        if node_left.right_node_id.is_some() {
            return Err(());
        }
        if node_right.left_node_id.is_some() {
            return Err(());
        }
        node_left.right_node_id = Some(right_id);
        node_right.left_node_id = Some(left_id);
        self.slots[left_id.0].replace(node_left);
        self.slots[right_id.0].replace(node_right);
        Ok(())
    }

    /// Arrange nodes up-down.
    pub fn arrange_upper_lower(&mut self, upper: NodeId, lower: NodeId) -> Result {
        let mut node_upper = self.slots[upper.0].take().ok_or(())?;
        let mut node_lower = self.slots[lower.0].take().ok_or(())?;
        if node_upper.vert_node_id.is_some() {
            return Err(());
        }
        if node_lower.vert_node_id.is_some() {
            return Err(());
        }
        node_upper.vert_node_id = Some(lower);
        node_lower.vert_node_id = Some(upper);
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
    left_node_id: Option<NodeId>,
    right_node_id: Option<NodeId>,
    vert_node_id: Option<NodeId>,
}

impl<T> Node<T> {
    fn new(id: usize) -> Node<T> {
        Self {
            value: None,
            left_node_id: None,
            right_node_id: None,
            vert_node_id: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_left_right() -> Result {
        let mut builder = NodeMenu::<(), 2>::builder();
        let node1 = builder.node()?;
        let node2 = builder.node()?;
        builder.arrange_left_right(node1, node2)?;
        let menu = builder.build()?;
        let mut current_node = menu.get_init_node_id();
        menu.move_node(&mut current_node, Dir::Left);
        assert_eq!(current_node, node1);
        menu.move_node(&mut current_node, Dir::Vert);
        assert_eq!(current_node, node1);
        menu.move_node(&mut current_node, Dir::Right);
        assert_eq!(current_node, node2);
        menu.move_node(&mut current_node, Dir::Right);
        assert_eq!(current_node, node2);
        menu.move_node(&mut current_node, Dir::Vert);
        assert_eq!(current_node, node2);
        menu.move_node(&mut current_node, Dir::Left);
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
        menu.move_node(&mut current_node, Dir::Left);
        assert_eq!(current_node, node1);
        menu.move_node(&mut current_node, Dir::Vert);
        assert_eq!(current_node, node2);
        menu.move_node(&mut current_node, Dir::Right);
        assert_eq!(current_node, node2);
        menu.move_node(&mut current_node, Dir::Vert);
        assert_eq!(current_node, node1);
        menu.move_node(&mut current_node, Dir::Left);
        assert_eq!(current_node, node1);
        Ok(())
    }
}
