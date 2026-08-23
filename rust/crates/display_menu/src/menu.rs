// TODO remove this. Wil ldo it differently.
//
#[macro_export]
macro_rules! incremental_consts {
    (@step $idx:expr,) => {};
    (@step $idx:expr, $name:ident $(, $rest:ident)*) => {
        pub const $name: usize = { $idx };
        display::incremental_consts!(@step $idx + 1, $($rest),*);
    };
    ($($name:ident),+ $(,)?) => {
        display::incremental_consts!(@step 0, $($name),+);
    };
}

#[derive(Clone, Copy)]
pub struct StateId(pub usize); // TODO this should not be public probably.

/// Contains array of [State]s.
/// `Output` is used to draw the state to (screen, stdout).
/// `State` is state of the app that is accessible, and can be modified, by a [MenuNode].
pub struct Menu<'a, State, Output, const N: usize> {
    pub current: StateId,
    pub states: [&'a MenuNode<'a, State, Output>; N],
}

impl<'a, State, Output, const N: usize> Menu<'a, State, Output, N> {
    // TODO return result
    pub fn draw(&self, state: &State, display: &mut Output) {
        let s = self.get_current_state();
        (s.draw)(state, display)
    }

    pub fn handle(&mut self, event: Handle, state: &mut State) {
        let s = self.get_current_state();
        let handler = match event {
            Handle::Left => &s.on_left,
            Handle::Right => &s.on_right,
            Handle::Switch => &s.on_switch,
        };
        match handler {
            OnChange::None => {}
            OnChange::State(next_state) => self.current = *next_state,
            OnChange::Action(action_handler) => action_handler(state),
        }
    }

    fn get_current_state(&self) -> &MenuNode<'a, State, Output> {
        self.states.get(self.current.0).unwrap() // TODO no unwrap. Add "must use result".
    }
}

pub enum OnChange<State> {
    None,
    State(StateId),
    Action(fn(&mut State)), // TODO return Result from Action Handler, must use return value.
}

/// If all the possible visual states of the menu are "nodes" this
/// is a single such a node.
pub struct MenuNode<'a, State, Output> {
    pub on_left: OnChange<State>,
    pub on_right: OnChange<State>,
    pub on_switch: OnChange<State>,
    // TODO return Result
    pub draw: &'a dyn Fn(&State, &mut Output),
}

#[derive(Debug, Clone, Copy)]
pub enum Handle {
    Left,
    Right,
    Switch,
}
