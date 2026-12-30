use gpui::{
    Action, actions,
    private::{
        schemars::{self, JsonSchema, SchemaGenerator},
        serde::Deserialize,
        serde_json::{Value, json},
    },
};
use gpui_macros::register_action;

actions!(
    test_only,
    [
        SomeAction,
        /// Documented action
        SomeActionWithDocs,
    ]
);

actions!(test_only, [WithoutTrailingComma, OnOneLine]);

#[derive(Clone, PartialEq, Deserialize, JsonSchema, Action)]
#[action(namespace = test_only)]
#[serde(crate = "gpui::private::serde", deny_unknown_fields)]
struct ActionWithData {
    count: usize,
}

#[derive(Clone, PartialEq)]
struct RegisterableAction {}

register_action!(RegisterableAction);

impl Action for RegisterableAction {
    fn boxed_clone(&self) -> Box<dyn Action> {
        unimplemented!()
    }

    fn partial_eq(&self, _action: &dyn Action) -> bool {
        unimplemented!()
    }

    fn name(&self) -> &'static str {
        unimplemented!()
    }

    fn name_for_type() -> &'static str {
        unimplemented!()
    }

    fn build(_value: Value) -> gpui::Result<Box<dyn Action>> {
        unimplemented!()
    }
}

fn main() {
    assert_eq!(SomeAction.name(), "test_only::SomeAction");
    assert_eq!(
        SomeActionWithDocs::documentation(),
        Some("Documented action")
    );

    let action = ActionWithData::build(json!({ "count": 3 })).unwrap();
    assert!(action.partial_eq(&ActionWithData { count: 3 }));
    assert!(ActionWithData::build(json!({ "unknown": 3 })).is_err());
    assert!(ActionWithData::action_json_schema(&mut SchemaGenerator::default()).is_some());
}
