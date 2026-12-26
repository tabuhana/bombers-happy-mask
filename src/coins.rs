// How an amount of money is written, as the country of each currency has it, and how one is read. Bombers keeps every amount in the
// smallest coin.

// What it is written with, the space between that and the number, and the marks between thousands and before the cents.
struct Written {
    sign: &'static str,
    is_before: bool,
    is_apart: bool,
    thousands: &'static str,
    point: &'static str,
}

const THIN: &str = "\u{a0}";

const fn before(sign: &'static str) -> Written {
    Written { sign, is_before: true, is_apart: false, thousands: ",", point: "." }
}

// `1.284,17 €`
const fn after(sign: &'static str, thousands: &'static str) -> Written {
    Written { sign, is_before: false, is_apart: true, thousands, point: "," }
}

fn written(code: &str) -> Option<Written> {
    Some(match code {
        "GBP" => before("£"),
        "USD" | "AUD" | "CAD" | "NZD" | "SGD" | "HKD" | "MXN" => before("$"),
        "JPY" | "CNY" => before("¥"),
        "KRW" => before("₩"),
        "INR" => before("₹"),
        "ILS" => before("₪"),
        "THB" => before("฿"),
        "PHP" => before("₱"),
        "NGN" => before("₦"),
        "TWD" => before("NT$"),
        "EUR" => after("€", "."),
        "DKK" => after("kr.", "."),
        "VND" => after("₫", "."),
        "RON" => after("lei", "."),
        "ISK" => after("kr", "."),
        "SEK" | "NOK" => after("kr", THIN),
        "PLN" => after("zł", THIN),
        "CZK" => after("Kč", THIN),
        "HUF" => after("Ft", THIN),
        "BGN" => after("лв.", THIN),
        "UAH" => after("₴", THIN),
        "RUB" => after("₽", THIN),
        "TRY" => Written { thousands: ".", point: ",", ..before("₺") },
        "BRL" => Written { is_apart: true, thousands: ".", point: ",", ..before("R$") },
        "IDR" => Written { is_apart: true, thousands: ".", point: ",", ..before("Rp") },
        "ZAR" => Written { is_apart: true, thousands: THIN, point: ",", ..before("R") },
        "CHF" => Written { is_apart: true, thousands: "’", ..before("CHF") },
        _ => return None,
    })
}

