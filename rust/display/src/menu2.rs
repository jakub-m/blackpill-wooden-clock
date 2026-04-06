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
        MenuReactionType::None => Ok(()),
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
            Err(MenuActionListErr::ActionHandlerExecutionError) => {
                Err(ActError::ActionHandlerExecutionError)
            }
        },
    }
}

enum ActError {
    NoSuchMenuItem,
    NoSuchReaction,
    NoSuchActionHandler,
    ActionHandlerExecutionError,
}

trait Drawable<Output> {
    type Error;
    type State;
    fn draw(&self, state: &Self::State, output: &mut Output) -> Result<(), Self::Error>;
}

#[cfg(test)]
mod test {
    extern crate std;
    use embedded_graphics::text::Text;

    use super::*;
    use core::marker::PhantomData;
    use std::io;
    use std::string::String;
    use std::vec::Vec;

    struct AppState {
        foo_value: u8,
        bar_value: u8,
    }

    impl Default for AppState {
        fn default() -> Self {
            Self {
                foo_value: Default::default(),
                bar_value: Default::default(),
            }
        }
    }

    //impl<State, DrawableState, Output, T> Drawable<Output> for T
    //where
    //    T: AppStateWidget<State, DrawableState>,
    //{
    //    type Error = ();
    //    type State = DrawableState;

    //    fn draw(&self, state: &Self::State, output: &mut Output) -> Result<(), Self::Error> {
    //        todo!()
    //    }
    //}

    struct TextWidget {
        leading_spaces: usize,
    }

    impl<W: io::Write> Drawable<W> for TextWidget {
        type Error = ();
        type State = u8;

        fn draw(&self, state: &Self::State, output: &mut W) -> Result<(), Self::Error> {
            writeln!(
                output,
                "v={sp}{v}",
                sp = " ".repeat(self.leading_spaces),
                v = state,
            )
            .map_err(|_| ())
        }
    }

    /// Adapter to draw parts of the app state.
    struct AppStateWidget<Widget, StateAdapter> {
        /// The widget sed as the visual representation of the state.
        widget: Widget,
        /// Getter that takes part of the app state and translates it to the form
        /// used by the widget.
        state_adapter: StateAdapter,
    }

    impl<Output, Widget, StateAdapter> Drawable<Output> for AppStateWidget<Widget, StateAdapter>
    where
        Widget: Drawable<Output>,
        StateAdapter: for<'a> Fn(&'a AppState) -> &'a Widget::State,
    {
        type Error = Widget::Error;
        type State = AppState;

        fn draw(&self, state: &Self::State, output: &mut Output) -> Result<(), Self::Error> {
            self.widget.draw((self.state_adapter)(state), output)
        }
    }

    #[test]
    fn draw_something() {
        let app_state = AppState {
            foo_value: 3,
            ..Default::default()
        };

        fn get_foo(s: &AppState) -> &u8 {
            &s.foo_value
        }
        let foo = AppStateWidget {
            widget: TextWidget { leading_spaces: 2 },
            state_adapter: get_foo,
        };

        let mut out: Vec<u8> = Vec::new();
        foo.draw(&app_state, &mut out).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "v=  3\n");
    }
}

// DISPLAY
// renderers[current_menu_item].render(&mut left_side)
// menu_on_enter = ...
// if menu_on_enter {
//   renderers[menu_on_enter].render(&mut right_side)
// }
// if current_menu_item.has_other_on_
// renderers
// get_renderer(currenT_menu_item_id).render()
// Who is reponsible for "knowing" menu item display where? MenuStyle + top container.
