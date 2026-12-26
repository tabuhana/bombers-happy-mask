// The bank book: what is left this month, every payment, and the accounts, bills and savings goals. Bombers keeps all of it and adds
// it up. Here is what is pressed, typed and shown; how it looks is in screens/money.rs.

use bombers_shared::Colour;
use bombers_shared::parts::{Account, Balance, Bill, Budget, Currency, Every, Goal, Kept, Meant, Money, Paid, Piece, Spent, Write};
use bombers_shared::see::{See, Seen};
use gpui::{FocusHandle, KeyDownEvent};
use jiff::civil::Date;

use super::moods::{same, today};
use super::*;
use crate::coins::{self, Coin};
use crate::days;
use crate::field::Field;
use crate::kit::Follows;

const LONGEST: [usize; 6] = [200, 80, 24, 24, 200, 40];
pub const MOST_COINS: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Types {
    // The line that takes a payment.
    Add,
    Name,
    Amount,
    // The other amount: what is saved already.
    Saved,
    Note,
    // Which currency.
    Coin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Paid,
    Budget,
    Account,
    Bill,
    Goal,
}

// One that is being made, or changed. What is typed is in the fields.
#[derive(Clone, Debug, PartialEq)]
pub struct Form {
    pub what: What,
    pub id: Option<String>,
    pub colour: Option<Colour>,
    pub is_in: bool,
    pub account: Option<String>,
    pub to: Option<String>,
    pub what_for: Option<String>,
    pub day: Date,
    pub every: Every,
    // The month a day is picked from, while it is open.
    pub month: Option<Date>,
    pub asks: bool,
}

// What is picked for the line, when it isn't what it was read as.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picked {
    pub what_for: Option<Option<String>>,
    pub account: Option<String>,
}

pub struct MoneyPage {
    // The columns of the month and of the accounts. A narrow one is all in the second.
    pub follows: [Follows; 2],
    // The first of the month that is shown. Nothing is this one, also after its last day.
    month: Option<Date>,
    pub tab: Option<String>,
    fields: [Entity<Field>; 6],
    pub types: Option<Types>,
    heard: Option<(String, Vec<Meant>)>,
    adds: bool,
    pub picked: Picked,
    pub form: Option<Form>,
    pub nth: usize,
    // The month before stays until the next one is there.
    last: Option<Money>,
    goes_to_unread: bool,
}

fn whole_month(first: Date) -> See {
    See::Money { from: first, to: first.last_of_month() }
}

// What the line is asked with. Here a bare number is an amount too, and that is what Bombers takes it for when it has a point.
fn asked(line: &str) -> String {
    let words: Vec<&str> = line.split_whitespace().collect();
    let is_marked = |word: &&str| word.chars().any(|letter| letter.is_ascii_digit()) && (word.contains(['.', ',', '$', '€', '£', '¥']) || word.starts_with('+'));
    if words.iter().any(is_marked) {
        return words.join(" ");
    }
    let is_month = |word: Option<&&str>| word.is_some_and(|word| word.len() >= 3 && days::MONTHS.iter().any(|month| month.to_lowercase().starts_with(&word.to_lowercase())));
    let bare = words.iter().enumerate().rposition(|(nth, word)| {
        word.bytes().all(|digit| digit.is_ascii_digit()) && !is_month(words.get(nth + 1)) && !is_month(nth.checked_sub(1).and_then(|nth| words.get(nth)))
    });
    let words = words.iter().enumerate().map(|(nth, word)| if Some(nth) == bare { format!("{word}.0") } else { (*word).to_owned() });
    words.collect::<Vec<_>>().join(" ")
}

pub fn big_first(name: &str) -> String {
    let mut letters = name.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

// What a payment is called.
pub fn called(paid: &Paid) -> String {
    let name = paid.note.clone().or_else(|| paid.to.as_ref().map(|to| format!("To {to}"))).or_else(|| paid.what_for.clone());
    name.map_or_else(|| if paid.amount > 0 { "Paid in".into() } else { "Paid".into() }, |name| big_first(&name))
}

// What came in and went out, without what only moved.
pub fn sum<'a>(paid: impl IntoIterator<Item = &'a Paid>) -> i64 {
    paid.into_iter().filter(|paid| paid.to.is_none()).map(|paid| paid.amount).sum()
}

pub fn is_of(paid: &Paid, account: &str) -> bool {
    same(&paid.account, account) || paid.to.as_ref().is_some_and(|to| same(to, account))
}