// The ones that are offered, by their names.
pub const ALL: [(&str, &str); 36] = [
    ("GBP", "British pound"), ("EUR", "Euro"), ("USD", "US dollar"), ("AUD", "Australian dollar"), ("BGN", "Bulgarian lev"), ("BRL", "Brazilian real"),
    ("CAD", "Canadian dollar"), ("CHF", "Swiss franc"), ("CNY", "Chinese yuan"), ("CZK", "Czech koruna"), ("DKK", "Danish krone"), ("HKD", "Hong Kong dollar"),
    ("HUF", "Hungarian forint"), ("IDR", "Indonesian rupiah"), ("ILS", "Israeli shekel"), ("INR", "Indian rupee"), ("ISK", "Icelandic króna"), ("JPY", "Japanese yen"),
    ("KRW", "South Korean won"), ("KWD", "Kuwaiti dinar"), ("MXN", "Mexican peso"), ("NGN", "Nigerian naira"), ("NOK", "Norwegian krone"), ("NZD", "New Zealand dollar"),
    ("PHP", "Philippine peso"), ("PLN", "Polish złoty"), ("RON", "Romanian leu"), ("RUB", "Russian rouble"), ("SEK", "Swedish krona"), ("SGD", "Singapore dollar"),
    ("THB", "Thai baht"), ("TRY", "Turkish lira"), ("TWD", "Taiwan dollar"), ("UAH", "Ukrainian hryvnia"), ("VND", "Vietnamese đồng"), ("ZAR", "South African rand"),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Coin {
    pub code: Option<String>,
    pub digits: u8,
}

fn in_threes(whole: u64, mark: &str, is_indian: bool) -> String {
    let digits = whole.to_string();
    let mut said = String::new();
    for (nth, digit) in digits.chars().enumerate() {
        let left = digits.len() - nth;
        // There it is only the last three that stand together: `12,34,567`.
        let is_new = if is_indian && left > 3 { (left - 3).is_multiple_of(2) } else { left.is_multiple_of(3) };
        if nth > 0 && is_new {
            said.push_str(mark);
        }
        said.push(digit);
    }
    said
}

impl Coin {
    fn one(&self) -> u64 {
        10_u64.pow(self.digits.into())
    }

    fn say(&self, amount: i64, has_cents: bool) -> String {
        let code = self.code.as_deref().unwrap_or_default();
        let known = written(code);
        let is_known = known.is_some();
        let how = known.unwrap_or(before(""));
        let (one, all) = (self.one(), amount.unsigned_abs());
        let mut number = in_threes(all / one, how.thousands, code == "INR");
        if has_cents && self.digits > 0 {
            number.push_str(&format!("{}{:0long$}", how.point, all % one, long = usize::from(self.digits)));
        }
        let sign = if is_known { how.sign } else { code };
        let apart = if how.is_apart || (!is_known && !code.is_empty()) { THIN } else { "" };
        let said = if how.is_before { format!("{sign}{apart}{number}") } else { format!("{number}{apart}{sign}") };
        if amount < 0 { format!("−{said}") } else { said }
    }

    pub fn all(&self, amount: i64) -> String {
        self.say(amount, true)
    }

    // With a plus for what came in.
    pub fn signed(&self, amount: i64) -> String {
        if amount > 0 { format!("+{}", self.all(amount)) } else { self.all(amount) }
    }

    // Without the cents when there are none.
    pub fn short(&self, amount: i64) -> String {
        self.say(amount, !amount.unsigned_abs().is_multiple_of(self.one()))
    }

    // For the bar: what is behind the point isn't there at all.
    pub fn whole(&self, amount: i64) -> String {
        let whole = amount / self.one() as i64 * self.one() as i64;
        self.say(whole, false)
    }

    // As it stands in a box to type in.
    pub fn plain(&self, amount: i64) -> String {
        let code = self.code.as_deref().unwrap_or_default();
        let point = written(code).map_or(".", |how| how.point);
        let (one, all) = (self.one(), amount.unsigned_abs());
        let sign = if amount < 0 { "-" } else { "" };
        if all.is_multiple_of(one) { format!("{sign}{}", all / one) } else { format!("{sign}{}{point}{:0long$}", all / one, all % one, long = usize::from(self.digits)) }
    }

    // `12.5`, `£1,284.17`, `1.284,17 €` or `-20`. Nothing when it says more than the coins can.
    pub fn read(&self, said: &str) -> Option<i64> {
        let bare: String = said.chars().filter(|letter| letter.is_ascii_digit() || matches!(letter, '.' | ',' | '-' | '−')).collect();
        let (is_less, bare) = match bare.strip_prefix(['-', '−']) {
            Some(rest) => (true, rest),
            None => (false, bare.as_str()),
        };
        if said.chars().any(char::is_alphabetic) && self.code.as_deref().and_then(written).is_none_or(|how| !said.contains(how.sign)) {
            return None;
        }
        let cents = |after: &str| after.trim_end_matches('0').len() <= usize::from(self.digits);
        let (whole, after) = match bare.rfind(['.', ',']) {
            None => (bare, ""),
            Some(at) => {
                let (whole, after) = (&bare[..at], &bare[at + 1..]);
                let point = self.code.as_deref().and_then(written).map_or(".", |how| how.point);
                // Three behind the mark for thousands are no cents.
                let is_thousands = after.len() == 3 && !whole.is_empty() && !bare[at..].starts_with(point);
                if is_thousands { (bare, "") } else { (whole, after) }
            }
        };
        let whole = whole.replace(['.', ','], "");
        if (whole.is_empty() && after.is_empty()) || !cents(after) || whole.contains(['-', '−']) || !after.bytes().all(|digit| digit.is_ascii_digit()) {
            return None;
        }
        let after = after.trim_end_matches('0');
        let all: i64 = format!("{whole}{after:0<long$}", long = usize::from(self.digits)).parse().ok()?;
        Some(if is_less { -all } else { all })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coin(code: &str, digits: u8) -> Coin {
        Coin { code: Some(code.into()).filter(|code: &String| !code.is_empty()), digits }
    }

    #[test]
    fn an_amount_is_written_as_its_country_does() {
        let is = |code: &str, digits| coin(code, digits).all(128_417).replace(THIN, " ");
        assert_eq!([is("GBP", 2), is("USD", 2), is("EUR", 2), is("JPY", 0)], ["£1,284.17", "$1,284.17", "1.284,17 €", "¥128,417"]);
        assert_eq!([is("CHF", 2), is("SEK", 2), is("XAU", 2), is("", 2)], ["CHF 1’284.17", "1 284,17 kr", "XAU 1,284.17", "1,284.17"]);
        assert_eq!(coin("INR", 2).all(1_234_567_00), "₹12,34,567.00");
        let pounds = coin("GBP", 2);
        assert_eq!([pounds.all(-350), pounds.signed(5000), pounds.signed(0), pounds.short(45_000), pounds.short(45_050)], ["−£3.50", "+£50.00", "£0.00", "£450", "£450.50"]);
        assert_eq!([pounds.whole(41_299), pounds.whole(-1_250), pounds.whole(-50)], ["£412", "−£12", "£0"]);
        assert!(ALL.iter().filter(|(code, _)| *code != "KWD").all(|(code, _)| written(code).is_some()));
    }

    #[test]
    fn an_amount_is_read_however_it_is_typed() {
        let pounds = coin("GBP", 2);
        assert_eq!([pounds.read("3.50"), pounds.read("3,5"), pounds.read("£3.50"), pounds.read(" 3.5 ")], [Some(350); 4]);
        assert_eq!([pounds.read("1,284.17"), pounds.read("1.284,17"), pounds.read("1284.17")], [Some(128_417); 3]);
        assert_eq!([pounds.read("1,284"), pounds.read("1284"), pounds.read("-20"), pounds.read("0.5")], [Some(128_400), Some(128_400), Some(-2000), Some(50)]);
        assert_eq!([pounds.read(""), pounds.read("3.505"), pounds.read("lots"), pounds.read("3 cups")], [None, None, None, None]);
        assert_eq!((coin("JPY", 0).read("1,284"), coin("JPY", 0).read("12.5"), coin("KWD", 3).read("1.250")), (Some(1284), None, Some(1250)));
        assert_eq!((pounds.plain(350), pounds.plain(45_000), coin("EUR", 2).plain(-350)), ("3.50".into(), "450".into(), "-3,50".into()));
        assert!([350, 45_000, -350, 128_417].iter().all(|amount| coin("EUR", 2).read(&coin("EUR", 2).plain(*amount)) == Some(*amount)));
    }
}
