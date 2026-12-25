// A table that is typed in, wherever one is. Enter goes down and tab goes on, and both make more of it at the end. Rows and columns
// are dragged by their handles, and one that is only pressed is picked, to lay it out or take it away.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, CursorStyle, DispatchPhase, Div, ElementId, Entity, EventEmitter, FocusHandle, FontWeight, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Rgba, Window, canvas, div, px, relative,
};

use crate::area::{Letters, area, reads};
use crate::field::{Field, Wants};
use crate::kit::tick;
use crate::look::{column, dot, icon, row};
use crate::sorting::{Sorting, says_place};
use crate::theme::faint;
use crate::writing::{Lies, Plain, Table, dress};

const LONGEST: usize = 2000;
// Beside the rows and above the columns, for what they are dragged by.
pub const HANDLE: f32 = 16.0;
// Of all there is, no column gets less than this for each letter of the longest cell.
const LETTERS: Range<usize> = 5..34;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Picked {
    Row(usize),
    Column(usize),
}

// What it says now, after every change. A page keeps it.
pub struct Said(pub String);

pub struct Grid {
    table: Table,
    field: Entity<Field>,
    // The cell that is typed in: its row and its column.
    at: Option<(usize, usize)>,
    // The head isn't one of the rows.
    rows: Sorting,
    columns: Sorting,
    holds: Option<Picked>,
    pub picked: Option<Picked>,
    pub focus: FocusHandle,
}

impl EventEmitter<Said> for Grid {}

impl Grid {
    pub fn new(table: Table, window: &Window, cx: &mut Context<Self>) -> Grid {
        let field = cx.new(|cx| Field::block(LONGEST, cx));
        cx.subscribe_in(&field, window, Self::hear).detach();
        cx.observe(&field, |_, _, cx| cx.notify()).detach();
        Grid { table, field, at: None, rows: Sorting::default(), columns: Sorting::default(), holds: None, picked: None, focus: cx.focus_handle() }
    }

    // Changed somewhere else. What is being typed stays.
    pub fn say(&mut self, table: Table, cx: &mut Context<Self>) {
        if self.table == table {
            return;
        }
        self.table = table;
        self.at = self.at.filter(|(down, across)| *down < self.table.rows.len() && *across < self.table.across());
        self.picked = None;
        self.let_go();
        cx.notify();
    }

    pub fn is_moving(&self) -> bool {
        self.rows.is_moving() || self.columns.is_moving()
    }

    pub fn is_typed_in(&self) -> bool {
        self.at.is_some()
    }

    // What has the keys, while it is used.
    pub fn wants(&self, cx: &App) -> Option<FocusHandle> {
        match self.at {
            Some(_) => Some(self.field.read(cx).focus.clone()),
            None => self.picked.map(|_| self.focus.clone()),
        }
    }

    // The row or the column whose handle was pressed, and how the words of that column lie.
    pub fn picked(&self) -> Option<(Picked, Option<Lies>)> {
        let picked = self.picked?;
        Some((picked, if let Picked::Column(nth) = picked { self.table.lies.get(nth).copied() } else { None }))
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        cx.emit(Said(self.table.text()));
        cx.notify();
    }

    // Puts what was typed in its cell.
    fn keep(&mut self, cx: &mut Context<Self>) {
        let Some((down, across)) = self.at else { return };
        let typed = self.field.read(cx).text().trim_end().to_owned();
        if self.table.rows[down][across] != typed {
            self.table.rows[down][across] = typed;
            self.changed(cx);
        }
    }

    pub fn go_to(&mut self, to: (usize, usize), window: &mut Window, cx: &mut Context<Self>) {
        self.keep(cx);
        let Some(text) = self.table.rows.get(to.0).and_then(|row| row.get(to.1)).cloned() else { return };
        (self.at, self.picked) = (Some(to), None);
        self.field.update(cx, |field, _| field.start_on(&text));
        window.focus(&self.field.read(cx).focus.clone(), cx);
        cx.notify();
    }

    pub fn leave(&mut self, cx: &mut Context<Self>) {
        self.keep(cx);
        (self.at, self.picked) = (None, None);
        cx.notify();
    }