impl MoneyPage {
    pub(super) fn new(cx: &mut Context<Desk>) -> MoneyPage {
        let fields = LONGEST.map(|longest| cx.new(|cx| Field::new(longest, cx)));
        for field in &fields {
            cx.observe(field, |_, _, cx| cx.notify()).detach();
        }
        MoneyPage {
            month: None,
            tab: None,
            fields,
            types: None,
            heard: None,
            adds: false,
            picked: Picked::default(),
            form: None,
            follows: Default::default(),
            nth: 0,
            last: None,
            goes_to_unread: false,
        }
    }

    pub fn field(&self, of: Types) -> &Entity<Field> {
        &self.fields[of as usize]
    }

    pub fn typed(&self, of: Types, cx: &App) -> String {
        self.field(of).read(cx).text().trim().to_owned()
    }

    fn start_on(&self, of: Types, said: &str, cx: &mut App) {
        self.field(of).update(cx, |field, _| field.start_on(said));
    }

    pub fn shown_month(&self) -> Date {
        self.month.unwrap_or_else(|| days::first_of(today()))
    }

    pub fn is_this_month(&self) -> bool {
        self.month.is_none()
    }
}

impl Desk {
    pub(super) fn money_see(&self, is_whole: bool, cx: &App) -> Vec<See> {
        let mut sees = vec![whole_month(days::first_of(today()))];
        if is_whole {
            let shown = self.money.shown_month();
            sees.extend([shown, days::months_after(shown, -1)].map(whole_month));
            let line = self.money.typed(Types::Add, cx);
            if !line.is_empty() {
                sees.push(See::Meant { line: asked(&line) });
            }
            // For the page those lines are on.
            if self.money_now().is_some_and(|money| money.unread > 0) {
                sees.push(See::Pages);
            }
        }
        sees
    }

    fn money_in(&self, month: Date) -> Option<&Money> {
        match self.brain.seen(&whole_month(month))? {
            Seen::Money(money) => Some(money),
            _ => None,
        }
    }

    // This month's.
    pub fn money_now(&self) -> Option<&Money> {
        self.money_in(days::first_of(today()))
    }

    // The month that is looked at.
    pub fn money_shown(&self) -> Option<&Money> {
        self.money_in(self.money.shown_month()).or(self.money.last.as_ref())
    }

    pub fn coin(&self) -> Coin {
        self.money_now().map_or(Coin { code: None, digits: 2 }, |money| Coin { code: money.coin.clone(), digits: money.digits })
    }

    // Each budget with what was spent of it in the month that is shown. Bombers adds up this month's.
    pub fn budgets_shown(&self) -> Vec<Spent> {
        let Some(money) = self.money_shown() else { return Vec::new() };
        if self.money.is_this_month() {
            return money.budgets.clone();
        }
        let month = self.money.shown_month();
        spent_in(money, month)
    }

    pub(super) fn hear_money(&mut self, see: &See, cx: &mut Context<Self>) {
        match (see, self.brain.seen(see)) {
            (See::Money { from, .. }, Some(Seen::Money(money))) if *from == self.money.shown_month() => self.money.last = Some(money.clone()),
            (See::Meant { line }, Some(Seen::Meant(all))) if *line == asked(&self.money.typed(Types::Add, cx)) => {
                self.money.heard = Some((line.clone(), all.clone()));
                if std::mem::take(&mut self.money.adds) {
                    self.add_payment(cx);
                }
            }
            (See::Pages, _) if self.money.goes_to_unread => self.show_unread(cx),
            _ => {}
        }
    }

    // From Home and from the top bar.
    pub fn show_money(&mut self, cx: &mut Context<Self>) {
        if !self.is_part_in_use(Screen::Money) {
            self.show_flap(None, cx);
            self.show_part(Screen::Money, None, cx);
        }
    }

    pub fn step_money(&mut self, by: i64, cx: &mut Context<Self>) {
        let (to, now) = (days::months_after(self.money.shown_month(), by), days::first_of(today()));
        if to <= now {
            self.money.last = self.money_shown().cloned();
            self.money.month = (to < now).then_some(to);
        }
        cx.notify();
    }

    pub fn show_account(&mut self, name: Option<String>, cx: &mut Context<Self>) {
        self.money.tab = name;
        cx.notify();
    }

