use gpui::{
    Action,
    private::{schemars::SchemaGenerator, serde_json::json},
};

#[derive(Clone, PartialEq, Action)]
#[action(namespace = test_only)]
struct Unit;

#[derive(Clone, PartialEq, Action)]
#[action(namespace = test_only)]
struct Braced {}

#[derive(Clone, PartialEq, Action)]
#[action(namespace = test_only)]
struct Tuple();

fn assert_builds<A: Action>(expected: A) {
    let action = A::build(json!({})).unwrap();
    assert!(action.partial_eq(&expected));
    assert!(A::action_json_schema(&mut SchemaGenerator::default()).is_none());
}

fn main() {
    assert_builds(Unit);
    assert_builds(Braced {});
    assert_builds(Tuple());
}