    fn hear(&mut self, _: &Entity<Field>, wants: &Wants, window: &mut Window, cx: &mut Context<Self>) {
        let Some((down, across)) = self.at else { return };
        let to = match wants {
            Wants::Break if down + 1 == self.table.rows.len() => {
                self.keep(cx);
                self.table.add_row(down + 1);
                self.changed(cx);
                (down + 1, across)
            }
            Wants::Break | Wants::Below(_) if down + 1 < self.table.rows.len() => (down + 1, across),
            Wants::Above(_) if down > 0 => (down - 1, across),
            // Backspace in a row with nothing in it takes the row away.
            Wants::JoinBefore if down > 0 && self.field.read(cx).text().is_empty() && self.is_empty_but(down, across) => {
                self.table.remove_row(down);
                self.at = None;
                self.changed(cx);
                (down - 1, across)
            }
            _ => return,
        };
        self.go_to(to, window, cx);
    }

    fn is_empty_but(&self, down: usize, but: usize) -> bool {
        self.table.rows[down].iter().enumerate().all(|(nth, cell)| nth == but || cell.is_empty())
    }

    fn press_key(&mut self, press: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (key, held) = (press.keystroke.key.as_str(), press.keystroke.modifiers);
        if held.control || held.alt || held.platform {
            return;
        }
        match (key, self.at, self.picked) {
            ("tab", Some((down, across)), _) => {
                let (wide, high) = (self.table.across(), self.table.rows.len());
                let nth = down * wide + across;
                let to = if held.shift { nth.saturating_sub(1) } else { nth + 1 };
                if to == wide * high {
                    self.keep(cx);
                    self.table.add_row(high);
                    self.changed(cx);
                }
                self.go_to((to / wide, to % wide), window, cx);
            }
            ("escape", Some(_), _) => self.leave(cx),
            ("escape", None, Some(_)) => self.picked = None,
            ("delete" | "backspace", None, Some(_)) => self.remove_picked(cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    pub fn remove_picked(&mut self, cx: &mut Context<Self>) {
        match self.picked.take() {
            Some(Picked::Row(nth)) => self.table.remove_row(nth + 1),
            Some(Picked::Column(nth)) => self.table.remove_column(nth),
            None => return,
        }
        self.at = None;
        self.changed(cx);
    }

    // How the words lie in the column that is picked.
    pub fn lay_picked(&mut self, lies: Lies, cx: &mut Context<Self>) {
        if let Some(Picked::Column(nth)) = self.picked {
            self.table.lies[nth] = lies;
            self.changed(cx);
        }
    }

    fn press(&mut self, what: Picked, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.leave(cx);
        window.focus(&self.focus, cx);
        self.holds = Some(what);
        match what {
            Picked::Row(nth) => self.rows.press(nth, f32::from(at.y)),
            Picked::Column(nth) => self.columns.press(nth, f32::from(at.x)),
        }
        cx.notify();
    }

    fn drag(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let moves = match self.holds {
            Some(Picked::Row(_)) => self.rows.drag(f32::from(at.y)),
            Some(Picked::Column(_)) => self.columns.drag(f32::from(at.x)),
            None => false,
        };
        if moves {
            cx.notify();
        }
    }

    fn let_go(&mut self) {
        self.rows.let_go();
        self.columns.let_go();
        self.holds = None;
    }

    fn drop(&mut self, cx: &mut Context<Self>) {
        let Some(what) = self.holds.take() else { return };
        let is_row = matches!(what, Picked::Row(_));
        let sorting = if is_row { &mut self.rows } else { &mut self.columns };
        if sorting.held().is_none() {
            sorting.let_go();
            self.picked = Some(what);
        } else if let Some((from, to)) = sorting.drop() {
            if is_row { self.table.move_row(from + 1, to + 1) } else { self.table.move_column(from, to) }
            self.changed(cx);
        }
        cx.notify();
    }

    fn tick(&mut self, (down, across): (usize, usize), cx: &mut Context<Self>) {
        self.keep(cx);
        let Some(cell) = self.table.rows.get_mut(down).and_then(|row| row.get_mut(across)) else { return };
        let Some((is_done, rest)) = ticked(cell) else { return };
        *cell = format!("{} {rest}", if is_done { "[ ]" } else { "[x]" }).trim_end().to_owned();
        self.changed(cx);
    }

    // How much of the room each column gets: more for more words, but none all of it.
    fn shares(&self) -> Vec<f32> {
        let long = |nth: usize| self.table.rows.iter().flat_map(|row| row[nth].lines()).map(|line| line.chars().count()).max().unwrap_or(0);
        let long: Vec<f32> = (0..self.table.across()).map(|nth| (long(nth).clamp(LETTERS.start, LETTERS.end) + 3) as f32).collect();
        let all: f32 = long.iter().sum();
        long.into_iter().map(|long| long / all).collect()
    }
}

// A cell that begins with a box is one, and says whether that is ticked.
fn ticked(cell: &str) -> Option<(bool, &str)> {
    let (is_done, rest) = match cell.get(..3)? {
        "[ ]" => (false, &cell[3..]),
        "[x]" | "[X]" => (true, &cell[3..]),
        _ => return None,
    };
    (rest.is_empty() || rest.starts_with(' ')).then(|| (is_done, rest.trim_start()))
}

#[derive(Clone)]
pub struct Inks {
    pub letters: Letters,
    // Between the cells, and under what is picked or lifted.
    pub lines: Rgba,
    pub on: Rgba,
}

pub fn grid(id: impl Into<ElementId>, grid: &Entity<Grid>, inks: Inks, cx: &mut App) -> AnyElement {
    let shares = grid.update(cx, |grid, _| {
        grid.rows.has(grid.table.rows.len() - 1);
        grid.columns.has(grid.table.across());
        grid.shares()
    });
    let is = grid.read(cx);
    let (wide, is_held) = (is.table.across(), is.holds.is_some());
    let handles = row().h(px(HANDLE)).children((0..wide).map(|nth| {
        let off = is.columns.off(nth);
        handle(grid, Picked::Column(nth), is, &inks).w(relative(shares[nth])).h_full().left(px(off)).child(says_place(is.columns.places(), nth, off, true))
    }));
    let rows = is.table.rows.iter().enumerate().map(|(down, cells)| {
        // The head stays where it is.
        let nth = down.checked_sub(1);
        let off = nth.map_or(0.0, |nth| is.rows.off(nth));
        let is_picked = nth.is_some() && (is.picked == nth.map(Picked::Row) || is.rows.held() == nth);
        row()
            .relative()
            .top(px(off))
            .items_stretch()
            .w_full()
            .border_b_1()
            .border_color(inks.lines)
            .when(is_picked, |row| row.bg(inks.on))
            .children(nth.map(|nth| {
                let handle = handle(grid, Picked::Row(nth), is, &inks).absolute().top_0().bottom_0().left(px(-HANDLE)).w(px(HANDLE));
                handle.child(says_place(is.rows.places(), nth, off, false))
            }))
            .children(cells.iter().enumerate().map(|(across, cell)| draw_cell(grid, is, (down, across), cell, shares[across], &inks, cx)))
    });
    let (keys, adds_row, adds_column, follows) = (grid.clone(), grid.clone(), grid.clone(), grid.clone());
    let more = |id: &'static str| div().id(id).flex().items_center().justify_center().opacity(0.0).hover(|more| more.opacity(1.0)).cursor(CursorStyle::PointingHand);
    div()
        .id(id.into())
        .track_focus(&is.focus)
        .relative()
        .w_full()
        .pl(px(HANDLE))
        .pr(px(HANDLE))
        .pb(px(HANDLE))
        .on_key_down(move |press, window, cx| keys.update(cx, |grid, cx| grid.press_key(press, window, cx)))
        .child(handles)
        .child(column().w_full().border_t_1().border_color(inks.lines).children(rows))
        .child(
            more("one more row")
                .absolute()
                .left(px(HANDLE))
                .right(px(HANDLE))
                .bottom_0()
                .h(px(HANDLE))
                .child(icon("plus", 0.8, inks.letters.soft))
                .on_click(move |_, window, cx| {
                    adds_row.update(cx, |grid, cx| {
                        let down = grid.table.rows.len();
                        grid.keep(cx);
                        grid.table.add_row(down);
                        grid.changed(cx);
                        grid.go_to((down, 0), window, cx);
                    });
                }),
        )
        .child(
            more("one more column")
                .absolute()
                .top(px(HANDLE))
                .bottom(px(HANDLE))
                .right_0()
                .w(px(HANDLE))
                .child(icon("plus", 0.8, inks.letters.soft))
                .on_click(move |_, window, cx| {
                    adds_column.update(cx, |grid, cx| {
                        let across = grid.table.across();
                        grid.keep(cx);
                        grid.table.add_column(across);
                        grid.changed(cx);
                        grid.go_to((0, across), window, cx);
                    });
                }),
        )
        .when(is_held, |all| all.child(follow(follows)))
        .into_any_element()
}

fn handle(grid: &Entity<Grid>, what: Picked, is: &Grid, inks: &Inks) -> gpui::Stateful<Div> {
    let (nth, is_row) = match what {
        Picked::Row(nth) => (nth, true),
        Picked::Column(nth) => (nth, false),
    };
    let presses = grid.clone();
    let shows = is.picked == Some(what) || is.holds == Some(what);
    let dots = || (0..3).map(|_| dot(0.2, inks.letters.soft));
    let dots = if is_row { column().gap(px(2.5)).children(dots()) } else { row().gap(px(2.5)).children(dots()) };
    div()
        .id((if is_row { "row handle" } else { "column handle" }, nth))
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .opacity(if shows { 1.0 } else { 0.0 })
        .hover(|handle| handle.opacity(1.0))
        .cursor(if shows && is.holds.is_some() { CursorStyle::ClosedHand } else { CursorStyle::OpenHand })
        .child(dots)
        .on_mouse_down(MouseButton::Left, move |press: &MouseDownEvent, window, cx| {
            presses.update(cx, |grid, cx| grid.press(what, press.position, window, cx));
            cx.stop_propagation();
        })
}

fn draw_cell(grid: &Entity<Grid>, is: &Grid, (down, across): (usize, usize), cell: &str, share: f32, inks: &Inks, cx: &App) -> AnyElement {
    let letters = Letters { weight: if down == 0 { FontWeight::SEMIBOLD } else { inks.letters.weight }, ..inks.letters.clone() };
    let is_typed_in = is.at == Some((down, across));
    let is_picked = is.picked == Some(Picked::Column(across)) || is.columns.held() == Some(across);
    let presses = grid.clone();
    let box_of = ticked(cell).filter(|_| down > 0 && !is_typed_in);
    let words = if let Some((is_done, rest)) = box_of {
        let ticks = grid.clone();
        let tick = div().id(("tick", down * is.table.across() + across)).cursor(CursorStyle::PointingHand).child(tick(is_done, 1.0));
        let tick = tick.on_mouse_down(MouseButton::Left, move |_, _, cx| {
            ticks.update(cx, |grid, cx| grid.tick((down, across), cx));
            cx.stop_propagation();
        });
        let plain = Plain::of(rest);
        row().w_full().gap(px(8.0)).min_h(px(letters.high)).child(tick).child(div().flex_1().min_w_0().child(reads(plain.text, letters, plain.looks))).into_any_element()
    } else if is_typed_in {
        area("cell", &is.field, None, letters, Some(std::rc::Rc::new(dress)), cx)
    } else {
        let plain = Plain::of(cell);
        let lies = row().w_full().map(|line| match is.table.lies[across] {
            Lies::Left => line,
            Lies::Middle => line.justify_center(),
            Lies::Right => line.justify_end(),
        });
        // One with nothing in it is as high as the others.
        lies.min_h(px(letters.high)).child(reads(plain.text, letters, plain.looks)).into_any_element()
    };
    div()
        .id(("cell", down * is.table.across() + across))
        .relative()
        .left(px(is.columns.off(across)))
        .w(relative(share))
        .flex_none()
        .px(px(10.0))
        .py(px(6.0))
        .when(across > 0, |cell| cell.border_l_1().border_color(inks.lines))
        .when(is_picked, |cell| cell.bg(inks.on))
        .when(is_typed_in, |cell| cell.bg(faint(inks.letters.accent, 0.1)))
        .cursor(CursorStyle::IBeam)
        .child(words)
        .when(!is_typed_in, |cell| {
            cell.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                presses.update(cx, |grid, cx| grid.go_to((down, across), window, cx));
                cx.stop_propagation();
            })
        })
        .into_any_element()
}

// While something is held the mouse may go anywhere.
fn follow(grid: Entity<Grid>) -> impl IntoElement {
    let within = canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let drags = grid.clone();
            window.on_mouse_event(move |mouse: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    drags.update(cx, |grid, cx| if mouse.dragging() { grid.drag(mouse.position, cx) } else { grid.drop(cx) });
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    grid.update(cx, |grid, cx| grid.drop(cx));
                }
            });
        },
    );
    within.absolute().size_0()
}

#[cfg(test)]
mod tests {
    use super::ticked;

    #[test]
    fn a_box_at_the_start_of_a_cell_can_be_ticked() {
        assert_eq!(ticked("[ ]"), Some((false, "")));
        assert_eq!(ticked("[x] with us"), Some((true, "with us")));
        assert_eq!((ticked("[x]y"), ticked("a [ ]"), ticked("é")), (None, None, None));
    }
}
