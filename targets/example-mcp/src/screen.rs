//! The order-entry window the stand shows for each order, read whole as a
//! UI tree by `screen_read` and acted on by `screen_press`, as a local
//! service that serves the screens of a person's machine does.
//!
//! The tree has what makes such a window hard to fingerprint: a clock whose
//! text changes at every read, and a list whose number of items changes. A
//! press names its control by a strict locator, role and name exactly, with
//! the resource id and the position among the matches when given; a locator
//! that matches nothing, or several with no position, is refused with a code
//! and presses nothing. Nothing is ever found by text alone or by place.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::store::StoredOrder;

/// One change to the window, as an update of the application makes. A
/// change is silent: the tool list stays as it was.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScreenChange {
    /// The control with this resource id is given another name.
    ControlRenamed {
        /// The control's resource id, such as `submit`.
        control: String,
        /// Its new name.
        name: String,
    },
    /// A button `Print` appears beside the others: the window changed
    /// where no step acts.
    ControlAdded,
    /// A second control with the same role, name, and resource id as this
    /// one appears beside it.
    ControlDoubled {
        /// The control's resource id.
        control: String,
    },
}

/// The code of a press whose locator matches nothing.
pub const NO_MATCH: &str = "no_match";
/// The code of a press whose locator matches several controls and names
/// no position among them.
pub const SEVERAL_MATCHES: &str = "several_matches";

fn bounds(x: u32, y: u32, w: u32, h: u32) -> Value {
    json!({"x": x, "y": y, "width": w, "height": h})
}

fn node(role: &str, name: &str, resource_id: &str, at: Value) -> Value {
    json!({"role": role, "name": name, "resource_id": resource_id, "bounds": at, "children": []})
}

/// The window of `order` at the `read`-th call to the stand.
#[must_use]
pub fn window(order: &StoredOrder, read: u64, changes: &[ScreenChange]) -> Value {
    let seconds = read % 60;
    let lines: Vec<Value> = (0..=(read % 3))
        .map(|line| {
            json!({
                "role": "list_item",
                "name": format!("Line {}", line + 1),
                "bounds": bounds(10, 60 + 20 * u32::try_from(line).unwrap_or(0), 300, 20),
                "children": []
            })
        })
        .collect();
    let mut customer = node(
        "text_field",
        "Customer",
        "customer",
        bounds(10, 140, 300, 24),
    );
    customer["value"] = json!(order.customer);
    let mut controls = vec![
        node(
            "text",
            &format!("Updated 09:30:{seconds:02}"),
            "clock",
            bounds(10, 10, 200, 20),
        ),
        json!({
            "role": "list",
            "name": "Lines",
            "resource_id": "lines",
            "bounds": bounds(10, 60, 300, 80),
            "children": lines
        }),
        customer,
        node("text_field", "Note", "note", bounds(10, 170, 300, 24)),
        node("button", "Submit", "submit", bounds(10, 210, 80, 24)),
        node("button", "Cancel", "cancel", bounds(100, 210, 80, 24)),
    ];
    for change in changes {
        match change {
            ScreenChange::ControlRenamed { control, name } => {
                for each in &mut controls {
                    if each["resource_id"] == control.as_str() {
                        each["name"] = json!(name);
                    }
                }
            }
            ScreenChange::ControlAdded => {
                controls.push(node("button", "Print", "print", bounds(190, 210, 80, 24)));
            }
            ScreenChange::ControlDoubled { control } => {
                if let Some(found) = controls
                    .iter()
                    .find(|each| each["resource_id"] == control.as_str())
                    .cloned()
                {
                    controls.push(found);
                }
            }
        }
    }
    json!({
        "role": "window",
        "name": format!("Order {}", order.order_id),
        "resource_id": "order_window",
        "bounds": bounds(0, 0, 400, 260),
        "children": controls
    })
}

/// A strict locator as a press is given it.
#[derive(Debug)]
pub struct Target<'a> {
    role: &'a str,
    name: &'a str,
    resource_id: Option<&'a str>,
    nth: Option<usize>,
}

