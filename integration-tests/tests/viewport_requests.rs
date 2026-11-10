//! With `viewport-requests-only` a gesture is a request to the host: the editor
//! reports it through `NodeEditorEvents` and writes no viewport property.

mod common;

use common::harness::{MinimalTestHarness, NodeEditorEvents};
use slint::{
    platform::{Key, PointerEventButton},
    ComponentHandle,
};
use std::{cell::RefCell, rc::Rc};

const BACKGROUND: (f32, f32) = (50.0, 50.0);
const NODE: (f32, f32) = (120.0, 180.0);
const MINIMAP_CENTER: (f32, f32) = (686.0, 508.0);
/// Logical pixels of pan per minimap pixel at zoom 1: the default graph
/// bounds' 1200 px height fills the minimap's 119 usable pixels.
const MINIMAP_PAN_PER_PIXEL: f32 = 1200.0 / 119.0;
/// The default `scroll-zoom-sensitivity`.
const SENSITIVITY: f32 = 0.002;

#[derive(Default)]
struct Requests {
    pans: Rc<RefCell<Vec<[f32; 2]>>>,
    zooms: Rc<RefCell<Vec<[f32; 3]>>>,
}

fn record_requests(harness: &MinimalTestHarness) -> Requests {
    let requests = Requests::default();
    let events = harness.window.global::<NodeEditorEvents>();
    events.on_viewport_pan_requested({
        let pans = requests.pans.clone();
        move |dx, dy| pans.borrow_mut().push([dx, dy])
    });
    events.on_viewport_zoom_requested({
        let zooms = requests.zooms.clone();
        move |factor, anchor_x, anchor_y| zooms.borrow_mut().push([factor, anchor_x, anchor_y])
    });
    requests
}

fn realize(harness: &MinimalTestHarness) {
    harness.window.show().unwrap();
    harness.pump_events();
    harness.pump_events();
    harness.window.invoke_focus_editor();
}

fn requests_harness() -> (MinimalTestHarness, Requests) {
    let harness = MinimalTestHarness::new();
    harness.window.set_viewport_requests_only(true);
    realize(&harness);
    let requests = record_requests(&harness);
    (harness, requests)
}

/// `[zoom, pan-x, pan-y]`.
fn view(harness: &MinimalTestHarness) -> [f32; 3] {
    [
        harness.window.get_zoom(),
        harness.window.get_pan_x(),
        harness.window.get_pan_y(),
    ]
}

fn assert_close(actual: &[f32], expected: &[f32]) {
    assert_eq!(actual.len(), expected.len());
    assert!(
        actual
            .iter()
            .zip(expected)
            .all(|(a, b)| (a - b).abs() < 1e-3),
        "{actual:?} is not {expected:?}"
    );
}

fn assert_pans_close(requests: &Requests, expected: &[[f32; 2]]) {
    let pans = requests.pans.borrow();
    assert_eq!(pans.len(), expected.len(), "{pans:?}");
    for (pan, want) in pans.iter().zip(expected) {
        assert_close(pan, want);
    }
}

fn middle_drag(harness: &MinimalTestHarness, requests: &Requests, start: (f32, f32)) {
    harness.mouse_down_button(start.0, start.1, PointerEventButton::Middle);
    assert!(requests.pans.borrow().is_empty());
    harness.mouse_move(start.0 + 10.0, start.1 + 4.0);
    harness.mouse_move(start.0 + 25.0, start.1 + 1.0);
    harness.mouse_up_button(start.0 + 25.0, start.1 + 1.0, PointerEventButton::Middle);
}

#[test]
fn with_requests_only_a_scroll_reports_a_pan_and_leaves_the_view() {
    let (harness, requests) = requests_harness();
    let before = view(&harness);

    harness.scroll(BACKGROUND.0, BACKGROUND.1, 40.0);

    assert_eq!(*requests.pans.borrow(), vec![[0.0, 40.0]]);
    assert!(requests.zooms.borrow().is_empty());
    assert_eq!(view(&harness), before);
}

