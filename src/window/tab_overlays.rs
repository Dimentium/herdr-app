//! Overlays over one tab: `openOverlay({ tab })`. One belongs to its tab: it
//! shows, dims and holds the keyboard only while that tab is on screen, so the
//! rest of the window stays usable. A tab has one at most. Esc is its content's
//! (a terminal, a page, a mod). The close keys close it only with `closeKeys`,
//! and never the tab under it.

use super::*;

impl AppWindow {
    /// The overlay over `tab`.
    pub(super) fn tab_overlay(&self, tab: &str) -> Option<&Overlay> {
        self.overlays.iter().find(|o| o.tab.as_deref() == Some(tab))
    }

    /// The overlay over the tab on screen.
    fn shown_tab_overlay(&self) -> Option<&Overlay> {
        if !self.shows_tab() {
            return None;
        }
        self.tab_overlay(&self.model.active_tab()?.id)
    }

    /// The overlay the keyboard belongs to: the top dialog or popup of the
    /// window, else the overlay over the shown tab.
    pub(super) fn key_overlay(&self) -> Option<&Overlay> {
        self.overlays.iter().rev().find(|o| o.tab.is_none() && o.kind.modal_keys()).or_else(|| self.shown_tab_overlay())
    }

    /// What takes the keyboard in an overlay: its first terminal over a tab, else its frame.
    pub(super) fn overlay_focus(&self, o: &Overlay) -> FocusHandle {
        o.tab.as_ref()
            .and(o.layout.as_ref())
            .and_then(|l| l.visible_blocks().into_iter().find_map(|n| self.terms.get(&n.id)))
            .map_or_else(|| o.focus.clone(), |t| t.focus.clone())
    }

    /// Why an overlay can't open over `tab`.
    pub(super) fn tab_overlay_refusal(&self, tab: &str) -> Option<String> {
        if self.model.tab(tab).is_none() {
            return Some(format!("no such tab {tab:?}"));
        }
        self.tab_overlay(tab).map(|_| "this tab has an overlay already".to_owned())
    }

    /// Why a script's `overlay.open` can't open `spec`.
    pub(super) fn overlay_refusal(&self, spec: &Value) -> Option<String> {
        match (Self::arg(spec, "mod"), spec.get("layout")) {
            (Some(name), None) if self.view_mod(name).is_none() => return Some(format!("no mod folder {name:?}")),
            (None, Some(layout)) => {
                if let Err(e) = serde_json::from_value::<Node>(layout.clone()) {
                    return Some(format!("layout: {e}"));
                }
            }
            (Some(_), None) => {}
            _ => return Some("overlay.open needs mod or layout, one of them".into()),
        }
        self.tab_overlay_refusal(Self::arg(spec, "tab")?)
    }

    /// Overlays go with their tab.
    pub(super) fn drop_orphan_tab_overlays(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let gone: Vec<String> = self.overlays.iter().filter(|o| o.tab.as_deref().is_some_and(|t| self.model.tab(t).is_none())).map(|o| o.id.clone()).collect();
        for id in gone {
            self.remove_overlay(&id, window, cx);
        }
    }

    /// Hands the keyboard over when another tab's overlay, or none, is on screen.
    pub(super) fn sync_tab_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.shown_tab_overlay().map(|o| o.id.clone());
        if shown != self.synced_tab_overlay {
            self.synced_tab_overlay = shown;
            self.restore_focus(window, cx);
        }
    }

    /// Adds `overlay` (its id, or null) to the tabs of a space's JSON.
    pub(super) fn mark_tab_overlays(&self, mut space: Value) -> Value {
        for tab in space.get_mut("tabs").and_then(Value::as_array_mut).into_iter().flatten() {
            tab["overlay"] = json!(tab["id"].as_str().and_then(|id| self.tab_overlay(id)).map(|o| &o.id));
        }
        space
    }

    /// Drawn inside the tab's block, so its size is a share of the tab.
    pub(super) fn render_tab_overlay(&self, tab: &str, rendered_dividers: &mut HashSet<(String, usize)>, cx: &mut Context<Self>) -> Option<AnyElement> {
        let o = self.tab_overlay(tab)?;
        let content = match &o.layout {
            Some(l) => self.render_node(l, &HashSet::new(), None, corners::Scope::Disabled, rendered_dividers, cx),
            None => self.render_slot(&o.slot, cx),
        };
        let span = |v: f32| if v <= 1.0 { relative(v) } else { DefiniteLength::from(settings::z(v)) };
        let body = div()
            .id(SharedString::from(format!("ov-{}", o.id)))
            .track_focus(&o.focus)
            .w(span(o.size.width))
            .h(span(o.size.height))
            .max_w_full()
            .max_h_full()
            .when(!o.bare, |d| d.bg(c("popover")).border_1().border_color(c("border")).rounded(settings::z(8.0)).shadow_lg())
            .overflow_hidden()
            .flex()
            .child(content);
        Some(
            div()
                .absolute()
                .inset_0()
                .bg(hsla(0.0, 0.0, 0.0, 0.35))
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                // A press beside it neither closes it nor takes its keyboard.
                .on_any_mouse_down(cx.listener(|_, _, window, cx| {
                    cx.stop_propagation();
                    cx.defer_in(window, |this, window, cx| this.restore_focus(window, cx));
                }))
                .child(body)
                .into_any_element(),
        )
    }
}
