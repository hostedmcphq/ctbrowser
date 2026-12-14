//! Tab groups (P4 Task 4, docs/superpowers/specs/2026-12-14-desktop-p4-design.md): per window,
//! as Android's are per profile (`TabGroups.kt`, `TabStore.kt`). A group lives while it has a
//! tab; its tabs carry its id (`TabInfo.group`).
use std::collections::HashSet;

use serde::Serialize;

/// A colour's name, for the tab menu's Add to group › a group without a name. The six colours
/// themselves (Android's order) are drawn by the chrome: ui/src/groups.ts.
pub fn color_name(i: u8) -> String {
    match i.min(5) {
        0 => crate::i18n::tr("color_blue"),
        1 => crate::i18n::tr("color_purple"),
        2 => crate::i18n::tr("color_brown"),
        3 => crate::i18n::tr("color_teal"),
        4 => crate::i18n::tr("color_rose"),
        _ => crate::i18n::tr("color_green"),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Group {
    pub id: u32,
    pub window: u32,
    pub title: String,
    pub color: u8,
    pub collapsed: bool,
}

#[derive(Default)]
pub struct Groups {
    groups: Vec<Group>,
    next: u32,
}

impl Groups {
    /// A new, unnamed group in `window`: the first colour no group of that window uses, else the
    /// window's group count modulo six (Android's `newGroup`).
    pub fn create(&mut self, window: u32) -> u32 {
        let used: Vec<u8> = self.of_window(window).iter().map(|g| g.color).collect();
        let color = (0..6u8)
            .find(|c| !used.contains(c))
            .unwrap_or((used.len() % 6) as u8);
        self.next += 1;
        self.groups.push(Group {
            id: self.next,
            window,
            title: String::new(),
            color,
            collapsed: false,
        });
        self.next
    }

    pub fn get(&self, id: u32) -> Option<&Group> {
        self.groups.iter().find(|g| g.id == id)
    }

    pub fn of_window(&self, window: u32) -> Vec<Group> {
        self.groups
            .iter()
            .filter(|g| g.window == window)
            .cloned()
            .collect()
    }

    fn get_mut(&mut self, id: u32) -> Option<&mut Group> {
        self.groups.iter_mut().find(|g| g.id == id)
    }

    pub fn rename(&mut self, id: u32, title: &str) {
        if let Some(g) = self.get_mut(id) {
            g.title = title.to_string();
        }
    }

    pub fn recolor(&mut self, id: u32, color: u8) {
        if let Some(g) = self.get_mut(id) {
            g.color = color.min(5);
        }
    }

    /// Collapses or expands group `id`; returns whether it is collapsed now.
    pub fn toggle(&mut self, id: u32) -> bool {
        self.get_mut(id).is_some_and(|g| {
            g.collapsed = !g.collapsed;
            g.collapsed
        })
    }

    pub fn remove(&mut self, id: u32) -> Option<Group> {
        let i = self.groups.iter().position(|g| g.id == id)?;
        Some(self.groups.remove(i))
    }

    /// Puts back a group that went (Undo, a restored session) under a new id.
    pub fn restore(&mut self, g: Group) -> u32 {
        self.next += 1;
        self.groups.push(Group { id: self.next, ..g });
        self.next
    }

    /// Drops the groups no tab is in (`used`: the groups the tabs carry).
    pub fn prune(&mut self, used: &HashSet<u32>) {
        self.groups.retain(|g| used.contains(&g.id));
    }
}

/// The group of tab `moved` after a drag, from the strip after the drop (`(tab, group)` in
/// order) and the group it had before: both neighbours in one group → that group; one neighbour
/// in its own old group → it stays; otherwise none.
pub fn after_move(strip: &[(u32, Option<u32>)], moved: u32, before: Option<u32>) -> Option<u32> {
    let i = strip.iter().position(|(id, _)| *id == moved)?;
    let left = i.checked_sub(1).and_then(|j| strip[j].1);
    let right = strip.get(i + 1).and_then(|t| t.1);
    if left.is_some() && left == right {
        return left;
    }
    before.filter(|g| left == Some(*g) || right == Some(*g))
}

/// A tab that changes window leaves its group (groups are per window).
pub fn after_window_change(old_window: u32, new_window: u32, group: Option<u32>) -> Option<u32> {
    group.filter(|_| old_window == new_window)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_groups_take_the_first_free_colour() {
        let mut g = Groups::default();
        let a = g.create(1);
        let b = g.create(1);
        g.remove(a);
        let c = g.create(1);
        assert_eq!((g.get(b).unwrap().color, g.get(c).unwrap().color), (1, 0));
        let d = g.create(2);
        assert_eq!(g.get(d).unwrap().color, 0);
    }

    #[test]
    fn a_group_without_tabs_goes() {
        let mut g = Groups::default();
        let a = g.create(1);
        let b = g.create(1);
        g.prune(&[b].into());
        assert!(g.get(a).is_none() && g.get(b).is_some());
    }

    #[test]
    fn dropping_between_two_group_tabs_joins() {
        assert_eq!(
            after_move(&[(1, Some(7)), (9, None), (2, Some(7))], 9, None),
            Some(7)
        );
    }

    #[test]
    fn dropping_outside_leaves() {
        assert_eq!(
            after_move(&[(9, Some(7)), (1, None), (2, Some(7))], 9, Some(7)),
            None
        );
    }

    #[test]
    fn dropping_at_its_groups_edge_stays() {
        assert_eq!(
            after_move(&[(1, Some(7)), (9, Some(7)), (2, None)], 9, Some(7)),
            Some(7)
        );
    }

    #[test]
    fn recolor_clamps() {
        let mut g = Groups::default();
        let a = g.create(1);
        g.recolor(a, 9);
        assert_eq!(g.get(a).unwrap().color, 5);
    }

    #[test]
    fn moving_to_another_window_leaves_the_group() {
        assert_eq!(after_window_change(1, 2, Some(7)), None);
        assert_eq!(after_window_change(1, 1, Some(7)), Some(7));
    }
}