    // The page of the notebook that has them.
    pub fn show_unread(&mut self, cx: &mut Context<Self>) {
        let page = match self.brain.seen(&See::Pages) {
            Some(Seen::Pages(all)) => {
                let of = || all.pages.iter().filter(|page| page.part.as_deref() == Some(bombers_shared::parts::MONEY));
                of().find(|page| page.path.last().is_some_and(|name| same(name, "paid"))).or_else(|| of().next()).map(|page| page.id.clone())
            }
            _ => {
                self.money.goes_to_unread = true;
                return;
            }
        };
        self.money.goes_to_unread = false;
        match page {
            Some(page) => self.open_page(&page, true, None, cx),
            None => self.say("That page isn’t in the notebook any more"),
        }
        cx.notify();
    }

    // ---- the line ----

    pub fn type_in_money(&mut self, types: Types, cx: &mut Context<Self>) {
        self.money.types = Some(types);
        if types == Types::Add {
            self.money.form = None;
        }
        self.money.nth = 0;
        cx.notify();
    }

    // The payment the line is, with what was picked for it. Something that was paid before goes where it went then.
    pub fn payment(&self, cx: &App) -> Option<Paid> {
        let line = self.money.typed(Types::Add, cx);
        let (heard, all) = self.money.heard.as_ref()?;
        if line.is_empty() || *heard != asked(&line) {
            return None;
        }
        let mut paid = all.iter().find_map(|meant| match &meant.writes[..] {
            [Write::New(Piece::Paid(paid))] => Some(paid.clone()),
            _ => None,
        })?;
        let money = self.money_now()?;
        let before = paid.note.as_ref().and_then(|note| {
            let mut all: Vec<&Paid> = money.paid.iter().chain(self.money_shown().iter().flat_map(|money| &money.paid)).map(|paid| &paid.is).collect();
            all.sort_by_key(|paid| std::cmp::Reverse(paid.day));
            all.into_iter().find(|old| old.to.is_none() && old.note.as_ref().is_some_and(|old| same(old, note)))
        });
        if let Some(before) = before {
            paid.what_for = paid.what_for.or_else(|| before.what_for.clone());
            let says_account = money.accounts.iter().any(|one| line.to_lowercase().contains(&one.account.is.name.to_lowercase()));
            if !says_account && money.accounts.iter().any(|one| same(&one.account.is.name, &before.account)) {
                paid.account = before.account.clone();
            }
        }
        if let Some(what_for) = &self.money.picked.what_for {
            paid.what_for = what_for.clone();
        }
        if let Some(account) = &self.money.picked.account {
            paid.account = account.clone();
        }
        Some(paid)
    }

    // The next thing it could be, for another part.
    pub fn means_too(&self, cx: &App) -> Option<&Meant> {
        let (heard, all) = self.money.heard.as_ref()?;
        let is_now = *heard == asked(&self.money.typed(Types::Add, cx));
        let is_other = |meant: &&Meant| match meant.writes.first() {
            Some(Write::Tick { .. }) => true,
            Some(Write::New(piece)) => matches!(piece, Piece::Eaten(_) | Piece::Lifted(_) | Piece::Weight(_) | Piece::Felt(_) | Piece::Reminder(_)),
            _ => false,
        };
        all.iter().find(is_other).filter(|_| is_now)
    }

    pub fn pick_for_line(&mut self, picks: impl FnOnce(&mut Picked), cx: &mut Context<Self>) {
        picks(&mut self.money.picked);
        cx.notify();
    }

    pub fn add_payment(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let line = self.money.typed(Types::Add, cx);
        if line.is_empty() {
            return;
        }
        if !self.brain.is_here {
            return self.say(super::parts::NOT_HERE);
        }
        // It was typed faster than it was read.
        if self.money.heard.as_ref().is_none_or(|(heard, _)| *heard != asked(&line)) {
            self.money.adds = true;
            return;
        }
        let Some(paid) = self.payment(cx) else {
            // Without an account there is nowhere it can go.
            if self.money_now().is_some_and(|money| money.accounts.is_empty()) {
                return self.new_form(What::Account, cx);
            }
            return self.say("It needs an amount, such as coffee 3.50");
        };
        if self.write(vec![Write::New(Piece::Paid(paid))]) {
            self.clear_money_line(cx);
        }
    }

    pub fn add_other(&mut self, cx: &mut Context<Self>) {
        if let Some(writes) = self.means_too(cx).map(|meant| meant.writes.clone())
            && self.write(writes)
        {
            self.clear_money_line(cx);
        }
        cx.notify();
    }

