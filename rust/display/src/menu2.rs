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

/// [MenuRelation] tells how one item in the menu relates to other items. e.g. on back, move to other item, on fore, act.
struct MenuReaction {
    on_back: MenuReactionType,
    on_fore: MenuReactionType,
    on_enter: MenuReactionType,
}

enum MenuReactionType {
    None,
    Item(MenuItemId),
    Action(MenuActionId),
}

impl Default for MenuReaction {
    fn default() -> Self {
        Self {
            on_back: MenuReactionType::None,
            on_fore: MenuReactionType::None,
            on_enter: MenuReactionType::None,
        }
    }
}

/// Position in the [Transition]s corresponds to [MenuItemId].
struct ReactionListRef<'a>(&'a [MenuReaction]);

impl<'a> ReactionListRef<'a> {
    fn get(&self, id: MenuItemId) -> Option<&'a MenuReaction> {
        self.0.get(id.0)
    }
}

#[derive(Debug, Clone, Copy)]
enum UserAction {
    Fore,
    Back,
    Enter,
}

/// Id in the slice is [MenuActionId].
struct MenuActionHandlerListRef<'a, Handler>(&'a [Handler]);

impl<'a, H> MenuActionHandlerListRef<'a, H> {
    fn execute<S>(&self, id: MenuActionId, state: &mut S) -> Result<(), MenuActionListErr>
    where
        H: MenuActionHandler<S>,
    {
        //self.0.get(id.0).ok_or(())?.execute(state)
        if let Some(a) = self.0.get(id.0) {
            if let Err(_) = a.execute(state) {
                Err(MenuActionListErr::ActionHandlerExecutionError)
            } else {
                Ok(())
            }
        } else {
            Err(MenuActionListErr::NoSuchActionHandler)
        }
    }
}

enum MenuActionListErr {
    NoSuchActionHandler,
    ActionHandlerExecutionError,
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
    user_action: UserAction,
    reactions: &ReactionListRef,
    menu_actions: &MenuActionHandlerListRef<Handler>,
) -> Result<(), ActError>
where
    State: CurrentMenuItemIdGetter,
    Handler: MenuActionHandler<State>,
{
    let current_menu_item = state.get_current_menu();
    let reaction = if let Some(t) = reactions.get(current_menu_item) {
        match user_action {
            UserAction::Fore => &t.on_fore,
            UserAction::Back => &t.on_back,
            UserAction::Enter => &t.on_enter,
        }
    } else {
        return Err(ActError::NoSuchReaction);
    };

    match reaction {
        MenuReactionType::None => Ok(())
        MenuReactionType::Item(target_menu) => {
            if let Err(()) = state.set_current_menu(*target_menu) {
                Err(ActError::NoSuchMenuItem)
            } else {
                Ok(())
            }
        }
        MenuReactionType::Action(menu_action) => match menu_actions.execute(*menu_action, state) {
            Ok(()) => Ok(()),
            Err(MenuActionListErr::NoSuchActionHandler) => Err(ActError::NoSuchActionHandler),
            Err(MenuActionListErr::ActionHandlerExecutionError) => Err(ActError::ActionHandlerExecutionError),
        },
    }
}

enum ActError {
    NoSuchMenuItem,
    NoSuchReaction,
    NoSuchActionHandler,
    ActionHandlerExecutionError,
}
