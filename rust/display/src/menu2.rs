//! Separate concepts:
//! - Display layout (e.g. left and right vertical panels)
//! - State of each vertical panel (can be a selectable panel, but can be a value)
//! - Rendering of the panels is independent and external to the state and the definition of the menus (with some handlers, and adapters for the state)
#![allow(dead_code)]

/// Identifier of the menu item.
#[derive(Debug, Clone, Copy)]
struct MenuItemId(usize);

/// Identifier of menu _action_.
#[derive(Debug, Clone, Copy)]
struct MenuActionId(usize);

enum TransitionType {
    None,
    Item(MenuItemId),
    Action(MenuActionId),
}

/// [Transition] tells how one item in the menu relates to other items. e.g. on left, move to other item.
struct Transition {
    on_back: TransitionType,
    on_fore: TransitionType,
    on_enter: TransitionType,
}

impl Default for Transition {
    fn default() -> Self {
        Self {
            on_back: TransitionType::None,
            on_fore: TransitionType::None,
            on_enter: TransitionType::None,
        }
    }
}

/// Position in the [Transition]s corresponds to [MenuItemId].
struct TransitionListRef<'a>(&'a [Transition]);

impl<'a> TransitionListRef<'a> {
    fn get(&self, id: MenuItemId) -> Option<&'a Transition> {
        self.0.get(id.0)
    }
}

#[derive(Debug, Clone, Copy)]
enum Action {
    Fore,
    Back,
    Enter,
}

/// Id in [Action] slice is [MenuActionId].
struct MenuActionListRef<'a, Handler>(&'a [Handler]);

impl<'a, H> MenuActionListRef<'a, H> {
    fn execute<S>(&self, id: MenuActionId, state: &mut S) -> Result<(), ()>
    where
        H: MenuActionHandler<S>,
    {
        self.0.get(id.0).ok_or(())?.execute(state)
    }
}

trait MenuActionHandler<State> {
    fn execute(&self, state: &mut State) -> Result<(), ()>;
}

trait CurrentMenuItemIdGetter {
    fn get_current_menu(&self) -> MenuItemId;
    fn set_current_menu(&mut self, id: MenuItemId) -> Result<(), ()>;
}

fn act<State, Handler>(
    state: &mut State,
    action: Action,
    transitions: &TransitionListRef,
    menu_actions: &MenuActionListRef<Handler>,
) -> Result<(), ActError>
where
    State: CurrentMenuItemIdGetter,
    Handler: MenuActionHandler<State>,
{
    let current_menu_item = state.get_current_menu();
    let transition = if let Some(t) = transitions.get(current_menu_item) {
        match action {
            Action::Fore => &t.on_fore,
            Action::Back => &t.on_back,
            Action::Enter => &t.on_enter,
        }
    } else {
        return Err(ActError::NoSuchTransition);
    };

    match transition {
        TransitionType::None => {}
        TransitionType::Item(target_menu) => {
            if let Err(()) = state.set_current_menu(*target_menu) {
                return Err(ActError::NoSuchMenuItem);
            }
        }
        TransitionType::Action(menu_action) => {
            if let Err(()) = menu_actions.execute(*menu_action, state) {
                return Err(ActError::MenuActionFailer);
            }
            todo!()
        }
    };
    todo!()
}

enum ActError {
    NoSuchMenuItem,
    NoSuchTransition,
    MenuActionFailer,
}