    fn clear_money_line(&mut self, cx: &mut Context<Self>) {
        self.money.start_on(Types::Add, "", cx);
        (self.money.heard, self.money.adds, self.money.picked) = (None, false, Picked::default());
    }

    // ---- making and changing ----

    fn form(&mut self, form: Form, said: [String; 4], cx: &mut Context<Self>) {
        for (of, said) in [Types::Name, Types::Amount, Types::Saved, Types::Note].into_iter().zip(said) {
            self.money.start_on(of, &said, cx);
        }
        self.money.types = form.id.is_none().then_some(Types::Name);
        self.money.form = Some(form);
        self.money.follows.iter().for_each(Follows::opened);
        cx.notify();
    }

    fn empty_form(&self, what: What, id: Option<String>) -> Form {
        let first = self.money_now().and_then(|money| money.accounts.first()).map(|one| one.account.is.name.clone());
        Form { what, id, colour: None, is_in: false, account: first, to: None, what_for: None, day: today(), every: Every::Month, month: None, asks: false }
    }

    pub fn new_form(&mut self, what: What, cx: &mut Context<Self>) {
        let form = self.empty_form(what, None);
        self.form(form, Default::default(), cx);
    }

    // From Home, where there is no room for it.
    pub fn open_money_to_make(&mut self, cx: &mut Context<Self>) {
        self.show_money(cx);
        self.new_form(What::Budget, cx);
    }

    pub fn open_payment(&mut self, one: &Kept<Paid>, cx: &mut Context<Self>) {
        let (is, coin) = (&one.is, self.coin());
        let form = Form {
            is_in: is.amount > 0,
            account: Some(is.account.clone()),
            to: is.to.clone(),
            what_for: is.what_for.clone(),
            day: is.day,
            ..self.empty_form(What::Paid, Some(one.id.clone()))
        };
        self.form(form, [is.note.clone().unwrap_or_default(), coin.plain(is.amount.abs()), String::new(), String::new()], cx);
    }

    pub fn open_budget(&mut self, one: &Kept<Budget>, cx: &mut Context<Self>) {
        let said = [one.is.what_for.clone(), self.coin().plain(one.is.a_month), String::new(), String::new()];
        let form = Form { colour: one.is.colour, ..self.empty_form(What::Budget, Some(one.id.clone())) };
        self.form(form, said, cx);
    }

    // What is typed is what is in it now.
    pub fn open_account(&mut self, one: &Balance, cx: &mut Context<Self>) {
        let said = [one.account.is.name.clone(), self.coin().plain(one.now), String::new(), String::new()];
        let form = self.empty_form(What::Account, Some(one.account.id.clone()));
        self.form(form, said, cx);
    }

    pub fn open_bill(&mut self, one: &Kept<Bill>, cx: &mut Context<Self>) {
        let is = &one.is;
        let said = [is.name.clone(), self.coin().plain(is.amount.abs()), String::new(), String::new()];
        let form = Form {
            is_in: is.amount > 0,
            account: Some(is.account.clone()),
            what_for: is.what_for.clone(),
            day: is.next,
            every: is.every,
            ..self.empty_form(What::Bill, Some(one.id.clone()))
        };
        self.form(form, said, cx);
    }

    pub fn open_goal(&mut self, one: &Kept<Goal>, cx: &mut Context<Self>) {
        let coin = self.coin();
        let said = [one.is.name.clone(), coin.plain(one.is.amount), coin.plain(one.is.saved), String::new()];
        let form = self.empty_form(What::Goal, Some(one.id.clone()));
        self.form(form, said, cx);
    }

    pub fn say_form(&mut self, says: impl FnOnce(&mut Form), cx: &mut Context<Self>) {
        if let Some(form) = &mut self.money.form {
            says(form);
        }
        cx.notify();
    }

    pub fn close_form(&mut self, cx: &mut Context<Self>) {
        (self.money.form, self.money.types) = (None, None);
        cx.notify();
    }