#[test]
fn with_requests_only_a_modifier_scroll_reports_a_zoom_with_its_anchor() {
    let (harness, requests) = requests_harness();
    let before = view(&harness);

    harness.key_press(Key::Control);
    harness.scroll(BACKGROUND.0, BACKGROUND.1, 40.0);
    harness.key_release(Key::Control);

    assert!(requests.pans.borrow().is_empty());
    let zooms = requests.zooms.borrow();
    assert_eq!(zooms.len(), 1, "{zooms:?}");
    assert_close(
        &zooms[0],
        &[1.0 + 40.0 * SENSITIVITY, BACKGROUND.0, BACKGROUND.1],
    );
    assert_eq!(view(&harness), before);
}

#[test]
fn with_requests_only_a_middle_drag_reports_per_move_deltas() {
    let (harness, requests) = requests_harness();
    let before = view(&harness);

    middle_drag(&harness, &requests, BACKGROUND);

    // The per-move deltas sum to the travel, (25, 1); the release adds none.
    assert_pans_close(&requests, &[[10.0, 4.0], [15.0, -3.0]]);
    assert_eq!(view(&harness), before);
}

#[test]
fn with_requests_only_a_middle_drag_on_the_forced_marquee_surface_reports_the_same_deltas() {
    let (harness, requests) = requests_harness();
    let before = view(&harness);

    harness.key_press(Key::Control);
    middle_drag(&harness, &requests, NODE);
    harness.key_release(Key::Control);

    assert_pans_close(&requests, &[[10.0, 4.0], [15.0, -3.0]]);
    assert_eq!(view(&harness), before);
}

#[test]
fn by_default_gestures_report_no_request_and_apply_to_the_view() {
    let harness = MinimalTestHarness::new();
    realize(&harness);
    let requests = record_requests(&harness);

    harness.scroll(BACKGROUND.0, BACKGROUND.1, 40.0);
    assert_close(&view(&harness), &[1.0, 0.0, 40.0]);

    harness.key_press(Key::Control);
    harness.scroll(BACKGROUND.0, BACKGROUND.1, 40.0);
    harness.key_release(Key::Control);
    let zoom = 1.0 + 40.0 * SENSITIVITY;
    let pan_x = BACKGROUND.0 - BACKGROUND.0 * zoom;
    let pan_y = BACKGROUND.1 - (BACKGROUND.1 - 40.0) * zoom;
    assert_close(&view(&harness), &[zoom, pan_x, pan_y]);

    middle_drag(&harness, &requests, BACKGROUND);
    assert_close(&view(&harness), &[zoom, pan_x + 25.0, pan_y + 1.0]);

    assert!(requests.pans.borrow().is_empty());
    assert!(requests.zooms.borrow().is_empty());
}

fn minimap_harness() -> (MinimalTestHarness, Requests) {
    let harness = MinimalTestHarness::new();
    harness.window.set_viewport_requests_only(true);
    harness.window.set_focus_controls_enabled(true);
    realize(&harness);
    let requests = record_requests(&harness);
    (harness, requests)
}

#[test]
fn with_requests_only_a_minimap_drag_reports_per_move_pan_requests() {
    let (harness, requests) = minimap_harness();
    let before = view(&harness);
    let (x, y) = MINIMAP_CENTER;

    harness.mouse_down(x, y);
    harness.mouse_move(x + 20.0, y + 10.0);
    harness.mouse_move(x + 30.0, y + 10.0);
    harness.mouse_up(x + 30.0, y + 10.0);

    let k = MINIMAP_PAN_PER_PIXEL;
    assert_pans_close(&requests, &[[-20.0 * k, -10.0 * k], [-10.0 * k, 0.0]]);
    assert_eq!(view(&harness), before);
}

#[test]
fn with_requests_only_a_minimap_click_reports_the_centring_delta() {
    let (harness, requests) = minimap_harness();
    let before = view(&harness);
    let (x, y) = MINIMAP_CENTER;

    harness.mouse_down(x, y);
    harness.mouse_up(x, y);

    // The point is (82, 59) inside the minimap's padding, and the request
    // brings the world point under it to the centre of the 800 x 600 view.
    let k = MINIMAP_PAN_PER_PIXEL;
    assert_pans_close(&requests, &[[400.0 - 82.0 * k, 300.0 - 59.0 * k]]);
    assert_eq!(view(&harness), before);
}
