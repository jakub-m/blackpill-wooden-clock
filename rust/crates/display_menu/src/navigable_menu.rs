#[allow(dead_code)] // TODO remove
pub struct NodeMenu<T, const N: usize> {
    /// ID of the node is its index in the nodes array.
    nodes: [Node<T>; N],
}

/// Cursor into a [NodeMenu]: the currently-focused node.
struct State {
    node_id: usize,
}

#[allow(dead_code)] // TODO remove
impl<T, const N: usize> NodeMenu<T, N> {
    fn builder() -> NodeMenuBuilder<T, N> {
        todo!()
    }

    /// Starting cursor for navigation.
    pub fn get_init_node_id(&self) -> NodeId {
        NodeId(0)
    }

    /// Node the cursor currently points at.
    fn get_node(&self, state: &State) -> &Node<T> {
        todo!()
    }

    pub fn move_node(&self, node_id: &mut NodeId, dir: Dir) {
        match dir {
            Dir::Left => {
                let s = &self.nodes[node_id.0];
                if let Some(s) = s.left_node_id {
                    *node_id = s;
                }
            }
            Dir::Right => {
                let s = &self.nodes[node_id.0];
                if let Some(s) = s.right_node_id {
                    *node_id = s;
                }
            }
            Dir::Vert => {
                todo!();
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Dir {
    Left,
    Right,
    Vert,
}

struct NodeMenuBuilder<T, const N: usize> {
    slots: [Option<Node<T>>; N],
}

type Result<T = ()> = core::result::Result<T, ()>;

#[allow(dead_code)] // TODO remove
impl<T, const N: usize> NodeMenuBuilder<T, N> {
    /// Create new node, insert it in the inner conainer, if there is space.
    fn new_node(&mut self) -> Result<NodeId> {
        let i = if let Some(i) = self.find_empty_slot() {
            i
        } else {
            return Err(());
        };

        self.slots[i] = Some(Node::new(i));
        Ok(NodeId(i))
    }

    /// Arrange nodes sideways.
    fn arrange_left_right(&mut self, left: NodeId, right: NodeId) -> Result {
        let mut node_left = self.slots[left.0].take().ok_or(())?;
        let mut node_right = self.slots[right.0].take().ok_or(())?;
        if node_left.right_node_id.is_some() {
            return Err(());
        }
        if node_right.left_node_id.is_some() {
            return Err(());
        }
        node_left.right_node_id = Some(right);
        node_right.left_node_id = Some(left);
        self.slots[left.0].replace(node_left);
        self.slots[right.0].replace(node_right);
        Ok(())
    }

    /// Arrange nodes up-down.
    fn arrange_upper_lower(&mut self, upper: NodeId, lower: NodeId) -> Result {
        let mut node_upper = self.slots[upper.0].take().ok_or(())?;
        let mut node_lower = self.slots[lower.0].take().ok_or(())?;
        if node_upper.lower_node_id.is_some() {
            return Err(());
        }
        if node_lower.upper_node_id.is_some() {
            return Err(());
        }
        node_upper.lower_node_id = Some(lower);
        node_lower.upper_node_id = Some(upper);
        self.slots[upper.0].replace(node_upper);
        self.slots[lower.0].replace(node_lower);
        Ok(())
    }

    fn build(self) -> NodeMenu<T, N> {
        todo!()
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

#[derive(Clone, Copy)]
struct NodeId(usize);

/// `T` is the content of the node. The content can be anything that
/// the display menchanism uses for display
struct Node<T> {
    /// id MUST match the index in [NodeMenu].
    id: NodeId,
    value: Option<T>,
    left_node_id: Option<NodeId>,
    right_node_id: Option<NodeId>,
    upper_node_id: Option<NodeId>,
    lower_node_id: Option<NodeId>,
}

impl<T> Node<T> {
    fn new(id: usize) -> Node<T> {
        Self {
            value: None,
            id: NodeId(id),
            left_node_id: None,
            right_node_id: None,
            upper_node_id: None,
            lower_node_id: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test() -> Result {
        let mut builder = NodeMenu::<(), 6>::builder();
        let node1 = builder.new_node()?;
        let node2 = builder.new_node()?;
        builder.arrange_left_right(node1, node2)?;
        let menu = builder.build();
        let mut current_node = menu.get_init_node_id();
        menu.move_node(&mut current_node, Dir::Left);
        todo!()
        // let menu = builder.build();
        // let mut state = menu.get_init_state();
        // menu.get_node(&state);
        // Ok(())
    }
}