    // All that was typed for it, once there is enough.
    pub fn money_made(&self, cx: &App) -> Option<Piece> {
        let (page, coin) = (&self.money, self.coin());
        let form = page.form.as_ref()?;
        let name = Some(page.typed(Types::Name, cx)).filter(|name| !name.is_empty());
        let typed = page.typed(Types::Amount, cx);
        let amount = coin.read(&typed);
        let signed = |amount: i64| if form.is_in { amount.abs() } else { -amount.abs() };
        let some = amount.filter(|amount| *amount != 0);
        Some(match form.what {
            What::Paid => {
                let to = form.to.clone();
                let amount = some.map(|amount| if to.is_some() { -amount.abs() } else { signed(amount) })?;
                let what_for = form.what_for.clone().filter(|_| to.is_none());
                Piece::Paid(Paid { day: form.day, account: form.account.clone()?, amount, what_for, note: name, to })
            }
            What::Budget => Piece::Budget(Budget { what_for: name?, a_month: some?.abs(), colour: form.colour }),
            What::Account => {
                let now = if typed.is_empty() { 0 } else { amount? };
                let old = form.id.as_ref().and_then(|id| self.money_now()?.accounts.iter().find(|one| one.account.id == *id));
                // What it began with goes along, so what is in it now is what was typed.
                Piece::Account(Account { name: name?, began: old.map_or(now, |old| old.account.is.began + now - old.now) })
            }
            What::Bill => Piece::Bill(Bill {
                name: name?,
                amount: signed(some?),
                account: form.account.clone()?,
                what_for: form.what_for.clone().filter(|_| !form.is_in),
                next: form.day,
                every: form.every,
            }),
            What::Goal => {
                let saved = page.typed(Types::Saved, cx);
                let saved = if saved.is_empty() { 0 } else { coin.read(&saved)? };
                Piece::Goal(Goal { name: name?, amount: some?.abs(), saved: saved.max(0) })
            }
        })
    }

    pub fn keep_money(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let Some(to) = self.money_made(cx) else {
            return self.say(match self.money.form.as_ref().map(|form| form.what) {
                Some(What::Account) => "It needs a name",
                Some(What::Bill | What::Paid) if self.money_now().is_some_and(|money| money.accounts.is_empty()) => "Add an account first",
                Some(What::Paid) => "It needs an amount",
                _ => "It needs a name and an amount",
            });
        };
        let write = match self.money.form.as_ref().and_then(|form| form.id.clone()) {
            Some(id) => Write::Change { id, to },
            None => Write::New(to),
        };
        if self.write(vec![write]) {
            self.close_form(cx);
        }
    }

    // Asked in its own place first. One undo brings it back.
    pub fn remove_money(&mut self, is_sure: bool, cx: &mut Context<Self>) {
        cx.notify();
        let Some(form) = &mut self.money.form else { return };
        if !is_sure && form.what != What::Paid {
            form.asks = !form.asks;
        } else if let Some(id) = form.id.clone()
            && self.write(vec![Write::Remove { id }])
        {
            self.close_form(cx);
        }
    }

    // It goes in the book, and the bill to its next day.
    pub fn pay_bill(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.write(vec![Write::PayBill { bill: id.to_owned(), day: today() }]) {
            self.close_form(cx);
        }
        cx.notify();
    }

    // ---- the currency ----

    pub fn found_coins(&self, cx: &App) -> Vec<(&'static str, &'static str)> {
        let words = self.money.typed(Types::Coin, cx).to_lowercase();
        let fits = |(code, name): &&(&str, &str)| code.to_lowercase().starts_with(&words) || name.to_lowercase().contains(&words);
        coins::ALL.iter().filter(fits).take(MOST_COINS).copied().collect()
    }

    pub fn choose_coin(&mut self, cx: &mut Context<Self>) {
        self.money.start_on(Types::Coin, "", cx);
        let is_open = self.money.types == Some(Types::Coin);
        (self.money.form, self.money.types, self.money.nth) = (None, (!is_open).then_some(Types::Coin), 0);
        cx.notify();
    }

    pub fn pick_coin(&mut self, code: &str, cx: &mut Context<Self>) {
        let to = Piece::Currency(Currency { code: code.to_owned() });
        if self.write(vec![Write::New(to)]) {
            self.money.types = None;
        }
        cx.notify();
    }

    // ---- keys ----

