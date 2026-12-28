//! What a screen reader learns about a `PopupMenu` (#4130).

use crate::common;
use gpui_kit::component::{
    button::Button,
    menu::{DropdownMenu, PopupMenuItem},
};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Context, TestAppContext, Window, actions, div, prelude::*, px, size,
};

actions!(menu_a11y_test, [Choose]);

struct Sort;
impl Render for Sort {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(
                Button::new("sort")
                    .label("Sort")
                    .dropdown_menu(|menu, window, cx| {
                        menu.accessibility_label("Sort")
                            .label("Order")
                            .menu_with_check("Name", true, Box::new(Choose))
                            .menu_with_check("Date", false, Box::new(Choose))
                            .separator()
                            .submenu("Group by", window, cx, |menu, _, _| {
                                menu.menu("Kind", Box::new(Choose))
                            })
                            .separator()
                            .menu("Reset", Box::new(Choose))
                    }),
            )
    }
}

/// Each menu item in the last frame's accessibility tree, as its label,
/// zero-based position and set size, in position order.
fn accessible_menu_items(window: &Window) -> Vec<(String, Option<u64>, Option<u64>)> {
    let json = window.debug_a11y_tree_json().expect("accessibility tree");
    let tree: serde_json::Value = serde_json::from_str(&json).unwrap();
    let mut items: Vec<_> = tree["nodes"]
        .as_object()
        .unwrap()
        .values()
        .map(|node| &node["aria"])
        .filter(|aria| aria["role"] == "MenuItem")
        .map(|aria| {
            (
                aria["label"].as_str().unwrap_or_default().to_owned(),
                aria["position_in_set"].as_u64(),
                aria["size_of_set"].as_u64(),
            )
        })
        .collect();
    items.sort_by_key(|(_, position, _)| *position);
    items
}

fn active_item(window: &Window) -> Option<String> {
    let json = window.debug_a11y_tree_json().expect("accessibility tree");
    let tree: serde_json::Value = serde_json::from_str(&json).unwrap();
    let active = tree["active_descendant_focus"].as_str()?;
    tree["nodes"][active]["aria"]["label"]
        .as_str()
        .map(str::to_owned)
}

/// A screen reader names the menu and says where each item is, "2 of 4".
/// Separators only draw a line and group labels only title a group, so they
/// are neither announced as items nor counted, and a submenu is named after
/// the item that opens it.
#[gpui_kit::test]
fn a_menu_is_named_and_numbers_its_items_without_separators(cx: &mut TestAppContext) {
    // GPUI Fast's test window builds accessibility data only when asked to.
    // Re-run in a child so the flag is set before any frame, without changing
    // the process environment during parallel tests.
    if std::env::var("GPUI_A11Y_ACTIVE").as_deref() != Ok("1") {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "menu_a11y::a_menu_is_named_and_numbers_its_items_without_separators",
                "--nocapture",
            ])
            .env("GPUI_A11Y_ACTIVE", "1")
            .status()
            .unwrap();
        assert!(status.success(), "accessibility check failed: {status}");
        return;
    }

    cx.update(gpui_kit::init);
    let (handle, _) =
        common::open_window(cx, Some(size(px(640.), px(480.))), |_, cx| cx.new(|_| Sort));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("sort", cx);
        window.render_frame(cx);

        assert_eq!(window.find("popup-menu").label(), Some("Sort"));
        let menu = window.within("popup-menu");
        assert_eq!(menu.find(3usize).role(), None, "separator");
        assert_eq!(menu.find(5usize).role(), None, "separator");
        assert_eq!(menu.find(0usize).role(), None, "group label");
        let item = |label: &str, position| (label.to_owned(), Some(position), Some(4));
        assert_eq!(
            accessible_menu_items(window),
            [
                item("Name", 0),
                item("Date", 1),
                item("Group by", 2),
                item("Reset", 3),
            ]
        );

        window.press("home", cx);
        window.render_frame(cx);
        assert_eq!(active_item(window).as_deref(), Some("Name"));
        window.press("down", cx);
        window.render_frame(cx);
        assert_eq!(active_item(window).as_deref(), Some("Date"));

        window.within("popup-menu").click(4usize, cx);
        window.render_frame(cx);
        assert_eq!(
            window.within("submenu").find("popup-menu").label(),
            Some("Group by")
        );
    })
    .unwrap();
}

/// A menu with a palette of colors; the colors named in the field are
/// checked.
struct Tag(&'static [&'static str]);
impl Render for Tag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let checked = self.0;
        div().size_full().child(
            Button::new("tag")
                .label("Tag")
                .dropdown_menu(move |menu, _, _| {
                    menu.menu("Rename", Box::new(Choose))
                        .separator()
                        .palette(
                            "Color",
                            ["Red", "Green", "Blue"].into_iter().map(|name| {
                                PopupMenuItem::element(|_, _| div().size(px(20.)))
                                    .accessibility_label(name)
                                    .checked(checked.contains(&name))
                            }),
                        )
                        .menu("Delete", Box::new(Choose))
                }),
        )
    }
}

/// A screen reader reads a row of choices as a group named after the row,
/// holding one radio item per choice, and follows the highlight across it.
/// The row is not an item of the menu, so the items around it are numbered
/// without it. With more than one choice checked, the choices are checkbox
/// items.
#[gpui_kit::test]
fn a_palette_is_a_group_of_radio_items_that_follows_the_highlight(cx: &mut TestAppContext) {
    if std::env::var("GPUI_A11Y_ACTIVE").as_deref() != Ok("1") {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "menu_a11y::a_palette_is_a_group_of_radio_items_that_follows_the_highlight",
                "--nocapture",
            ])
            .env("GPUI_A11Y_ACTIVE", "1")
            .status()
            .unwrap();
        assert!(status.success(), "accessibility check failed: {status}");
        return;
    }

    cx.update(gpui_kit::init);
    let (handle, _) = common::open_window(cx, Some(size(px(640.), px(480.))), |_, cx| {
        cx.new(|_| Tag(&["Green"]))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("tag", cx);
        window.render_frame(cx);

        let menu = window.within("popup-menu");
        assert_eq!(menu.find(2usize).role(), Some(gpui_kit::Role::Group));
        assert_eq!(menu.find(2usize).label(), Some("Color"));
        for (ix, (name, checked)) in [("Red", false), ("Green", true), ("Blue", false)]
            .into_iter()
            .enumerate()
        {
            let choice = menu.find(("choice", ix));
            assert_eq!(choice.role(), Some(gpui_kit::Role::MenuItemRadio));
            assert_eq!(choice.label(), Some(name));
            assert_eq!(choice.checked(), Some(checked));
        }
        let item = |label: &str, position| (label.to_owned(), Some(position), Some(2));
        assert_eq!(
            accessible_menu_items(window),
            [item("Rename", 0), item("Delete", 1)]
        );

        // The menu opens on its current value: the palette's.
        assert_eq!(active_item(window).as_deref(), Some("Green"));
        window.press("right", cx);
        window.render_frame(cx);
        assert_eq!(active_item(window).as_deref(), Some("Blue"));
    })
    .unwrap();

    let (handle, _) = common::open_window(cx, Some(size(px(640.), px(480.))), |_, cx| {
        cx.new(|_| Tag(&["Red", "Blue"]))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("tag", cx);
        window.render_frame(cx);
        let role = window.within("popup-menu").find(("choice", 0usize)).role();
        assert_eq!(role, Some(gpui_kit::Role::MenuItemCheckBox));
    })
    .unwrap();
}
