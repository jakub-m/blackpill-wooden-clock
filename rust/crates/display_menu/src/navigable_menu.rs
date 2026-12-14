//! The [Menu] is designed to work with knob-with-button controller. That is,
//! the user can control three directions (not four). Conventions and nomenclature:
//!
//! - a Level, controlled back and forth (turning the knob).
//! - a Bridge, switches betweenthe Levels (pressing the knob).
//! - a Bridge can be Up or Down. By convention, the initial level is the
//! up-most level.

/// Represents abstrace menu (with arbitrary values as the menu items) that can be
/// traversed backward, forward, and switched between.
/// - `N` is the maximum number of items in the menu (the menu is statically allocated).
/// - `T` is a type of a value hold by the items of the menu.
#[derive(Debug)]
pub struct Menu<T, const N: usize> {
    /// ID of the item is its index in the items array.
    menu_items: [MenuItem<T>; N],
}

impl<T, const N: usize> Menu<T, N> {
    pub fn builder() -> MenuBuilder<T, N> {
        MenuBuilder::new()
    }

    /// Starting cursor for navigation.
    pub fn get_init_item_id(&self) -> ItemId {
        ItemId(0)
    }

    /// Item the cursor currently points at.
    pub fn get_item_value(&self, item_id: ItemId) -> &Option<T> {
        &self.menu_items[item_id.0].value
    }

    pub fn get_bridge(&self, item_id: ItemId) -> Option<BridgeItemId> {
        self.menu_items[item_id.0].bridge_item_id
    }

    // If item cannot be moved, then do not modify item_id.
    // Return `true` if moved.
    pub fn navigate_mut(&self, current: &mut ItemId, dir: Dir) -> bool {
        match dir {
            Dir::Backward => {
                let s = &self.menu_items[current.0];
                if let Some(s) = s.backward_item_id {
                    *current = s;
                    true
                } else {
                    false
                }
            }
            Dir::Foreward => {
                let s = &self.menu_items[current.0];
                if let Some(s) = s.foreward_item_id {
                    *current = s;
                    true
                } else {
                    false
                }
            }
            Dir::Bridge => {
                let s = &self.menu_items[current.0];
                if let Some(s) = s.bridge_item_id {
                    *current = s.into();
                    true
                } else {
                    false
                }
            }
        }
    }

    /// Iterate in forward direction. The first item of the iterator is the
    /// starting item.
    pub fn iter_foreward(&self, item_id: ItemId) -> ItemForwardIterator<'_, T, N> {
        ItemForwardIterator {
            menu: self,
            item_to_be_returned: Some(item_id),
        }
    }

    /// Itearte backward. The start item is skipped.
    pub fn iter_backward(&self, item_id: ItemId) -> ItemBackwardIterator<'_, T, N> {
        ItemBackwardIterator {
            menu: self,
            current_item: Some(item_id),
        }
    }

    /// Iterate the level. That is, the part of the menu that can be traversed
    /// forward and backward.
    pub fn iter_level(&self, item_id: ItemId) -> ItemForwardIterator<'_, T, N> {
        let item_id = if let Some(i) = self.iter_backward(item_id).last() {
            i
        } else {
            item_id
        };
        ItemForwardIterator {
            menu: self,
            item_to_be_returned: Some(item_id),
        }
    }
}

pub struct ItemForwardIterator<'a, T, const N: usize> {
    menu: &'a Menu<T, N>,
    item_to_be_returned: Option<ItemId>,
}

impl<'a, T, const N: usize> Iterator for ItemForwardIterator<'a, T, N> {
    type Item = ItemId;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(n) = self.item_to_be_returned {
            let mut next_item = n;
            if self.menu.navigate_mut(&mut next_item, Dir::Foreward) {
                self.item_to_be_returned = Some(next_item);
            } else {
                self.item_to_be_returned = None;
            }
            Some(n)
        } else {
            None
        }
    }
}

// TODO remove not needdd
pub struct ItemBackwardIterator<'a, T, const N: usize> {
    menu: &'a Menu<T, N>,
    current_item: Option<ItemId>,
}