impl<'a> Target<'a> {
    /// Reads a locator: `role` and `name` as text, `resource_id` as text
    /// when given, `nth` as a whole number when given, and nothing else.
    ///
    /// # Errors
    ///
    /// A sentence saying what is wrong with it.
    pub fn of(value: &'a Value) -> Result<Self, String> {
        let Some(object) = value.as_object() else {
            return Err("The argument target must be an object.".to_owned());
        };
        if let Some(other) = object
            .keys()
            .find(|key| !["role", "name", "resource_id", "nth"].contains(&key.as_str()))
        {
            return Err(format!("The target has no member {other}."));
        }
        let text = |key: &str| object.get(key).and_then(Value::as_str);
        let (Some(role), Some(name)) = (text("role"), text("name")) else {
            return Err("The target needs a role and a name.".to_owned());
        };
        let nth = match object.get("nth") {
            None | Some(Value::Null) => None,
            Some(nth) => Some(
                nth.as_u64()
                    .and_then(|nth| usize::try_from(nth).ok())
                    .ok_or("The target's nth must be a whole number.")?,
            ),
        };
        Ok(Self {
            role,
            name,
            resource_id: text("resource_id"),
            nth,
        })
    }

    fn matches(&self, node: &Map<String, Value>) -> bool {
        let text = |key: &str| node.get(key).and_then(Value::as_str);
        text("role") == Some(self.role)
            && text("name").unwrap_or_default() == self.name
            && self
                .resource_id
                .is_none_or(|wanted| text("resource_id") == Some(wanted))
    }
}

fn walk<'a>(node: &'a Value, target: &Target<'_>, found: &mut Vec<&'a Map<String, Value>>) {
    let Some(object) = node.as_object() else {
        return;
    };
    if target.matches(object) {
        found.push(object);
    }
    for child in object
        .get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        walk(child, target, found);
    }
}

/// The one control of `tree` the locator names, in the order of the tree,
/// or the code of the refusal: nothing matched, or several did and no
/// position was named.
///
/// # Errors
///
/// [`NO_MATCH`] or [`SEVERAL_MATCHES`].
pub fn locate<'a>(
    tree: &'a Value,
    target: &Target<'_>,
) -> Result<&'a Map<String, Value>, &'static str> {
    let mut found = Vec::new();
    walk(tree, target, &mut found);
    match (target.nth, found.len()) {
        (_, 0) => Err(NO_MATCH),
        (None, 1) => Ok(found[0]),
        (None, _) => Err(SEVERAL_MATCHES),
        (Some(nth), _) => found.get(nth).copied().ok_or(NO_MATCH),
    }
}

/// The definitions of the window's tools, listed when the stand serves
/// screens.
#[must_use]
pub fn definitions() -> Vec<Value> {
    let object = |properties: Value, required: &[&str]| {
        json!({
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false
        })
    };
    vec![
        json!({
            "name": "screen_read",
            "title": "Read an order's window",
            "description": "Returns the order-entry window of one order as a UI tree.",
            "inputSchema": object(json!({"order_id": {"type": "string"}}), &["order_id"]),
            "outputSchema": object(json!({"tree": {"type": "object"}}), &["tree"]),
            "annotations": {"readOnlyHint": true}
        }),
        json!({
            "name": "screen_press",
            "title": "Press a control of an order's window",
            "description": "Presses the one control the target names. Pressing Submit submits a draft order.",
            "inputSchema": object(json!({
                "order_id": {"type": "string"},
                "target": object(json!({
                    "role": {"type": "string"},
                    "name": {"type": "string"},
                    "resource_id": {"type": "string"},
                    "nth": {"type": "integer"}
                }), &["role", "name"])
            }), &["order_id", "target"]),
            "outputSchema": object(json!({
                "order_id": {"type": "string"},
                "pressed": {"type": "string"}
            }), &["order_id", "pressed"]),
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": false}
        }),
    ]
}