    pub(super) fn press_in_money(&mut self, press: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let (key, keys) = (press.keystroke.key.as_str(), press.keystroke.modifiers);
        if keys.control || keys.alt || keys.platform {
            return false;
        }
        match (self.money.types, key) {
            (Some(Types::Add), "enter") => self.add_payment(cx),
            (Some(Types::Coin), "enter") => {
                if let Some((code, _)) = self.found_coins(cx).get(self.money.nth).copied() {
                    self.pick_coin(code, cx);
                }
            }
            (Some(Types::Coin), "down") => self.money.nth = (self.money.nth + 1).min(self.found_coins(cx).len().saturating_sub(1)),
            (Some(Types::Coin), "up") => self.money.nth = self.money.nth.saturating_sub(1),
            (_, "enter") if self.money.form.is_some() => self.keep_money(cx),
            (Some(now), "tab") if self.money.form.is_some() => {
                let is_goal = self.money.form.as_ref().is_some_and(|form| form.what == What::Goal);
                let all: &[Types] = if is_goal { &[Types::Name, Types::Amount, Types::Saved] } else { &[Types::Name, Types::Amount] };
                let nth = all.iter().position(|one| *one == now).unwrap_or(0);
                self.money.types = Some(all[(nth + if keys.shift { all.len() - 1 } else { 1 }) % all.len()]);
            }
            (None, "left") => self.step_money(-1, cx),
            (None, "right") => self.step_money(1, cx),
            _ => return false,
        }
        cx.notify();
        true
    }

    pub(super) fn money_wants(&self, cx: &App) -> Option<FocusHandle> {
        self.money.types.map(|types| self.money.field(types).read(cx).focus.clone())
    }

    pub(super) fn let_go_in_money(&mut self, cx: &mut Context<Self>) -> bool {
        cx.notify();
        if let Some(form) = &mut self.money.form {
            if form.asks || form.month.is_some() {
                (form.asks, form.month) = (false, None);
            } else {
                self.close_form(cx);
            }
            return true;
        }
        let Some(types) = self.money.types else { return false };
        if types == Types::Add && !self.money.typed(types, cx).is_empty() {
            self.clear_money_line(cx);
        } else {
            self.money.types = None;
        }
        true
    }
}

// As Bombers adds it up, for a month that isn't this one.
fn spent_in(money: &Money, month: Date) -> Vec<Spent> {
    let days = month..=month.last_of_month();
    let spent = |name: &str| {
        let of = |paid: &&Kept<Paid>| paid.is.to.is_none() && days.contains(&paid.is.day) && paid.is.what_for.as_ref().is_some_and(|this| same(this, name));
        -money.paid.iter().filter(of).map(|paid| paid.is.amount).sum::<i64>()
    };
    money.budgets.iter().map(|one| Spent { spent: spent(&one.budget.is.what_for), budget: one.budget.clone() }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn a_bare_number_is_an_amount_here() {
        assert_eq!([asked("coffee 35"), asked("coffee 3.50"), asked("  35 coffee ")], ["coffee 35.0", "coffee 3.50", "35.0 coffee"]);
        assert_eq!([asked("flowers 12 on 23 december"), asked("7up £2"), asked("wages +1850")], ["flowers 12.0 on 23 december", "7up £2", "wages +1850"]);
        assert_eq!((asked("coffee"), asked("")), ("coffee".into(), String::new()));
    }

    fn paid(day: Date, amount: i64, what_for: Option<&str>, to: Option<&str>) -> Kept<Paid> {
        let is = Paid { day, account: "Cash".into(), amount, what_for: what_for.map(Into::into), note: None, to: to.map(Into::into) };
        Kept { id: String::new(), is }
    }

    #[test]
    fn a_month_that_is_over_is_added_up_the_same() {
        let budget = Kept { id: "b".into(), is: Budget { what_for: "Food".into(), a_month: 10_000, colour: None } };
        let all = vec![
            paid(date(2026, 11, 3), -1200, Some("food"), None),
            paid(date(2026, 11, 30), 200, Some("Food"), None),
            paid(date(2026, 11, 9), -500, Some("Food"), Some("Savings")),
            paid(date(2026, 12, 1), -900, Some("Food"), None),
            paid(date(2026, 11, 4), -100, None, None),
        ];
        let money = Money { budgets: vec![Spent { budget, spent: 0 }], paid: all, ..Money::default() };
        assert_eq!(spent_in(&money, date(2026, 11, 1))[0].spent, 1000);
        assert_eq!(sum(money.paid.iter().map(|paid| &paid.is)), -2000);
    }

    #[test]
    fn a_payment_always_has_a_name() {
        let of = |note: Option<&str>, what_for: Option<&str>, to: Option<&str>, amount| {
            called(&Paid { note: note.map(Into::into), ..paid(date(2026, 1, 1), amount, what_for, to).is })
        };
        assert_eq!([of(Some("coffee"), Some("Fun"), None, -1), of(None, Some("Fun"), None, -1), of(None, None, Some("Savings"), -1), of(None, None, None, 5)], ["Coffee", "Fun", "To Savings", "Paid in"]);
    }
}