impl<'a, T, const N: usize> Iterator for ItemBackwardIterator<'a, T, N> {
    type Item = ItemId;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(n) = self.current_item {
            let mut next_item = n;
            if self.menu.navigate_mut(&mut next_item, Dir::Backward) {
                self.current_item = Some(next_item);
            } else {
                self.current_item = None;
            }
            self.current_item
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Dir {
    Backward,
    Foreward,
    Bridge,
}

type Result<T = ()> = core::result::Result<T, ()>;

pub struct MenuBuilder<T, const N: usize> {
    slots: [Option<MenuItem<T>>; N],
}

impl<T, const N: usize> MenuBuilder<T, N> {
    fn new() -> MenuBuilder<T, N> {
        MenuBuilder {
            slots: [const { None }; N],
        }
    }

    /// Will panic when there are not enough slots. Use with care!
    pub fn items<const K: usize>(&mut self) -> [ItemId; K] {
        let mut output = [ItemId(0); K];
        for i in 0..K {
            if let Some(slot_i) = self.find_empty_slot() {
                self.slots[slot_i] = Some(MenuItem::new());
                output[i] = ItemId(slot_i)
            } else {
                panic!("Not enough slots!")
            }
        }
        output
    }

    /// Create new item, insert it in the inner conainer, if there is space.
    pub fn item(&mut self) -> Result<ItemId> {
        let i = if let Some(i) = self.find_empty_slot() {
            i
        } else {
            return Err(());
        };

        self.slots[i] = Some(MenuItem::new());
        Ok(ItemId(i))
    }

    pub fn set_value(&mut self, item_id: ItemId, value: T) -> Result {
        let item = if let Some(ref mut item) = self.slots[item_id.0] {
            item
        } else {
            return Err(());
        };
        item.value.replace(value);
        Ok(())
    }

    /// Arrange items from backward to foreward.
    pub fn arrange_within_level(&mut self, item_ids: &[ItemId]) -> Result {
        let mut iter = item_ids.iter();
        let mut next_item_id: ItemId = if let Some(t) = iter.next() {
            *t
        } else {
            return Ok(());
        };
        let mut prev_item_id: ItemId;

        while let Some(t) = iter.next() {
            prev_item_id = next_item_id;
            next_item_id = *t;

            let mut prev_item = self.slots[prev_item_id.0].take().ok_or(())?;
            let mut next_item = self.slots[next_item_id.0].take().ok_or(())?;
            if prev_item.foreward_item_id.is_some() {
                return Err(());
            }
            if next_item.backward_item_id.is_some() {
                return Err(());
            }
            prev_item.foreward_item_id = Some(next_item_id);
            next_item.backward_item_id = Some(prev_item_id);
            self.slots[prev_item_id.0].replace(prev_item);
            self.slots[next_item_id.0].replace(next_item);
        }
        Ok(())
    }

    pub fn bridge(&mut self, item_id_upper: ItemId, item_id_lower: ItemId) -> Result {
        let mut id_upper = self.slots[item_id_upper.0].take().ok_or(())?;
        let mut id_lower = self.slots[item_id_lower.0].take().ok_or(())?;
        if id_upper.bridge_item_id.is_some() {
            return Err(());
        }
        if id_lower.bridge_item_id.is_some() {
            return Err(());
        }
        id_upper.bridge_item_id = Some(BridgeItemId::Lower(item_id_lower));
        id_lower.bridge_item_id = Some(BridgeItemId::Upper(item_id_upper));
        self.slots[item_id_upper.0].replace(id_upper);
        self.slots[item_id_lower.0].replace(id_lower);
        Ok(())
    }

    /// Err when a slot is None.
    pub fn build(self) -> Result<Menu<T, N>> {
        if self.slots.iter().any(|slot| slot.is_none()) {
            return Err(());
        }
        let items = self.slots.map(|slot| slot.unwrap());
        Ok(Menu { menu_items: items })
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
pub struct ItemId(usize);

/// `T` is the content of the item. The content can be anything that
/// the display menchanism uses for display
#[derive(Debug)]
pub struct MenuItem<T> {
    /// id MUST match the index in [Menu].
    value: Option<T>,
    backward_item_id: Option<ItemId>,
    foreward_item_id: Option<ItemId>,
    bridge_item_id: Option<BridgeItemId>,
}

#[derive(Debug, Clone, Copy)]
pub enum BridgeItemId {
    /// The parent has a bridge Up (the parent is lower).
    Upper(ItemId),
    /// The parent has a bridge Down (the parent is upper).
    Lower(ItemId),
}

impl From<BridgeItemId> for ItemId {
    fn from(value: BridgeItemId) -> Self {
        match value {
            BridgeItemId::Upper(t) => t,
            BridgeItemId::Lower(t) => t,
        }
    }
}

impl<T> MenuItem<T> {
    fn new() -> MenuItem<T> {
        Self {
            value: None,
            backward_item_id: None,
            foreward_item_id: None,
            bridge_item_id: None,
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
        let mut builder = Menu::<(), 2>::builder();
        let item1 = builder.item()?;
        let item2 = builder.item()?;
        builder.arrange_within_level(&[item1, item2])?;
        let menu = builder.build()?;
        let mut current_item = menu.get_init_item_id();
        menu.navigate_mut(&mut current_item, Dir::Backward);
        assert_eq!(current_item, item1);
        menu.navigate_mut(&mut current_item, Dir::Bridge);
        assert_eq!(current_item, item1);
        menu.navigate_mut(&mut current_item, Dir::Foreward);
        assert_eq!(current_item, item2);
        menu.navigate_mut(&mut current_item, Dir::Foreward);
        assert_eq!(current_item, item2);
        menu.navigate_mut(&mut current_item, Dir::Bridge);
        assert_eq!(current_item, item2);
        menu.navigate_mut(&mut current_item, Dir::Backward);
        assert_eq!(current_item, item1);
        Ok(())
    }

    #[test]
    fn test_up_down() -> Result {
        let mut builder = Menu::<(), 2>::builder();
        let item1 = builder.item()?;
        let item2 = builder.item()?;
        builder.bridge(item1, item2)?;
        let menu = builder.build()?;
        let mut current_item = menu.get_init_item_id();
        menu.navigate_mut(&mut current_item, Dir::Backward);
        assert_eq!(current_item, item1);
        menu.navigate_mut(&mut current_item, Dir::Bridge);
        assert_eq!(current_item, item2);
        menu.navigate_mut(&mut current_item, Dir::Foreward);
        assert_eq!(current_item, item2);
        menu.navigate_mut(&mut current_item, Dir::Bridge);
        assert_eq!(current_item, item1);
        menu.navigate_mut(&mut current_item, Dir::Backward);
        assert_eq!(current_item, item1);
        Ok(())
    }

    #[test]
    fn test_iterate_forward() -> Result {
        let mut builder = Menu::<(), 4>::builder();
        let items: [ItemId; 4] = array::from_fn(|_| builder.item().unwrap());
        for i in 0..(items.len() - 1) {
            builder.arrange_within_level(&[items[i], items[i + 1]])?;
        }
        let menu = builder.build()?;
        let mut actual_items: Vec<ItemId> = Vec::new();
        for n in menu.iter_foreward(items[1]) {
            actual_items.push(n);
        }
        assert_eq!(actual_items, vec![items[1], items[2], items[3]]);
        Ok(())
    }
    #[test]
    fn test_iterate_backward() -> Result {
        let mut builder = Menu::<(), 4>::builder();
        let items: [ItemId; 4] = array::from_fn(|_| builder.item().unwrap());
        for i in 0..(items.len() - 1) {
            builder.arrange_within_level(&[items[i], items[i + 1]])?;
        }
        let menu = builder.build()?;
        let mut actual_items: Vec<ItemId> = Vec::new();
        for n in menu.iter_backward(items[2]) {
            actual_items.push(n);
        }
        assert_eq!(actual_items, vec![items[1], items[0]]);
        Ok(())
    }
}
